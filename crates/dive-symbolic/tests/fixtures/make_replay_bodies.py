"""Regenerate replay-bodies.json: export_replay.py's fixtures of small models.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    cargo build --release --locked -p dive-api --example symbolic_input
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_replay_bodies.py

`--check` compares with the committed file instead of writing it.

For each model of `MODELS` the file holds the module, the configuration,
the exporter flags and the part of the `dive-symbolic-replay-v1` fixture
that the bind determines: `levels` through `partitions`, then `nodes`.
`tests/bind.rs` binds the same module with the Rust engine and compares
its `fixture::export` with that body.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).with_name("replay-bodies.json")
BODY = ("levels", "variables", "initial", "constraint", "initial_generated", "actions",
        "checks", "count", "partitions", "nodes")

PAINT = r"""---- MODULE Paint ----
CONSTANTS Colors, A, B
VARIABLES x, got
TypeInvariant == x \in Colors /\ got \subseteq Colors
Init == x = A /\ got = {}
Next == \/ \E pick \in Colors : pick \notin got /\ x' = pick /\ got' = got \cup {pick}
        \/ x = B /\ x' = A /\ UNCHANGED got
NeverBlue == B \notin got
====
"""
PAINT_CFG = "CONSTANTS Colors = {red, blue} A = red B = blue\nINIT Init\nNEXT Next\n" \
            "INVARIANT TypeInvariant\nINVARIANT NeverBlue\n"

LANES = r"""---- MODULE Lanes ----
EXTENDS TLC
CONSTANTS Procs, Colors, A, B
VARIABLES f, done
TypeInvariant == f \in [Procs -> Colors] /\ done \subseteq Procs
Init == f = [p \in Procs |-> A] /\ done = {}
Next == \E p \in Procs : p \notin done /\ f' = [f EXCEPT ![p] = B] /\ done' = done \cup {p}
Sym == Permutations(Procs)
====
"""
LANES_CFG = "CONSTANTS Procs = {p1, p2, p3} Colors = {red, blue} A = red B = blue\n" \
            "INIT Init\nNEXT Next\nINVARIANT TypeInvariant\nSYMMETRY Sym\nCHECK_DEADLOCK FALSE\n"

MODELS = [
    ("paint", PAINT, PAINT_CFG, []),
    ("paint-single-partition", PAINT, PAINT_CFG, ["--single-partition"]),
    ("paint-order-by-path", PAINT, PAINT_CFG, ["--order-by-path"]),
    ("lanes", LANES, LANES_CFG, []),
]


def body(source, config, flags):
    python = ROOT / "target/symbolic-python/bin/python"
    exporter = ROOT / "target/release/examples/symbolic_input"
    name = source.split()[2]
    with tempfile.TemporaryDirectory() as scratch:
        folder = Path(scratch)
        (folder / f"{name}.tla").write_text(source)
        (folder / f"{name}.cfg").write_text(config)
        out = folder / "fixture.json"
        subprocess.run([python, ROOT / "scripts/symbolic/export_replay.py", folder / f"{name}.tla",
                        folder / f"{name}.cfg", "-o", out, "--exporter", exporter, *flags],
                       check=True, capture_output=True)
        fixture = json.loads(out.read_text())
    return {key: fixture[key] for key in BODY}


def main():
    models = [dict(id=ident, module=source, config=config, flags=flags, body=body(source, config, flags))
              for ident, source, config, flags in MODELS]
    text = json.dumps(dict(models=models), indent=1, separators=(",", ": ")) + "\n"
    if "--check" in sys.argv[1:]:
        if OUT.read_text() != text:
            sys.exit(f"{OUT} is stale")
        return
    OUT.write_text(text)


if __name__ == "__main__":
    main()
