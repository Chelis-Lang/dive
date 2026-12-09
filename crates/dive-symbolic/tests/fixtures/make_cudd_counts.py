"""Regenerate cudd-counts.json: wide exact counts and identities from the Python engine on CUDD.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_cudd_counts.py

`--check` compares with the committed file instead of writing it. The output
does not depend on PYTHONHASHSEED.

The file holds groups. A group declares `bits` state bits as the engine does
(`b0`, `b0_next`, `b1`, ...; bit i is level 2i and its twin level 2i + 1) and
a program: op `i` builds function `i` from earlier ones, so `tests/count.rs`
rebuilds every function without CUDD.

    ["T"]              true
    ["v", level]       the variable at that level
    ["!", a]           ["&", a, b]   ["|", a, b]   ["^", a, b]   ["=", a, b]
    ["?", c, t, e]     if c then t else e
    ["E", a, levels]   exists levels. a
    ["R", a, pairs]    a with level `from` replaced by level `to`, for each [from, to]
    ["C", [start, stop, step], value]   every level of the range false (0) or true (1)
    ["P", [start, stop, step]]          the parity of the levels of the range

A case names one function and a width and records what the engine computes
for it over the bits `b0 .. b<width-1>`:

    count      `FiniteRelation.state_count`, as a decimal string
    dag_size   `u.dag_size`
    receipt    hex of `obligation_receipt.ObligationReceipt`'s node identity
    cache      hex of `verified_obligations.boolean_identity`

An orbit case records `FiniteRelation.counts(states, symmetry, initial_generated)`
for `roles` (lists of bit indices) and action `guards`.
"""

import gc
import hashlib
import json
import math
import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts" / "symbolic"))

from dd import cudd  # noqa: E402

from finite_relation import FiniteRelation  # noqa: E402
from verified_obligations import boolean_identity  # noqa: E402

OUTPUT = Path(__file__).with_name("cudd-counts.json")


def receipt_identity(b):
    """The `identity` closure of obligation_receipt.ObligationReceipt.__init__."""
    memo = {}

    def identity(node):
        if node not in memo:
            if node.negated:
                data = b"N" + identity(~node)
            elif node == b.true:
                data = b"T"
            else:
                data = b"B" + node.var.encode("ascii") + identity(node.low) + identity(node.high)
            memo[node] = hashlib.sha256(data).digest()
        return memo[node]

    return identity


class Group:
    """A manager in the engine's order, the program that rebuilds its functions, and the cases."""

    def __init__(self, name, bits):
        self.name = name
        self.bits = bits
        self.names = [f"b{i}" for i in range(bits)]
        self.order = [name for bit in self.names for name in (bit, bit + "_next")]
        self.b = cudd.BDD()
        self.b.configure(reordering=False)
        for bit in self.names:
            self.b.declare(bit, bit + "_next")
        assert all(self.b.level_of_var(v) == i for i, v in enumerate(self.order))
        self.ops = []
        self.functions = []
        self.cases = []
        self.orbits = []
        self.variables = {}
        self.receipt = receipt_identity(self.b)
        self.cache = boolean_identity(self.b)
        self.true = self.push(["T"], self.b.true)
        self.false = ~self.true

    def push(self, op, function):
        self.ops.append(op)
        self.functions.append(function)
        return F(self, len(self.ops) - 1)

    def var(self, level):
        if level not in self.variables:
            self.variables[level] = self.push(["v", level], self.b.var(self.order[level]))
        return self.variables[level]

    def bit(self, index):
        return self.var(2 * index)

    def ite(self, c, t, e):
        return self.push(["?", c.i, t.i, e.i], self.b.ite(c.u, t.u, e.u))

    def exist(self, f, levels):
        return self.push(["E", f.i, list(levels)], self.b.exist([self.order[i] for i in levels], f.u))

    def rename(self, f, pairs):
        return self.push(["R", f.i, [list(p) for p in pairs]],
                         self.b.let({self.order[a]: self.order[b] for a, b in pairs}, f.u))

    def cube(self, levels, value):
        assert isinstance(levels, range)
        return self.push(["C", [levels.start, levels.stop, levels.step], int(value)],
                         self.b.cube({self.order[i]: bool(value) for i in levels}))

    def parity(self, levels):
        assert isinstance(levels, range)
        value = self.b.false
        for i in reversed(levels):
            value = self.b.apply("xor", self.b.var(self.order[i]), value)
        return self.push(["P", [levels.start, levels.stop, levels.step]], value)

    def all(self, terms):
        value = None
        for term in terms:
            value = term if value is None else value & term
        return self.true if value is None else value

    def any(self, terms):
        value = None
        for term in terms:
            value = term if value is None else value | term
        return self.false if value is None else value

    def relation(self, width):
        relation = FiniteRelation()
        relation.b = self.b
        relation.variables = self.names[:width]
        return relation

    def case(self, name, f, width, expected=None):
        u = f.u
        assert u.support <= set(self.names[:width]), name
        count = self.relation(width).state_count(u)
        assert expected is None or count == expected, (name, count, expected)
        self.cases.append(dict(name=name, f=f.i, width=width, count=str(count), dag_size=u.dag_size,
                               receipt=self.receipt(u).hex(), cache=self.cache(u).hex()))
        return count

    def orbit(self, name, width, states, roles, guards, symmetry, initial_generated):
        relation = self.relation(width)
        relation.roles = [[self.names[i] for i in role] for role in roles]
        relation.actions = [(guard.u, None) for guard in guards]
        distinct, generated = relation.counts(states.u, symmetry, initial_generated)
        self.orbits.append(dict(
            name=name, width=width, states=states.i, roles=roles, guards=[g.i for g in guards],
            symmetry=symmetry, initial_generated=str(initial_generated),
            distinct=str(distinct), generated=str(generated),
        ))
        return distinct, generated

    def document(self):
        # Release every node before the manager goes away.
        self.functions.clear()
        del self.receipt, self.cache
        gc.collect()
        return dict(name=self.name, bits=self.bits, ops=self.ops, cases=self.cases, orbits=self.orbits)


class F:
    """Function `i` of a group's program."""

    def __init__(self, group, i):
        self.g, self.i = group, i

    @property
    def u(self):
        return self.g.functions[self.i]

    def __invert__(self):
        return self.g.push(["!", self.i], ~self.u)

    def __and__(self, other):
        return self.g.push(["&", self.i, other.i], self.u & other.u)

    def __or__(self, other):
        return self.g.push(["|", self.i, other.i], self.u | other.u)

    def __xor__(self, other):
        return self.g.push(["^", self.i, other.i], self.g.b.apply("xor", self.u, other.u))

    def equiv(self, other):
        return self.g.push(["=", self.i, other.i], self.u.equiv(other.u))


def less_than(g, xs, ys):
    """xs < ys as unsigned numbers, least significant bit first."""
    less = g.false
    for x, y in zip(xs, ys):
        less = (~x & y) | (x.equiv(y) & less)
    return less


def boundary_group():
    """Around 52 bits, where the Python engine leaves CUDD's floating-point count."""
    g = Group("boundary", 64)
    for width in (52, 53, 64):
        origin = g.cube(range(0, 2 * width, 2), 0)
        g.case(f"not-origin-{width}", ~origin, width, (1 << width) - 1)
        g.case(f"origin-{width}", origin, width, 1)
        g.case(f"parity-{width}", g.parity(range(0, 2 * width, 2)), width, 1 << (width - 1))
    skip = ~g.bit(1) | g.bit(50)
    for width in (51, 52, 53, 64):
        g.case(f"skip-{width}", skip, width, 3 << (width - 2))
    return g


def wide_group():
    """300 state bits: every count is beyond 128 bits."""
    bits = 300
    g = Group("wide", bits)
    g.case("true", g.true, bits, 1 << bits)
    g.case("false", g.false, bits, 0)
    origin = g.cube(range(0, 2 * bits, 2), 0)
    g.case("origin", origin, bits, 1)
    g.case("not-origin", ~origin, bits, (1 << bits) - 1)
    g.case("top", g.bit(0), bits, 1 << (bits - 1))
    g.case("bottom", ~g.bit(bits - 1), bits, 1 << (bits - 1))
    g.case("skip", ~g.bit(1) | g.bit(287), bits, 3 << (bits - 2))
    parity = g.parity(range(0, 2 * bits, 2))
    g.case("parity", parity, bits, 1 << (bits - 1))
    g.case("even-parity", ~parity, bits, 1 << (bits - 1))
    g.case("parity-every-third", g.parity(range(0, 2 * bits, 6)), bits, 1 << (bits - 1))

    # Two 70-bit numbers, interleaved; the bits above them are free.
    xs = [g.bit(2 * i) for i in range(70)]
    ys = [g.bit(2 * i + 1) for i in range(70)]
    less = less_than(g, xs, ys)
    pairs = (1 << 140) - (1 << 70)
    g.case("less", less, 140, pairs // 2)
    g.case("less-free-levels", less, bits, (pairs // 2) << 160)
    g.case("not-less", ~less, bits, ((1 << 140) - pairs // 2) << 160)
    equal = g.all(x.equiv(y) for x, y in zip(xs, ys))
    g.case("equal", equal, 140, 1 << 70)
    g.case("unequal", ~equal, bits, pairs << 160)

    # At most two of the first 64 bits.
    none, one, two = g.true, g.false, g.false
    for i in range(64):
        bit = g.bit(i)
        two = (two & ~bit) | (one & bit)
        one = (one & ~bit) | (none & bit)
        none = none & ~bit
    few = none | one | two
    weight = 1 + 64 + math.comb(64, 2)
    g.case("few", few, 64, weight)
    g.case("few-free-levels", few, bits, weight << 236)
    g.case("many", ~few, bits, ((1 << 64) - weight) << 236)

    # A shift relation, its image and a preimage, counted over the current bits.
    span = 100
    current = [2 * i for i in range(span)]
    shift = g.all(g.var(2 * i + 1).equiv(g.bit(i + 1)) for i in range(span - 1))
    source = (g.bit(3) | g.bit(77)) & ~g.bit(99)
    image = g.rename(g.exist(source & shift, current), [(2 * i + 1, 2 * i) for i in range(span)])
    g.case("shift-image", image, bits)
    g.case("shift-image-own-width", image, span)
    g.case("not-shift-image", ~image, bits)
    enabled = g.exist(shift & g.rename(few, [(2 * i, 2 * i + 1) for i in range(span)]),
                      [2 * i + 1 for i in range(span)])
    g.case("shift-preimage", enabled, bits)

    rng = random.Random(1409)
    for index in range(10):
        pool = [g.bit(rng.randrange(bits)) for _ in range(4)]
        for _ in range(40):
            kind = rng.choice("vv!&&||^=?")
            a, b, c = (rng.choice(pool) for _ in range(3))
            if kind == "v":
                pool.append(g.bit(rng.randrange(bits)))
            elif kind == "!":
                pool.append(~a)
            elif kind == "&":
                pool.append(a & b)
            elif kind == "|":
                pool.append(a | b)
            elif kind == "^":
                pool.append(a ^ b)
            elif kind == "=":
                pool.append(a.equiv(b))
            else:
                pool.append(g.ite(a, b, c))
        f = pool[-1]
        total = g.case(f"random-{index}", f, bits)
        g.case(f"random-{index}-negated", ~f, bits, (1 << bits) - total)
        top = max((int(v[1:]) for v in f.u.support), default=0)
        width = max(top + 1, 129 + 17 * index)
        g.case(f"random-{index}-width-{width}", f, width, total >> (bits - width))
    return g


def full_group():
    """Every bit pair a session declares."""
    bits = 2048
    g = Group("full", bits)
    origin = g.cube(range(0, 2 * bits, 2), 0)
    g.case("not-origin", ~origin, bits, (1 << bits) - 1)
    g.case("parity", g.parity(range(0, 2 * bits, 2)), bits, 1 << (bits - 1))
    g.case("last", g.bit(bits - 1) & ~g.bit(0), bits, 1 << (bits - 2))
    g.case("true", g.true, bits, 1 << bits)
    return g


def orbit_group():
    """Index symmetry over wide roles: Burnside sums beyond 128 bits."""
    g = Group("orbits", 160)

    def lanes(count, slots):
        return [[count * slot + lane for slot in range(slots)] for lane in range(count)]

    def zero(role):
        return g.all(~g.bit(i) for i in role)

    def same(a, b):
        return g.all(g.bit(x).equiv(g.bit(y)) for x, y in zip(a, b))

    three = lanes(3, 50)
    guards = [g.bit(role[0]) | g.bit(role[7]) for role in three]
    some_zero = g.any(zero(role) for role in three)
    distinct = ~same(three[0], three[1]) & ~same(three[0], three[2]) & ~same(three[1], three[2])
    seed = (1 << 130) + 7
    for name, states in (("all", g.true), ("some-zero", some_zero), ("pairwise-distinct", distinct),
                         ("empty", g.false)):
        g.orbit(f"three-{name}", 150, states, three, guards, True, seed)
        g.orbit(f"three-{name}-labelled", 150, states, three, guards, False, seed)
    found = g.orbit("three-free-levels", 160, distinct, three, guards, True, 1)
    assert found[0] == math.comb(1 << 50, 3) << 10

    four = lanes(4, 40)
    guards = [g.bit(role[39]) & ~g.bit(role[0]) for role in four]
    two_equal = g.any(same(four[a], four[b]) for a in range(4) for b in range(a + 1, 4))
    g.orbit("four-all", 160, g.true, four, guards, True, 0)
    g.orbit("four-two-equal", 160, two_equal, four, guards, True, 3)
    g.orbit("four-no-actions", 160, ~two_equal, four, [], True, 3)
    # Roles of unequal length compare their common slots only.
    ragged = [three[0][:50], three[1][:20], three[2][:35]]
    g.orbit("ragged", 150, g.true, ragged, [], True, 1)
    return g


def main():
    sys.setrecursionlimit(100_000)
    groups = [boundary_group(), wide_group(), full_group(), orbit_group()]
    document = dict(
        oracle="dd 0.6.0 on CUDD 3.0.0",
        generator="crates/dive-symbolic/tests/fixtures/make_cudd_counts.py",
        groups=[g.document() for g in groups],
    )
    text = json.dumps(document, separators=(",", ":")) + "\n"
    if "--check" in sys.argv[1:]:
        if OUTPUT.read_text() != text:
            sys.exit(f"{OUTPUT} is stale")
        return
    OUTPUT.write_text(text)
    print(f"wrote {OUTPUT} ({len(text)} bytes)")


if __name__ == "__main__":
    main()
