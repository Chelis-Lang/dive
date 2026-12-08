"""Regenerate cudd-predicates.json with the Python checker's own encoder.

    python crates/dive-bdd/tests/fixtures/make_cudd_predicates.py

Needs scripts/symbolic/requirements.txt (dd with CUDD). Each case records the
`finite-state-predicate-v1` document written by `induction.encode`, CUDD's
DAG size and the exact state count of `FiniteRelation.state_count`.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts" / "symbolic"))

from dd import cudd  # noqa: E402

import induction  # noqa: E402
from finite_relation import FiniteRelation  # noqa: E402

BITS = 64


class Model(FiniteRelation):
    def __init__(self):
        self.b = cudd.BDD()
        self.b.configure(reordering=False)
        self.variables = []
        for i in range(BITS):
            name = f"b{i}"
            self.b.declare(name, name + "_next")
            self.variables.append(name)

    def bit(self, i):
        return self.b.var(self.variables[i])

    def field(self, start, width):
        return [self.bit(start + i) for i in range(width)]

    def at_most(self, limit):
        counts = [self.b.true] + [self.b.false] * limit
        over = self.b.false
        for i in range(BITS):
            bit = self.bit(i)
            over |= counts[limit] & bit
            for k in range(limit, 0, -1):
                counts[k] = (counts[k] & ~bit) | (counts[k - 1] & bit)
            counts[0] &= ~bit
        return ~over

    def sum_equals(self, a, b, c):
        carry = self.b.false
        equal = self.b.true
        for x, y, z in zip(a, b, c):
            both = ~x.equiv(y)
            equal &= (~both.equiv(carry)).equiv(z)
            carry = (x & y) | (carry & both)
        return equal & ~carry


def cases(m):
    parity = m.b.false
    for i in range(BITS):
        parity = ~parity.equiv(m.bit(i))
    fields = [m.field(8 * i, 8) for i in range(8)]
    digits = m.conjunction(m.domain(f[:4], 9) for f in fields)
    yield "true", m.b.true
    yield "false", m.b.false
    yield "not_b0", ~m.bit(0)
    yield "parity", parity
    yield "at_most_two", m.at_most(2)
    yield "more_than_two", ~m.at_most(2)
    yield "decimal_digits", digits
    yield "sum", m.sum_equals(fields[0], fields[1], fields[2])
    yield "mirrored_16", m.conjunction(m.bit(i).equiv(m.bit(15 - i)) for i in range(8))
    yield "mixed", (digits & ~parity) | (m.at_most(2) & m.bit(63))


def main():
    m = Model()
    out = {
        "order": [name for v in m.variables for name in (v, v + "_next")],
        "variables": m.variables,
        "cases": [
            {
                "name": name,
                "dag_size": states.dag_size,
                "count": str(m.state_count(states)),
                "predicate": induction.encode(m, states),
            }
            for name, states in cases(m)
        ],
    }
    path = Path(__file__).with_name("cudd-predicates.json")
    path.write_text(json.dumps(out, separators=(",", ":")) + "\n")


main()
