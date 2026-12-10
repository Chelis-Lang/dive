"""Regenerate whole.json: the Python engine's whole-values model on small modules.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    cargo build --release --locked -p dive-api --example symbolic_input
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_whole.py

`--check` compares with the committed file instead of writing it.

For each case of `CASES` the file holds the module, the invariants, whether
deadlock is checked, and the outcome of a fresh check as
`engine.check_revisions` reaches it: the bit-level bind is tried first and
its refusal falls back to `FiniteValueModel` (`finite_values.py`). The
outcome is the row and trace of `check`, or the refusal's text, or
`"bits"` when the bit-level model binds. For each model of `MODELS` it also
holds the body of `export_replay.py`'s fixture and the results of
`check_values` on fixed-value cells. `tests/whole.rs` checks the same
modules with the Rust engine and compares.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts/symbolic"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from dd import cudd  # noqa: E402
import engine  # noqa: E402
import finite_values  # noqa: E402
from make_replay_bodies import body  # noqa: E402

OUT = Path(__file__).with_name("whole.json")
EXPORTER = ROOT / "target/release/examples/symbolic_input"

LAYOUT = r"r \in [i : {0, 1}] /\ x \in {0,1}"
FRAME = r"UNCHANGED <<r, x>>"


def whole(init="TypeInvariant", step=FRAME, safe="x = x", typ=LAYOUT, extra="", defs=""):
    """check_whole_values's module (test_fragment.py), with optional extra definitions."""
    return (f"---- MODULE Whole ----\n{extra}VARIABLES r,x,flag\n{defs}TypeInvariant == {typ}\n"
            f"Init == /\\ flag = 0 /\\ ({init})\nNext == /\\ ({step}) /\\ UNCHANGED <<flag>>\n"
            f"Safe == {safe}\nBad == x = 0\n====\n")


DOORS = r"""---- MODULE Doors ----
VARIABLES door, seen, last, mode, flag
TypeInvariant == /\ door \in [pos : {"open", "shut"}, n : {0, 1}]
                 /\ seen \subseteq {"open", "shut"}
                 /\ \E v \in {0, 1} : last = v
                 /\ mode \in {last}
Init == /\ flag = 0
        /\ seen = {}
        /\ door = [pos |-> "shut", n |-> 0]
        /\ TypeInvariant
Next == /\ \/ /\ door.pos = "shut"
              /\ door' = [door EXCEPT !.pos = "open"]
              /\ seen' = UNION {seen, {door.pos}}
              /\ mode' = CASE last = 0 -> 1 [] last = 1 -> 0
              /\ UNCHANGED <<last>>
           \/ /\ door.pos = "open"
              /\ "shut" \in seen
              /\ \E k \in {0, 1} : door' = [door EXCEPT !.n = k]
              /\ UNCHANGED <<seen, last, mode>>
        /\ UNCHANGED <<flag>>
Safe == /\ seen \subseteq {"open", "shut"}
        /\ door.pos = "shut" => door.n = 0
        /\ "open" \notin seen
        /\ door # [pos |-> "shut", n |-> 1]
Bad == door.n = 1
Shut == door.pos = "shut"
====
"""

DEADLOCK = DOORS.replace(r"""           \/ /\ door.pos = "open"
              /\ "shut" \in seen
              /\ \E k \in {0, 1} : door' = [door EXCEPT !.n = k]
              /\ UNCHANGED <<seen, last, mode>>
""", "")

CALM = DOORS.replace("mode' = CASE last = 0 -> 1 [] last = 1 -> 0", "mode' = CASE last = 0 -> 0 [] last = 1 -> 1")

WIDE_NAMES = [f"v{index}" for index in range(513)]
WIDE = ("---- MODULE Wide ----\nVARIABLES r, " + ", ".join(WIDE_NAMES) + "\n"
        "TypeInvariant == r \\in [i : {0, 1}]\n"
        "Init == TypeInvariant /\\ " + " /\\ ".join(f"{name} = 0" for name in WIDE_NAMES) + "\n"
        "Next == UNCHANGED <<r, " + ", ".join(WIDE_NAMES) + ">>\n====\n")

# The first alternative is incomplete; the refusal comes before the second
# alternative's 2^32 witnesses are enumerated. The domains read x, so the
# exporter cannot evaluate them.
DOMAIN = r"SUBSET UNION {{x}, 2..16}"
LAZY = (f"---- MODULE Lazy ----\nEXTENDS Naturals\nVARIABLES r,x,flag\nTypeInvariant == {LAYOUT}\n"
        f"Init == /\\ flag = 0 /\\ (TypeInvariant)\n"
        f"Next == \\/ x' = 1\n        \\/ \\E a \\in {DOMAIN} : \\E b \\in {DOMAIN} :\n"
        f"             x' = 0 /\\ UNCHANGED <<r, flag>>\n====\n")

SIXTEEN ="{" + ", ".join(map(str, range(17))) + "}"

# (id, module, invariants, check_deadlock)
CASES = [
    ("fresh", whole(step=r"\/ UNCHANGED <<r, x>> \/ /\ x' = 1 /\ UNCHANGED <<r>>"), ["TypeInvariant", "Safe"], True),
    ("reduced", whole(step=r"\/ UNCHANGED <<r, x>> \/ /\ x' = 1 /\ UNCHANGED <<r>>"), ["TypeInvariant"], True),
    ("no-deadlock", whole(step=r"\/ UNCHANGED <<r, x>> \/ /\ x' = 1 /\ UNCHANGED <<r>>"), ["TypeInvariant"], False),
    ("bad", whole(step=r"\/ UNCHANGED <<r, x>> \/ /\ x' = 1 /\ UNCHANGED <<r>>"), ["TypeInvariant", "Bad"], True),
    ("strengthened", whole(init=r"x = 0 /\ TypeInvariant", step=r"x' = 1 /\ UNCHANGED <<r>>"),
     ["TypeInvariant", "Bad"], True),
    ("safe-violation", whole(safe="x = 0"), ["TypeInvariant", "Safe"], True),
    ("doors", DOORS, ["TypeInvariant", "Safe"], True),
    ("doors-bad", DOORS, ["TypeInvariant", "Bad"], True),
    ("doors-deadlock", DEADLOCK, ["TypeInvariant"], True),
    ("doors-shut", DEADLOCK, ["TypeInvariant", "Shut"], False),
    ("calm", CALM, ["TypeInvariant", "Safe"], True),
    # check_whole_values's seven unsupported sources.
    ("cap-string", whole(safe=r'({1} \cap "a") = {}'), ["TypeInvariant", "Safe"], True),
    ("minus-string", whole(safe=r'({1} \ "a") = {1}'), ["TypeInvariant", "Safe"], True),
    ("union-string", whole(safe=r'UNION {"ab"} = {"a","b"}'), ["TypeInvariant", "Safe"], True),
    ("case-step", whole(step=r"(x' = (CASE x = 0 -> 1) /\ FALSE /\ UNCHANGED <<r>>) \/ " + FRAME),
     ["TypeInvariant", "Safe"], True),
    ("case-init", whole(init=r"x \in {0,1} /\ (CASE x = 0 -> 0) = 0 /\ TypeInvariant",
                        typ=r"r \in [i : {0,1}] /\ x \in {0}"), ["TypeInvariant", "Safe"], True),
    ("init-disjunction", whole(init=r"TypeInvariant \/ TypeInvariant"), ["TypeInvariant", "Safe"], True),
    ("implication-step", whole(step=r"(x = 0 => (x = 0 \/ x = 0)) /\ " + FRAME), ["TypeInvariant", "Safe"], True),
    # The other refusals of finite_values.py.
    ("implication-init", whole(init=r"TypeInvariant /\ (x = 0 => x = 0)"), ["TypeInvariant"], True),
    ("layout-outside-init", whole(init=r"x = 0 => TypeInvariant"), ["TypeInvariant"], True),
    ("layout-disjunction", whole(typ=r"r \in [i : {0, 1}] /\ (x \in {0} \/ x \in {1})"), ["TypeInvariant"], True),
    ("layout-unknown", whole(typ=r"r \in [i : {0, 1}] /\ x \notin {2}"), ["TypeInvariant"], True),
    ("layout-forall", whole(typ=r"r \in [i : {0, 1}] /\ \A v \in {0} : x = v"), ["TypeInvariant"], True),
    ("layout-not-equality", whole(typ=r"r \in [i : {0, 1}] /\ \E v \in {0, 1} : x \in {v}"), ["TypeInvariant"], True),
    ("layout-variable-domain", whole(typ=r"r \in [i : {0, 1}] /\ \E v \in {x} : x = v"), ["TypeInvariant"], True),
    ("layout-empty-quantifier", whole(typ=r"r \in [i : {0, 1}] /\ \E v \in {} : x = v"), ["TypeInvariant"], True),
    ("layout-dynamic-subset", whole(typ=r"r \in [i : {0, 1}] /\ x \subseteq {flag}"), ["TypeInvariant"], True),
    ("layout-unresolved", whole(typ=r"r \in [i : {0, 1}] /\ x \in {flag}"), ["TypeInvariant"], True),
    ("layout-non-set", whole(typ=r"r \in [i : {0, 1}] /\ x \in 3"), ["TypeInvariant"], True),
    ("layout-not-ground", whole(typ=r"r \in [i : {0, 1}] /\ x \in (CASE FALSE -> {0} [] TRUE -> {1})"),
     ["TypeInvariant"], True),
    ("layout-powerset", whole(typ=r"r \in [i : {0, 1}] /\ x \subseteq " + SIXTEEN), ["TypeInvariant"], True),
    ("layout-records", whole(typ=f"r \\in [i : {SIXTEEN}, j : {SIXTEEN}, k : {SIXTEEN}, l : {SIXTEEN}] /\\ x \\in {{0,1}}"),
     ["TypeInvariant"], True),
    ("layout-field-domain", whole(typ=r"r \in [i : 0] /\ x \in {0,1}"), ["TypeInvariant"], True),
    ("reserved-name", whole(defs="deadlock == x = x\n"), ["TypeInvariant", "deadlock"], True),
    ("incomplete-action", whole(step="x' = 1"), ["TypeInvariant"], True),
    ("repeated-assignment", whole(step=r"x' = 1 /\ x' = 1 /\ UNCHANGED <<r>>"), ["TypeInvariant"], True),
    ("repeated-frame", whole(step=r"UNCHANGED <<r, x>> /\ UNCHANGED <<x>>"), ["TypeInvariant"], True),
    ("frame-variable", whole(step=r"UNCHANGED x /\ UNCHANGED <<r>>"), ["TypeInvariant"], True),
    ("overlapping-alternatives", whole(step=r"(x = 0 \/ x \in {0, 1}) /\ " + FRAME), ["TypeInvariant"], True),
    ("overlapping-witnesses", whole(step=r"(\E v \in {0, 1} : x \in {0, 1}) /\ " + FRAME), ["TypeInvariant"], True),
    ("action-forall", whole(step=r"(\A v \in {0, 1} : x \in {0, 1}) /\ " + FRAME), ["TypeInvariant"], True),
    ("predicate-forall", whole(safe=r"\A v \in {0, 1} : x \in {0, 1}"), ["TypeInvariant", "Safe"], True),
    ("predicate-if", whole(safe=r"IF x = 0 THEN TRUE ELSE TRUE"), ["TypeInvariant", "Safe"], True),
    ("value-tuple", whole(safe=r"<<x>> = <<x>>"), ["TypeInvariant", "Safe"], True),
    ("value-cup", whole(safe=r"{x} \cup {1} = {0, 1}"), ["TypeInvariant", "Safe"], True),
    ("value-std-definition", whole(safe=r"x \in Nat", extra="EXTENDS Naturals\n"), ["TypeInvariant", "Safe"], True),
    ("case-overlap", whole(safe=r"(CASE x \in {0, 1} -> 0 [] x = 0 -> 0) = 0"), ["TypeInvariant", "Safe"], True),
    ("case-other", whole(safe=r"(CASE x = 0 -> 0 [] OTHER -> 1) = 0"), ["TypeInvariant", "Safe"], True),
    ("select-non-record", whole(safe=r"x.i = 0"), ["TypeInvariant", "Safe"], True),
    ("select-missing", whole(safe=r"r.j = 0"), ["TypeInvariant", "Safe"], True),
    ("except-nested", whole(step=r"r' = [r EXCEPT !.i.k = 0] /\ UNCHANGED <<x>>"), ["TypeInvariant"], True),
    ("except-overlap", whole(step=r"r' = [r EXCEPT !.i = 0, !.i = 1] /\ UNCHANGED <<x>>"), ["TypeInvariant"], True),
    ("except-missing", whole(step=r"r' = [r EXCEPT !.j = 0] /\ UNCHANGED <<x>>"), ["TypeInvariant"], True),
    ("except-non-record", whole(step=r"x' = [x EXCEPT !.i = 0] /\ UNCHANGED <<r>>"), ["TypeInvariant"], True),
    ("except-not-ground", whole(step=r"r' = [r EXCEPT ![x] = 0] /\ UNCHANGED <<x>>"), ["TypeInvariant"], True),
    ("subset-non-set", whole(safe=r"SUBSET 1 = {}"), ["TypeInvariant", "Safe"], True),
    ("partial-predicate", whole(safe=r"(CASE x = 0 -> 0) = 0"), ["TypeInvariant", "Safe"], True),
    ("quantifier-non-set", whole(safe=r"\E v \in 1 : TRUE"), ["TypeInvariant", "Safe"], True),
    ("quantifier-two-domains", whole(safe=r"\E v \in {0}, w \in {1} : x = x"), ["TypeInvariant", "Safe"], True),
    ("quantifier-two-variables", whole(safe=r"\E v, w \in {0} : x = x"), ["TypeInvariant", "Safe"], True),
    ("membership-non-set", whole(safe=r"x \in 1"), ["TypeInvariant", "Safe"], True),
    ("subset-of-integer", whole(safe=r"x \subseteq {1}"), ["TypeInvariant", "Safe"], True),
    ("init-unbound-read", whole(init=r"x = r.i /\ TypeInvariant"), ["TypeInvariant"], True),
    ("init-empty", whole(init=r"TypeInvariant /\ x = 0 /\ x = 1"), ["TypeInvariant"], True),
    ("init-empty-quantifier", whole(init=r"TypeInvariant /\ \E v \in {} : x = v"), ["TypeInvariant"], True),
    ("init-forall", whole(init=r"TypeInvariant /\ \A v \in {0} : x \in {0, 1}"), ["TypeInvariant"], True),
    ("init-outside-alphabet", whole(init=r"x \in {0, 2} /\ TypeInvariant"), ["TypeInvariant"], True),
    ("init-domain-non-set", whole(init=r"x \in 3 /\ TypeInvariant"), ["TypeInvariant"], True),
    ("definition-parameters", whole(defs="P(a) == a = 0\n", safe="P(x)"), ["TypeInvariant", "Safe"], True),
    ("layout-not-variable", whole(typ=r"r \in [i : {0, 1}] /\ 0 \in {0, 1}"), ["TypeInvariant"], True),
    ("layout-unbound", whole(typ=r"r \in [i : {0, 1}]"), ["TypeInvariant"], True),
    ("layout-nonconstant-domain",
     whole(typ=r"r \in [i : {0, 1}] /\ \E v \in (CASE FALSE -> {0} [] TRUE -> {1}) : x = v"), ["TypeInvariant"], True),
    ("init-overlapping-witnesses", whole(init=r"TypeInvariant /\ \E v \in {0, 1} : x \in {0, 1}"), ["TypeInvariant"], True),
    ("init-overlapping-disjuncts", whole(init=r"TypeInvariant /\ (x = 0 \/ x \in {0, 1})"), ["TypeInvariant"], True),
    ("init-incomplete", whole(init=r"TypeInvariant /\ (x = 0 \/ flag = 0)", typ=r"r \in [i : {0, 1}]"),
     ["TypeInvariant"], True),
    ("overlapping-unassigned", whole(step=r"Guard /\ " + FRAME, defs="Guard == x = 0 \\/ x \\in {0, 1}\n"),
     ["TypeInvariant"], True),
    ("predicate-equivalence", whole(safe=r"(x = 0) <=> (x = 0)"), ["TypeInvariant", "Safe"], True),
    ("layout-bits", WIDE, ["TypeInvariant"], True),
    ("definition-recursive", whole(defs="RECURSIVE Z\nZ == 0\n", safe="x = Z"), ["TypeInvariant", "Safe"], True),
    # Comparisons TLC rejects between values of different kinds.
    ("incomparable-eq", whole(safe='x = "a"'), ["TypeInvariant", "Safe"], True),
    ("incomparable-neq", whole(safe='x # "a"'), ["TypeInvariant", "Safe"], True),
    ("incomparable-in", whole(safe=r'x \in {"a"}'), ["TypeInvariant", "Safe"], True),
    ("incomparable-notin", whole(safe=r'x \notin {"a", "b"}'), ["TypeInvariant", "Safe"], True),
    ("incomparable-member", whole(safe=r'x \in (CASE x = x -> {"a"})'), ["TypeInvariant", "Safe"], True),
    ("incomparable-subset", whole(safe=r'{x} \subseteq {"a"}'), ["TypeInvariant", "Safe"], True),
    ("incomparable-field", whole(step=r"""\/ UNCHANGED <<r, x>> \/ /\ r.i = "on" /\ x' = 1 /\ UNCHANGED <<r>>"""),
     ["TypeInvariant", "Safe"], True),
    ("incomparable-set-int", whole(safe=r"{x} # 0"), ["TypeInvariant", "Safe"], True),
    ("incomparable-nested", whole(safe=r'{r} = {[i |-> "a"]}'), ["TypeInvariant", "Safe"], True),
    ("incomparable-enum", whole(safe=r'{x, "a"} = {}'), ["TypeInvariant", "Safe"], True),
    ("incomparable-cap", whole(safe=r'({x} \cap {"a"}) = {}'), ["TypeInvariant", "Safe"], True),
    ("incomparable-alphabet", whole(typ=r'r \in [i : {0, 1}] /\ x \in {0, "a"}'), ["TypeInvariant", "Safe"], True),
    ("lazy-incomplete", LAZY, ["TypeInvariant"], True),
    ("successor-outside",whole(step=r"\/ UNCHANGED <<r, x>> \/ /\ x' = 2 /\ UNCHANGED <<r>>"), ["TypeInvariant"], True),
]

# Models whose replay fixture and fixed-value cells are compared:
# (id, case id, cells as lists of [variable index, value] pairs).
MODELS = [
    ("fresh", "fresh", [[], [[1, ["int", 0]]], [[1, ["int", 1]]], [[0, ["record", [["i", ["int", 1]]]]]],
                        [[0, ["record", [["i", ["int", 0]]]]], [1, ["int", 1]]]]),
    ("doors", "doors", [[], [[2, ["int", 0]]], [[2, ["int", 1]], [3, ["int", 1]]]]),
    ("doors-bad", "doors-bad", [[[2, ["int", 1]]]]),
    ("calm", "calm", [[], [[2, ["int", 1]], [3, ["int", 1]]], [[1, ["set", []]]]]),
]


def config(invariants, check_deadlock):
    text = "INIT Init\nNEXT Next\nINVARIANT " + " ".join(invariants) + "\n"
    return text + ("" if check_deadlock else "CHECK_DEADLOCK FALSE\n")


def document(module, invariants, check_deadlock):
    name = module.split()[2]
    with tempfile.TemporaryDirectory() as scratch:
        folder = Path(scratch)
        (folder / f"{name}.tla").write_text(module)
        (folder / f"{name}.cfg").write_text(config(invariants, check_deadlock))
        exported = subprocess.run([EXPORTER, folder / f"{name}.tla", folder / f"{name}.cfg"],
                                  capture_output=True, text=True, check=False)
    if exported.returncode != 0:
        sys.exit(f"the exporter refused a module:\n{module}\n{exported.stderr}")
    return json.loads(exported.stdout)


def whole_model(doc):
    """The model check_revisions falls back to, or None when the bit-level model binds."""
    try:
        engine.bind_source_model(doc, "TypeInvariant", cudd.BDD(memory_estimate=512 << 20), False, False, None)
    except engine.Unsupported as refused:
        layout = [expr for name, expr in doc["invariants"] if name == "TypeInvariant"]
        if len(layout) != 1 or not finite_values.whole_record_layout(doc, layout[0]):
            raise refused
        return finite_values.FiniteValueModel(doc, layout[0])
    return None


def outcome(module, invariants, check_deadlock):
    doc = document(module, invariants, check_deadlock)
    try:
        model = whole_model(doc)
        if model is None:
            return "bits"
        row, trace = model.check(None)
    except engine.Unsupported as refused:
        return {"refusal": str(refused)}
    return {"row": row, "trace": trace}


def value(plain):
    tag, payload = plain
    if tag == "int" or tag == "str":
        return payload
    if tag == "set":
        return frozenset(value(item) for item in payload)
    return tuple(sorted((field, value(item)) for field, item in payload))


def cell(model, fixed):
    try:
        result = model.check_values(fixed_values=[(index, value(item)) for index, item in fixed])
    except engine.Unsupported as refused:
        return {"refusal": str(refused)}
    result.pop("reached", None)
    return {"result": result}


def main():
    cases = {}
    for ident, module, invariants, check_deadlock in CASES:
        cases[ident] = dict(id=ident, module=module, invariants=invariants, check_deadlock=check_deadlock,
                            outcome=outcome(module, invariants, check_deadlock))
    models = []
    for ident, case, fixed in MODELS:
        entry = cases[case]
        doc = document(entry["module"], entry["invariants"], entry["check_deadlock"])
        cells = [dict(fixed=values, outcome=cell(whole_model(doc), values)) for values in fixed]
        models.append(dict(id=ident, case=case,
                           body=body(entry["module"], config(entry["invariants"], entry["check_deadlock"]), []),
                           cells=cells))
    text = json.dumps(dict(cases=list(cases.values()), models=models), indent=1, separators=(",", ": ")) + "\n"
    if "--check" in sys.argv[1:]:
        if OUT.read_text() != text:
            sys.exit(f"{OUT} is stale")
        return
    OUT.write_text(text)


if __name__ == "__main__":
    main()
