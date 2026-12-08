#!/usr/bin/env python3
"""Rows and witnesses must not depend on Python's string hash seed."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

from checker_command import checker


# Both witnesses reach x = d, from different sources and with different
# assignments, so the reported word starts at the source of the first witness.
# The binder's domain decides which witness is first.
SOURCE = r"""---- MODULE HashOrder ----
CONSTANTS a, b, c, d
VARIABLE x
TypeOK == x \in {a, b, c, d}
Init == x \in {a, b}
Step(p) == x = p /\ x' = IF p = b THEN d ELSE IF x = a THEN d ELSE c
Next == \E p \in DOMAIN : Step(p)
Safe == x # d
====
"""
CFG = "CONSTANTS a = a b = b c = c d = d\nINIT Init\nNEXT Next\nINVARIANTS TypeOK Safe\nCHECK_DEADLOCK FALSE\n"

# A merged set keeps the left operand's members first, then the new members
# of the right operand, each in its own order.
DOMAINS = [
    (r"({a} \cup {b})", "a"),
    (r"({b} \cup {a})", "b"),
    (r"({b, a} \cap {a, b})", "b"),
    (r"({a, b} \ {c})", "a"),
    (r"(IF x = c THEN {a} ELSE {b, a})", "a"),
    (r"(IF x # c THEN {b, a} ELSE {a})", "b"),
]


def controls(dive, exporter, directory):
    folder = Path(directory)
    module, config = folder / "HashOrder.tla", folder / "HashOrder.cfg"
    config.write_text(CFG)

    def run(seed):
        result = subprocess.run([*checker(), module, config, "--dive", dive, "--exporter", exporter,
                                 "--type-invariant", "TypeOK"], capture_output=True, text=True, check=False,
                                env={**os.environ, "PYTHONHASHSEED": str(seed)})
        assert result.returncode == 1, (result.returncode, result.stdout, result.stderr)
        row = json.loads(result.stdout)
        del row["seconds"]
        return row

    for domain, first in DOMAINS:
        module.write_text(SOURCE.replace("DOMAIN", domain))
        rows = [run(seed) for seed in (1, 2, 3)]
        assert rows[0] == rows[1] == rows[2], (domain, rows)
        states = rows[0]["trace"]["states"]
        assert rows[0]["trace_validated"] and len(states) == 2, rows[0]
        assert states[0]["values"]["x"] == {"model": first}, (domain, states)


# Every assignment is an initial state and twelve of them violate Same. The
# compiled search reports the first violating initial row.
GRID = r"""---- MODULE HashGrid ----
CONSTANT Colors
VARIABLES x, y
TypeOK == x \in Colors /\ y \in Colors
Init == x \in Colors /\ y \in Colors
Next == UNCHANGED <<x, y>>
Same == x = y
====
"""
GRID_CFG = "CONSTANT Colors = {a, b, c, d}\nINIT Init\nNEXT Next\nINVARIANTS TypeOK Same\n"


def compiled(dive, exporter, directory):
    folder = Path(directory)
    module, config = folder / "HashGrid.tla", folder / "HashGrid.cfg"
    module.write_text(GRID)
    config.write_text(GRID_CFG)
    rows = []
    for seed in (1, 2, 3):
        result = subprocess.run([*checker(), module, config, "--dive", dive, "--exporter", exporter,
                                 "--type-invariant", "TypeOK", "--compiled"], capture_output=True, text=True,
                                check=False, env={**os.environ, "PYTHONHASHSEED": str(seed)})
        assert result.returncode == 1, (result.returncode, result.stdout, result.stderr)
        row = json.loads(result.stdout)
        rows.append({key: value for key, value in row.items() if not key.endswith("seconds")})
    assert rows[0] == rows[1] == rows[2], rows
    assert rows[0]["trace_validated"] and rows[0]["witness_strategy"] == "compiled", rows[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dive", type=Path, default=Path("target/release/dive"))
    parser.add_argument("--exporter", type=Path, default=Path("target/release/examples/symbolic_input"))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="dive-symbolic-hash-order-") as directory:
        controls(args.dive.resolve(), args.exporter.resolve(), directory)
        compiled(args.dive.resolve(), args.exporter.resolve(), directory)


if __name__ == "__main__":
    main()
