#!/usr/bin/env python3
"""Regenerate packed.json: what packed_codegen.py lowers small models to.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    cargo build --release --locked -p dive-api --example symbolic_input
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_packed.py

`--check` compares with the committed file instead of writing it.

Each model is exported with `symbolic_input`, bound as compiled.py binds it
(`SourceModel(..., state_bit_limit=63)`) and lowered with
`Rust(model).emit(template, witness=True)`. The file holds, per model, the
module, its configuration as data (so `tests/packed_lower.rs` can build the
same document without the exporter), and either the refusal reason or:

    bits      the model's bit name at each packed position (`Rust.bits`)
    metadata  `Rust.metadata`
    values    every substitution of the worker template, as emitted; the
              rank tables are given as their size and the valid entries,
              and a text longer than LONG as its SHA-256 and length
"""

import gc
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
SYMBOLIC = ROOT / "scripts" / "symbolic"
sys.path.insert(0, str(SYMBOLIC))

from dd import cudd  # noqa: E402

from engine import SourceModel, Unsupported  # noqa: E402
from packed_codegen import Rust  # noqa: E402

OUTPUT = Path(__file__).with_name("packed.json")
EXPORTER = ROOT / "target" / "release" / "examples" / "symbolic_input"

KEYS = ("WIDTH", "WORD", "RANKED", "FIXED", "ROLES", "LANE", "CHECK_DEADLOCK", "INITIAL_GENERATED",
        "INITIALS", "MEMBERSHIP_BITS", "FIXED_SPACE", "LANE_RANGE", "FIXED_RANKS", "LANE_RANKS",
        "EXPAND", "PROPERTIES")
TABLES = ("FIXED_RANKS", "LANE_RANKS")
# A longer substitution is kept as its digest.
LONG = 4096
SEPARATOR = "\x1e"

# test_compiled.py's two modules and test_auto's Cells.
RECEIPTS = r"""---- MODULE Receipts ----
CONSTANT IDs
VARIABLE got
TypeInvariant == got \subseteq IDs
Init == got = {}
Receive == \E i \in IDs \ got : got' = got \union {i}
Next == \/ Receive
        \/ Receive
        \/ UNCHANGED got
Empty == got = {}
DeadEnd == Receive
Restricted == got = {}
====
"""

WIDE = r"""---- MODULE WideReceipts ----
EXTENDS TLC
CONSTANT IDs
VARIABLE got
Tokens == {"red", "blue", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j"TOKENS}
TypeInvariant == got \in [IDs -> SUBSET Tokens]
OnlyRed == \A id \in IDs : got[id] \subseteq {"red"}
OnlyBlue == \A id \in IDs : got[id] \subseteq {"blue"}
OnlyColors == \A id \in IDs : got[id] \subseteq {"red", "blue"}
SomeEmpty == \E id \in IDs : got[id] = {}
Never == \E id \in IDs : got[id] = {"red"} /\ got[id] = {"blue"}
Symmetric == Permutations(IDs)
Restricted == \A id \in IDs : got[id] /= {"j"}
Init == got = [id \in IDs |-> {}]
Receive(token) == \E id \in IDs :
    /\ got[id] = {}
    /\ got' = [got EXCEPT ![id] = {token}]
Next == \/ Receive("red")
        \/ Receive("red")
        \/ UNCHANGED got
NextBad == \/ Next
           \/ Receive("blue")
Mixed == \/ /\ \A id \in IDs : got[id] = {}
            /\ Receive("red")
         \/ /\ \A id \in IDs : got[id] = {}
            /\ Receive("blue")
         \/ /\ ~(\A id \in IDs : got[id] /= {"red"})
            /\ Receive("a")
====
"""

CELLS = r"""---- MODULE Cells ----
CONSTANT IDs
VARIABLES got, flag
Layout == got \subseteq IDs /\ flag \in {0,1}
Init == got = {} /\ flag = 0
Single == \E i \in IDs : got' = got \cup {i} /\ UNCHANGED flag
Pair == \E i \in IDs : got = {} /\ got' = {i} /\ flag' = 1
Next == Pair \/ UNCHANGED <<got,flag>>
Empty == got = {}
====
"""

# A fixed field beside the lanes, for the width rules of ranked states.
FIXED = r"""---- MODULE Fixed ----
EXTENDS TLC
CONSTANTS IDs, Marks
VARIABLES got, seen
TypeInvariant == got \in [IDs -> SUBSET {"a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"}]
                 /\ seen \subseteq Marks
Small == \A id \in IDs : got[id] \subseteq {"a"}
Init == got = [id \in IDs |-> {}] /\ seen = {}
Next == \/ \E id \in IDs : got[id] = {} /\ got' = [got EXCEPT ![id] = {"a"}] /\ UNCHANGED seen
        \/ \E m \in Marks : seen' = seen \cup {m} /\ UNCHANGED got
Symmetric == Permutations(IDs)
====
"""

# One action per value of a wide scalar.
MANY = r"""---- MODULE Many ----
EXTENDS Naturals
VARIABLE x
TypeInvariant == x \in 0..COUNT
Init == x = 0
Next == \E i \in 0..COUNT : x' = i
====
"""

# Guards that need many decision nodes: x and y equal to a pair per action.
NODES = r"""---- MODULE Nodes ----
EXTENDS Naturals
VARIABLES x, y
TypeInvariant == x \in 0..1023 /\ y \in 0..1023
Init == x = 0 /\ y = 0
Next == \E i \in 0..COUNT : x = i /\ y = 1023 - i /\ x' = 1023 - i /\ y' = i
====
"""

# A layout of no bits.
CONSTANT_LAYOUT = r"""---- MODULE Still ----
VARIABLE x
TypeInvariant == x \subseteq {}
Init == x = {}
Next == UNCHANGED x
====
"""

IDS3 = ["p1", "p2", "p3"]
COLORS3 = ["red", "green", "blue"]


def receipts(ident, next_op="Next", invariants=("TypeInvariant",), constraints=()):
    return dict(id=ident, module=RECEIPTS, type_invariant="TypeInvariant",
                constants=[["IDs", COLORS3]], next=next_op, invariants=list(invariants),
                constraints=list(constraints), symmetry=None, check_deadlock=True)


def wide(ident, next_op="Next", invariants=("OnlyRed",), symmetry="Symmetric", tokens="", ids=IDS3,
         constraints=()):
    return dict(id=ident, module=WIDE.replace("TOKENS", tokens), type_invariant="TypeInvariant",
                constants=[["IDs", ids]], next=next_op, invariants=["TypeInvariant", *invariants],
                constraints=list(constraints), symmetry=symmetry, check_deadlock=True)


def plain(ident, module, count=None):
    if count is not None:
        module = module.replace("COUNT", str(count))
    return dict(id=ident, module=module, type_invariant="TypeInvariant", constants=[], next="Next",
                invariants=["TypeInvariant"], constraints=[], symmetry=None, check_deadlock=True)


MODELS = [
    receipts("receipts"),
    receipts("receipts-empty", invariants=("TypeInvariant", "Empty")),
    receipts("receipts-deadend", next_op="DeadEnd"),
    wide("wide"),
    wide("wide-nextbad", next_op="NextBad"),
    wide("wide-only-blue", invariants=("OnlyBlue",)),
    wide("wide-never", invariants=("Never",)),
    wide("wide-some-empty", invariants=("OnlyRed", "SomeEmpty")),
    wide("wide-two", next_op="NextBad", invariants=("OnlyRed", "OnlyBlue")),
    wide("wide-mixed", next_op="Mixed", invariants=("OnlyColors",)),
    dict(id="cells", module=CELLS, type_invariant="Layout", constants=[["IDs", ["i1", "i2", "i3", "i4"]]],
         next="Next", invariants=["Layout"], constraints=[], symmetry=None, check_deadlock=True),
    dict(id="fixed", module=FIXED, type_invariant="TypeInvariant",
         constants=[["IDs", IDS3], ["Marks", ["m1", "m2", "m3"]]], next="Next",
         invariants=["TypeInvariant", "Small"], constraints=[], symmetry="Symmetric", check_deadlock=False),
    plain("many-512", MANY, 511),
    # The refusals, in emit's order.
    receipts("refuse-constraint", constraints=("Restricted",)),
    plain("refuse-no-bits", CONSTANT_LAYOUT),
    plain("refuse-many-513", MANY, 512),
    plain("refuse-nodes", NODES, 499),
    # Precedence: the action count before the nodes, a constraint before the width rules.
    plain("refuse-actions-before-nodes", NODES, 600),
    wide("refuse-constraint-before-ranks", symmetry=None, constraints=("Restricted",)),
    wide("refuse-no-symmetry", symmetry=None),
    wide("refuse-wide-lane", tokens=', "k", "l", "m", "n"'),
    wide("refuse-two-wide-lanes", ids=["p1", "p2"], tokens=', "k", "l", "m", "n", "o", "p"'),
    dict(id="refuse-wide-fixed", module=FIXED, type_invariant="TypeInvariant",
         constants=[["IDs", IDS3], ["Marks", [f"m{i}" for i in range(16)]]], next="Next",
         invariants=["TypeInvariant", "Small"], constraints=[], symmetry="Symmetric", check_deadlock=False),
    wide("refuse-capacity", invariants=(), tokens=', "k", "l", "m"'),
    # The bind's own limit of 63 state bits.
    wide("refuse-bits", tokens=', "k", "l", "m", "n", "o", "p", "q", "r", "s", "t"'),
]


def config(model):
    lines = [f"CONSTANT {name} = {values}" if isinstance(values, str)
             else f"CONSTANT {name} = {{{', '.join(values)}}}" for name, values in model["constants"]]
    lines += ["INIT Init", f"NEXT {model['next']}"]
    lines += [f"INVARIANT {name}" for name in model["invariants"]]
    lines += [f"CONSTRAINT {name}" for name in model["constraints"]]
    if model["symmetry"]:
        lines.append(f"SYMMETRY {model['symmetry']}")
    if not model["check_deadlock"]:
        lines.append("CHECK_DEADLOCK FALSE")
    return "\n".join(lines) + "\n"


def export(model):
    name = model["module"].split()[2]
    with tempfile.TemporaryDirectory() as scratch:
        folder = Path(scratch)
        (folder / f"{name}.tla").write_text(model["module"])
        (folder / f"{name}.cfg").write_text(config(model))
        done = subprocess.run([EXPORTER, folder / f"{name}.tla", folder / f"{name}.cfg"],
                              check=False, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{model['id']}: {done.stderr}")
    return json.loads(done.stdout)


def table(text):
    entries = text.split(", ")
    return dict(size=len(entries), valid=[[word, int(rank)] for word, rank in enumerate(entries)
                                          if rank != "INVALID"])


def lower(model):
    document = export(model)
    manager = cudd.BDD(memory_estimate=512 << 20)
    try:
        bound = SourceModel(document, model["type_invariant"], manager, state_bit_limit=63)
        emitter = Rust(bound)
        text = emitter.emit(SEPARATOR.join(f"@{key}@" for key in KEYS), witness=True)
        bits, metadata = list(emitter.bits), emitter.metadata
    except Unsupported as error:
        return dict(refusal=str(error))
    finally:
        # Dispose of cyclic decision nodes while the manager is still alive.
        bound = emitter = None
        gc.collect()
    values = dict(zip(KEYS, text.split(SEPARATOR), strict=True))
    for key in TABLES:
        values[key] = table(values[key]) if values[key] else None
    for key, value in values.items():
        if isinstance(value, str) and len(value) > LONG:
            values[key] = dict(sha256=hashlib.sha256(value.encode()).hexdigest(), length=len(value))
    return dict(bits=bits, metadata=metadata, values=values)


def main():
    models = [{**model, **lower(model)} for model in MODELS]
    text = json.dumps(dict(models=models), indent=1, separators=(",", ": ")) + "\n"
    if "--check" in sys.argv[1:]:
        if OUTPUT.read_text() != text:
            sys.exit(f"{OUTPUT} is stale")
        return
    OUTPUT.write_text(text)


if __name__ == "__main__":
    main()
