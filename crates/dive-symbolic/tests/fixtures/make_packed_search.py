#!/usr/bin/env python3
"""Regenerate packed-search.json: what the compiled packed worker reports.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    cargo build --release --locked -p dive-api --example symbolic_input
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_packed_search.py

`--check` compares with the committed file instead of writing it. It needs
rustc 1.99.0 from rustup, as compiled.py does.

Each model is exported, bound and lowered as compiled.py does (see
make_packed.py, whose models and helpers this script reuses), the worker
template packed_worker.rs.in is filled with `Rust(model).emit` and compiled
with compiled.py's rustc flags, and the binary is run:

    search   `worker 1` and `worker 8`: exit status, stdout as JSON, stderr
    witness  `worker witness DEPTH PROPERTY` for the finding compiled.py
             would ask for, and for any `probes` the model lists

A model with `tamper` has one valid entry of a rank table replaced by
INVALID in the emitted source, so a reached state satisfying every
invariant has no orbit rank: the worker's exit 6.
"""

import gc
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import make_packed  # noqa: E402
from make_packed import FIXED, RECEIPTS, cudd, export, receipts, wide  # noqa: E402
from engine import SourceModel  # noqa: E402
from packed_codegen import Rust  # noqa: E402

OUTPUT = HERE / "packed-search.json"
TEMPLATE = make_packed.SYMBOLIC / "packed_worker.rs.in"
TOOLCHAIN = "1.99.0"
FIELDS = ("id", "module", "type_invariant", "constants", "next", "invariants", "constraints",
          "symmetry", "check_deadlock")

PARTIAL_RECEIPTS = RECEIPTS.replace("====", "Partial == got /= IDs\n====")
PARTIAL_FIXED = FIXED.replace("====", "Partial == seen /= Marks\n====")
IDS15 = [f"r{i:02}" for i in range(15)]
MARKS13 = [f"m{i:02}" for i in range(13)]


def fixed(ident, invariants):
    return dict(id=ident, module=PARTIAL_FIXED, type_invariant="TypeInvariant",
                constants=[["IDs", make_packed.IDS3], ["Marks", MARKS13]], next="Next",
                invariants=["TypeInvariant", *invariants], constraints=[], symmetry="Symmetric",
                check_deadlock=False)


def from_packed(ident, **extra):
    model = next(model for model in make_packed.MODELS if model["id"] == ident)
    return {**model, **extra}


MODELS = [
    from_packed("receipts"),
    from_packed("receipts-empty"),
    from_packed("receipts-deadend"),
    from_packed("wide", probes=[[2, 0]]),
    from_packed("wide-nextbad"),
    from_packed("wide-only-blue"),
    from_packed("wide-never"),
    from_packed("wide-some-empty"),
    from_packed("wide-two"),
    from_packed("wide-mixed"),
    from_packed("cells"),
    from_packed("fixed"),
    from_packed("many-512"),
    # Layers above 4096 rows: the worker's threads, on 32 and on 64 bits.
    {**receipts("receipts-15"), "module": PARTIAL_RECEIPTS, "constants": [["IDs", IDS15]]},
    {**receipts("receipts-15-partial", invariants=("TypeInvariant", "Partial")),
     "module": PARTIAL_RECEIPTS, "constants": [["IDs", IDS15]]},
    fixed("fixed-13", ["Small"]),
    fixed("fixed-13-partial", ["Small", "Partial"]),
    # The lane rank of {"red"} removed: the search and the witness pass
    # reach a state without a rank.
    {**wide("wide-rank-missing"), "tamper": "lane", "probes": [[3, 1]]},
]


def compiler():
    found = subprocess.run(["rustup", "which", "--toolchain", TOOLCHAIN, "rustc"],
                           check=True, capture_output=True, text=True)
    return found.stdout.strip()


def tamper(text, table):
    """Replaces the entry of rank 1 in the named table by INVALID: the word and the text."""
    name = dict(lane="LANE_RANKS", fixed="FIXED_RANKS")[table]
    pattern = re.compile(rf"(const {name}: \[u16; [^\]]*\] = \[)([^\]]*)(\];)")
    match = pattern.search(text)
    entries = match.group(2).split(", ")
    word = entries.index("1")
    entries[word] = "INVALID"
    return pattern.sub(lambda m: m.group(1) + ", ".join(entries) + m.group(3), text, count=1), word


def emit(model):
    document = export(model)
    manager = cudd.BDD(memory_estimate=512 << 20)
    try:
        bound = SourceModel(document, model["type_invariant"], manager, state_bit_limit=63)
        return Rust(bound).emit(TEMPLATE.read_text(), witness=True)
    finally:
        bound = None
        gc.collect()


def run(binary, *args):
    done = subprocess.run([binary, *map(str, args)], check=False, capture_output=True, text=True,
                          timeout=60)
    stdout = json.loads(done.stdout) if done.stdout.strip() else None
    return dict(args=list(map(str, args)), status=done.returncode, stdout=stdout,
                stderr=done.stderr.strip())


def worker(model, rustc, folder):
    text = emit(model)
    record = {key: model[key] for key in FIELDS}
    if "tamper" in model:
        text, word = tamper(text, model["tamper"])
        record["tamper"] = dict(table=model["tamper"], word=word)
    source = folder / f"{model['id']}.rs"
    binary = folder / model["id"]
    source.write_text(text)
    subprocess.run([rustc, "--edition=2024", "-Copt-level=3", "-Cpanic=abort", "-Clto=off",
                    "-Ccodegen-units=1", source, "-o", binary], check=True, cwd=folder,
                   capture_output=True)
    record["search"] = [run(binary, workers) for workers in (1, 8)]
    witnesses = [list(probe) for probe in model.get("probes", [])]
    found = record["search"][0]
    if found["status"] == 5:
        result = found["stdout"]
        if result["property_index"] is not None and not result["deadlock_depth"]:
            witnesses.insert(0, [result["invariant_depth"], result["property_index"]])
    record["witness"] = [run(binary, "witness", depth, prop) for depth, prop in witnesses]
    return record


def main():
    rustc = compiler()
    with tempfile.TemporaryDirectory() as scratch:
        models = [worker(model, rustc, Path(scratch)) for model in MODELS]
    text = json.dumps(dict(toolchain=TOOLCHAIN, models=models), indent=1,
                      separators=(",", ": ")) + "\n"
    if "--check" in sys.argv[1:]:
        if OUTPUT.read_text() != text:
            sys.exit(f"{OUTPUT} is stale")
        return
    OUTPUT.write_text(text)


if __name__ == "__main__":
    main()
