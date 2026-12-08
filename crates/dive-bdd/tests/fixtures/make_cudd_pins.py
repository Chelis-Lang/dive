"""Regenerate cudd-pins.json: what dd 0.6.0 on CUDD 3.0.0 reports for a set of functions.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    target/symbolic-python/bin/python crates/dive-bdd/tests/fixtures/make_cudd_pins.py

`--check` compares with the committed file instead of writing it. The output
does not depend on PYTHONHASHSEED.

The file holds groups. A group has a variable order and a program: op `i`
builds function `i` from earlier ones, so `tests/cudd_pins.rs` rebuilds every
function without CUDD.

    ["T"]              true
    ["v", level]       the variable at that level
    ["!", a]           ["&", a, b]   ["|", a, b]   ["^", a, b]   ["=", a, b]
    ["?", c, t, e]     if c then t else e
    ["E", a, levels]   exists levels. a
    ["R", a, pairs]    a with level `from` replaced by level `to`, for each [from, to]

A case names one function and a care list of levels (a superset of its
support, as every caller in scripts/symbolic passes) and records:

    dag_size   `u.dag_size` (Cudd_DagSize: the terminal counts, a complement edge does not)
    support    levels of `u.support`
    count      `int(b.count(u, len(care)))`, checked against the enumeration
    pick       `b.pick(u, care_vars=set(care))`, one 0/1 character per care level
    models     hash of the sorted `b.pick_iter(u, care)` assignments, one per line
    cubes      the cubes behind `pick_iter` in dd's order, `-` for a level the path
               skips; a hash of the lines when there are more than MAX_CUBES
    sequence   hash of the `pick_iter` assignments in dd's own order, present only
               when no cube skips two care levels (see below)
    receipt    hex of `obligation_receipt.ObligationReceipt`'s node identity
    cache      hex of `verified_obligations.boolean_identity`
    predicate  hash of the compact JSON of `induction.encode` with bit i = level i

A hash is the first 16 hex digits of the SHA-256 of the lines joined by "\n".

dd enumerates the paths to true, low branch first, and expands the care levels
a path skips by counting up over `list(set(care) - set(cube))`. That list is in
Python's set order for strings, which changes with the hash seed, so the order
inside a cube that skips two or more care levels is not defined. The first
assignment of every cube has the skipped levels false, so `pick` is defined.
"""

import gc
import hashlib
import itertools
import json
import os
import random
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts" / "symbolic"))

from dd import cudd  # noqa: E402

import induction  # noqa: E402
from verified_obligations import boolean_identity  # noqa: E402

OUTPUT = Path(__file__).with_name("cudd-pins.json")
TINY = ROOT / "scripts" / "symbolic" / "fixtures" / "replay-tiny.json"
MAX_CUBES = 24
MAX_ENUMERATED = 1 << 16


def sha(lines):
    """The first 64 bits of the SHA-256 of the lines, in hex."""
    return hashlib.sha256("\n".join(lines).encode("ascii")).hexdigest()[:16]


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
    """A manager, the program that rebuilds its functions, and the recorded cases."""

    def __init__(self, name, order):
        self.name = name
        self.order = list(order)
        self.b = cudd.BDD()
        self.b.configure(reordering=False)
        self.b.declare(*self.order)
        assert all(self.b.level_of_var(v) == i for i, v in enumerate(self.order))
        self.variables = self.order  # induction.encode numbers bits by this list
        self.ops = []
        self.functions = []
        self.cases = []
        self.receipt = receipt_identity(self.b)
        self.cache = boolean_identity(self.b)
        self.true = self.push(["T"], self.b.true)
        self.false = ~self.true

    def push(self, op, function):
        self.ops.append(op)
        self.functions.append(function)
        return F(self, len(self.ops) - 1)

    def var(self, level):
        return self.push(["v", level], self.b.var(self.order[level]))

    def ite(self, c, t, e):
        return self.push(["?", c.i, t.i, e.i], self.b.ite(c.u, t.u, e.u))

    def exist(self, f, levels):
        return self.push(["E", f.i, list(levels)], self.b.exist([self.order[i] for i in levels], f.u))

    def rename(self, f, pairs):
        return self.push(["R", f.i, [list(p) for p in pairs]],
                         self.b.let({self.order[a]: self.order[b] for a, b in pairs}, f.u))

    def all(self, terms):
        value = None
        for term in terms:
            value = term if value is None else value & term
        return self.true if value is None else value

    def number(self, bits, value):
        """finite_relation.FiniteRelation.encoding: bit i of `value` on bits[i]."""
        return self.all(bit if value >> i & 1 else ~bit for i, bit in enumerate(bits))

    def case(self, name, f, care=None):
        b, u = self.b, f.u
        care = list(range(len(self.order))) if care is None else sorted(care)
        names = [self.order[i] for i in care]
        support = sorted(self.order.index(v) for v in u.support)
        assert set(support) <= set(care), name
        count = int(b.count(u, len(care)))
        row = dict(name=name, f=f.i, care=care, dag_size=u.dag_size, support=support, count=str(count))
        assert len(u) == u.dag_size

        first = b.pick(u, care_vars=set(names))
        row["pick"] = None if first is None else "".join("01"[first[v]] for v in names)
        assert (first is None) == (u == b.false) and (first is None or set(first) == set(names))

        if count <= MAX_ENUMERATED:
            cubes = ["".join("01"[c[v]] if v in c else "-" for v in names)
                     for c in b._sat_iter(u, {}, True, u.support)]
            sequence = ["".join("01"[m[v]] for v in names) for m in b.pick_iter(u, set(names))]
            assert len(sequence) == len(set(sequence)) == count, name
            # dd's order: cube after cube, the skipped levels all false first.
            at = 0
            for cube in cubes:
                size = 1 << cube.count("-")
                block = sequence[at:at + size]
                assert block[0] == cube.replace("-", "0"), name
                assert all(all(c in ("-", x) for c, x in zip(cube, m)) for m in block), name
                at += size
            assert at == count and (not sequence or sequence[0] == row["pick"]), name
            row["models"] = sha(sorted(sequence))
            row["cubes"] = cubes if len(cubes) <= MAX_CUBES else dict(count=len(cubes), hash=sha(cubes))
            if all(cube.count("-") <= 1 for cube in cubes):
                row["sequence"] = sha(sequence)

        row["receipt"] = self.receipt(u).hex()
        row["cache"] = self.cache(u).hex()
        document = induction.encode(self, u)
        assert len(document["nodes"]) == u.dag_size - 1
        row["predicate"] = sha([json.dumps(document, separators=(",", ":"))])
        self.cases.append(row)

    def document(self):
        # Release every node before the manager goes away.
        self.functions.clear()
        del self.receipt, self.cache
        gc.collect()
        return dict(name=self.name, order=self.order, ops=self.ops, cases=self.cases)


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


def random_group(width, seed, formulas, steps):
    g = Group(f"random-{width}", [f"b{i}" for i in range(width)])
    rng = random.Random(seed)
    for index in range(formulas):
        # Start from a few literals so that sparse and dense functions both occur.
        pool = [g.var(rng.randrange(width)) for _ in range(3)]
        for _ in range(steps):
            kind = rng.choice("v!&&||^=?")
            a, b, c = (rng.choice(pool) for _ in range(3))
            if kind == "v":
                pool.append(g.var(rng.randrange(width)))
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
        g.case(f"f{index}", f)
        g.case(f"f{index}-negated", ~f)
        # A care list that is neither the support nor the whole order.
        support = {g.order.index(v) for v in f.u.support}
        extra = {i for i in range(width) if i % 3 == index % 3}
        if support | extra != set(range(width)):
            g.case(f"f{index}-care", f, support | extra)
    return g


def less_than(g, xs, ys):
    """xs < ys as unsigned numbers, least significant bit first."""
    less = g.false
    for x, y in zip(xs, ys):
        less = (~x & y) | (x.equiv(y) & less)
    return less


def structured_group():
    width = 16
    g = Group("structured", [f"b{i}" for i in range(width)])
    v = [g.var(i) for i in range(width)]
    g.case("true", g.true)
    g.case("false", g.false)
    g.case("true-no-care", g.true, [])
    g.case("false-no-care", g.false, [])
    g.case("top", v[0])
    g.case("top-alone", v[0], [0])
    g.case("not-top", ~v[0])
    g.case("bottom", v[15])
    g.case("not-bottom", ~v[15])
    g.case("middle", v[7], [3, 7, 11])
    g.case("full-cube", g.number(v, 0xA5C3))
    g.case("not-full-cube", ~g.number(v, 0xA5C3))
    g.case("partial-cube", v[2] & ~v[5] & v[9] & ~v[14])
    g.case("partial-cube-own-support", v[2] & ~v[5] & v[9] & ~v[14], [2, 5, 9, 14])
    g.case("clause", v[2] | ~v[5] | v[9] | ~v[14], [2, 5, 9, 14])
    parity = g.false
    for bit in v:
        parity ^= bit
    g.case("parity", parity)
    g.case("even-parity", ~parity)
    g.case("parity-8", v[0] ^ v[2] ^ v[4] ^ v[6] ^ v[8] ^ v[10] ^ v[12] ^ v[14], range(0, 16, 2))
    g.case("less-blocked", less_than(g, v[:8], v[8:]))
    g.case("less-interleaved", less_than(g, v[0::2], v[1::2]))
    g.case("equal-blocked", g.all(x.equiv(y) for x, y in zip(v[:8], v[8:])))
    g.case("equal-interleaved", g.all(x.equiv(y) for x, y in zip(v[0::2], v[1::2])))
    for limit in (0, 9, 37):
        domain = g.false
        for value in range(limit + 1):
            domain |= g.number(v[:8], value)
        g.case(f"domain-{limit}", domain, range(8))
    one_hot = g.false
    for i in range(width):
        one_hot |= g.all(bit if i == j else ~bit for j, bit in enumerate(v))
    g.case("one-hot", one_hot)
    g.case("skips", (v[1] ^ v[2]) & (v[13] | v[14]))
    g.case("skips-narrow", (v[1] ^ v[2]) & (v[13] | v[14]), [1, 2, 13, 14])
    g.case("one-skip", (~v[0] & v[2]) | (v[0] & v[1] & v[2]), [0, 1, 2])
    return g


def relation_group():
    """Eight state bits with their primed copies interleaved, as the engine declares them."""
    bits = 8
    g = Group("relations", [name for i in range(bits) for name in (f"b{i}", f"b{i}_next")])
    x = [g.var(2 * i) for i in range(bits)]
    xn = [g.var(2 * i + 1) for i in range(bits)]
    current = range(0, 2 * bits, 2)
    pairs = [(2 * i + 1, 2 * i) for i in range(bits)]

    keep = g.all(a.equiv(b) for a, b in zip(xn, x))
    g.case("identity", keep)

    carry = g.true
    terms = []
    for a, b in zip(x, xn):
        terms.append(b.equiv(a ^ carry))
        carry = carry & a
    increment = g.all(terms)
    g.case("increment", increment)
    g.case("increment-no-wrap", increment & ~carry)

    swap = g.all(xn[i].equiv(x[i + 4]) & xn[i + 4].equiv(x[i]) for i in range(4))
    g.case("swap-halves", swap)

    guard = x[0] & ~x[3]
    partial = guard & xn[1].equiv(x[0] ^ x[2]) & xn[2].equiv(~x[2])
    g.case("guard", guard, current)
    g.case("partial-assignment", partial)
    g.case("partial-assignment-own-support", partial, [0, 3, 4, 5, 6])

    states = g.number(x[:4], 5) & (x[4] | x[5])
    g.case("states", states, current)
    image = g.rename(g.exist(states & increment, current), pairs)
    g.case("image", image, current)
    g.case("image-all-levels", image)
    two = g.rename(g.exist(image & increment, current), pairs)
    g.case("second-image", two | image, current)
    g.case("preimage", g.exist(g.rename(states, [(b, a) for a, b in pairs]) & increment, [a for a, _ in pairs]), current)
    g.case("primed-states", g.rename(states, [(b, a) for a, b in pairs]), [a for a, _ in pairs])
    return g


def replay_tiny_group():
    """Every diagram of the committed replay fixture, and the layers of its fixed point."""
    text = TINY.read_bytes()
    doc = json.loads(text)
    names = [None] * doc["levels"]
    for variable in doc["variables"]:
        names[variable["current"]] = variable["name"]
        names[variable["next"]] = variable["name"] + "_next"
    g = Group("replay-tiny", names)
    variables = [g.var(level) for level in range(len(names))]
    nodes = [None, g.true]

    def edge(ref):
        return nodes[ref] if ref > 0 else ~nodes[-ref]

    for level, low, high in doc["nodes"]:
        nodes.append(g.ite(variables[level], edge(high), edge(low)))
    current = [variable["current"] for variable in doc["variables"]]
    initial, constraint = edge(doc["initial"]), edge(doc["constraint"])
    g.case("initial", initial, current)
    g.case("constraint", constraint, current)
    for i, action in enumerate(doc["actions"]):
        g.case(f"guard-{i}", edge(action["guard"]), current)
    for i, part in enumerate(doc["partitions"]):
        g.case(f"relation-{i}", edge(part["relation"]))
    for check in doc["checks"]:
        g.case("check-" + check["name"], edge(check["holds"]), current)
    for i, equations in enumerate(doc["count"]["permutations"]):
        g.case(f"fixed-{i}", g.all(edge(ref) for ref in equations), current)

    reached = frontier = initial
    expected = doc["expected"]
    for depth, layer in enumerate(expected["iterations"]):
        assert (frontier.u.dag_size, reached.u.dag_size) == (layer["frontier_nodes"], layer["reached_nodes"])
        g.case(f"frontier-{depth}", frontier, current)
        sources = reached & constraint
        successors = g.false
        for action in doc["actions"]:
            image = sources & edge(action["guard"])
            for index in action["partitions"]:
                part = doc["partitions"][index]
                image = g.rename(g.exist(image & edge(part["relation"]), part["quantify"]), part["rename"])
            successors |= image
        frontier = successors & ~reached
        reached |= frontier
    assert frontier.u == g.b.false
    final = reached & constraint
    assert final.u.dag_size == expected["reachable_bdd_nodes"]
    g.case("reachable", final, current)
    document = g.document()
    document["source_sha256"] = hashlib.sha256(text).hexdigest()
    return document


def build():
    groups = [
        random_group(4, 1409, 6, 8).document(),
        random_group(8, 1410, 6, 16).document(),
        random_group(12, 1411, 6, 28).document(),
        random_group(16, 1412, 6, 40).document(),
        structured_group().document(),
        relation_group().document(),
        replay_tiny_group(),
    ]
    out = dict(oracle="dd 0.6.0 on CUDD 3.0.0", max_cubes=MAX_CUBES, groups=groups)
    return json.dumps(out, separators=(",", ":")) + "\n"


def main():
    text = build()
    if "--print" in sys.argv:
        sys.stdout.write(text)
        return
    # A second hash seed must give the same bytes.
    for seed in itertools.islice((s for s in ("0", "1", "2") if s != os.environ.get("PYTHONHASHSEED")), 2):
        other = subprocess.run([sys.executable, __file__, "--print"], check=True, capture_output=True, text=True,
                               env={**os.environ, "PYTHONHASHSEED": seed}).stdout
        assert other == text, "output depends on the hash seed"
    if "--check" in sys.argv:
        assert OUTPUT.read_text() == text, "cudd-pins.json is stale"
    else:
        OUTPUT.write_text(text)
    cases = sum(len(g["cases"]) for g in json.loads(text)["groups"])
    print(f"{OUTPUT.name}: {cases} cases, {len(text)} bytes")


main()
