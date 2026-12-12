#!/usr/bin/env python3
"""Writes seal.json: what the Python engine's receipt and obligation-cache code
answers for fixed inputs. tests/seal.rs replays it against dive_symbolic::seal.

    python3 -I make_seal.py            write seal.json beside this file
    python3 -I make_seal.py --check    fail if the committed file differs

The code under test is the engine's own: obligation_receipt.pack,
ObligationReceipt and VerifiedObligations are imported from scripts/symbolic.
Three things are injected, because the Rust engine defines them differently or
takes them as arguments:

  the implementation identity  obligation_receipt.implementation returns
                               IMPLEMENTATION instead of hashing the worker's
                               files, and the cache context is
                               sha256(pack([format, namespace, IMPLEMENTATION]))
  the key                      KEY, instead of the file DIVE_SYMBOLIC_PROOF_KEY names
  the diagrams                 a reduced ordered BDD with complemented edges
                               written here, in place of dd.cudd, so the script
                               needs the standard library only

Fields
  A function is written [negated, [[bit name, value], ...]]: the cube of those
  bit values, complemented when negated. [false, []] is true.

  seals    [value, sha256(pack(value)) hex, HMAC(KEY, pack(value)) hex]
  closure  the model parts, then "context" and "actions" (one digest per effect,
           in order), "encoded" [[effect positions, receipt.encode of them]] and
           "checked" [[label, receipt, effect positions receipt.checked accepts]]
  cache    "namespace" and "context"; "scenario": the file and the finish()
           results of test_verified_obligations.py's four proofs under KEY;
           "inputs" [[label, file text or null for no file, status read() gives,
           the file finish() then writes or null]]
"""

import hashlib
import hmac
import json
import sys
import types
from pathlib import Path
from tempfile import TemporaryDirectory

TARGET = Path(__file__).with_name("seal.json")
ENGINE = Path(__file__).resolve().parents[4] / "scripts" / "symbolic"
IMPLEMENTATION = "dive-symbolic 0.0.0-oracle"
KEY = bytes(range(101, 133))

sys.modules["dd"] = types.ModuleType("dd")
sys.modules["dd"].cudd = sys.modules["dd.cudd"] = types.ModuleType("dd.cudd")
sys.path.insert(0, str(ENGINE))
import obligation_receipt  # noqa: E402
import verified_obligations  # noqa: E402
from obligation_receipt import ObligationReceipt, pack  # noqa: E402
from verified_obligations import VerifiedObligations  # noqa: E402

obligation_receipt.implementation = lambda exporter: IMPLEMENTATION


class Node:
    """An edge of a reduced ordered BDD in CUDD's normal form: the high edge of
    a node is never complemented."""

    def __init__(self, manager, key, negated):
        self.manager, self.key, self.negated = manager, key, negated

    def __invert__(self):
        return self.manager.edge(self.key, not self.negated)

    var = property(lambda self: self.key[0])
    low = property(lambda self: self.key[1])
    high = property(lambda self: self.key[2])


class Manager:
    def __init__(self, bits):
        self.bits = bits
        self.edges = {}
        self.true = self.edge(None, False)
        self.false = ~self.true

    def edge(self, key, negated):
        return self.edges.setdefault((key, negated), Node(self, key, negated))

    def node(self, var, low, high):
        if low is high:
            return low
        if high.negated:
            return ~self.node(var, ~low, ~high)
        return self.edge((var, low, high), False)

    def function(self, spec):
        negated, literals = spec
        values = dict(literals)
        assert len(values) == len(literals) and set(values) <= set(self.bits)
        result = self.true
        for bit in reversed(self.bits):
            if bit in values:
                result = self.node(bit, self.false, result) if values[bit] else self.node(bit, result, self.false)
        return ~result if negated else result


class Bit:
    def __init__(self, var):
        self.var = var


def seals():
    values = [
        None, [], {}, "", 0, [IMPLEMENTATION, 1], {"b": [None, True, False], "a": {"z": -7, "é": "é \U0001f600"}},
        ["dive-finite-induction-certificate-v1", IMPLEMENTATION, {"predicate": {"columns": ["x"], "inside": [[0], [1]]}}],
        [1.5, -3, "\"\\\n\x7f"],
    ]
    return [[value, hashlib.sha256(pack(value)).hexdigest(), hmac.digest(KEY, pack(value), "sha256").hex()]
            for value in values]


def closure():
    bits = ["v0b0", "v0b1", "v1b0", "counter"]
    manager = Manager(bits)
    case = {
        "bits": bits,
        "names": ["pc", "owner"],
        "layout": [[["pc"], ["v0b0", "v0b1"], [["string", "idle"], ["string", "busy"], ["string", "done"]]],
                   [["owner", ["int", 1]], ["v1b0"], [False, True]]],
        "bindings": [{"N": {"int": 2}, "Procs": ["p1", "p2"]}, {"Limit": "é"}, ["counter"], "tlc"],
        "property": "Safe",
        "candidate": [True, [["v0b0", True], ["v0b1", True]]],
        "constraint": [False, []],
        "initial": [False, [["v0b0", False], ["v0b1", False], ["v1b0", False]]],
        "invalid_sources": [True, []],
        "properties": [["Safe", [True, [["v0b1", True], ["v1b0", True]]]], ["TypeOK", [False, []]]],
        "effects": [
            [[False, [["v0b0", False]]], [["v0b0", [False, []]], ["v1b0", [False, [["v1b0", False]]]]]],
            [[False, [["v0b0", True], ["v1b0", True]]], [["v1b0", [True, []]], ["v0b1", [False, [["counter", True]]]]]],
            [[False, []], []],
            # The same effect as the first: one digest, two positions.
            [[False, [["v0b0", False]]], [["v1b0", [False, [["v1b0", False]]]], ["v0b0", [False, []]]]],
        ],
    }
    f = manager.function
    model = types.SimpleNamespace(
        b=manager,
        names=case["names"],
        layout={to_tuple(path): ([Bit(name) for name in fields], choices) for path, fields, choices in case["layout"]},
        doc={"constants": case["bindings"][0], "overrides": case["bindings"][1], "profile": case["bindings"][3]},
        counters=set(case["bindings"][2]),
        constraint=f(case["constraint"]),
        initial=f(case["initial"]),
        invalid_sources=f(case["invalid_sources"]),
        properties=[(name, f(spec)) for name, spec in case["properties"]],
    )
    keys = [(f(guard), frozenset((name, f(spec)) for name, spec in update)) for guard, update in case["effects"]]
    model.effects = dict.fromkeys(keys)
    args = types.SimpleNamespace(exporter="unused", property_proof=case["property"])
    receipt = ObligationReceipt(model, f(case["candidate"]), args, KEY)

    def positions(accepted):
        return [index for index, key in enumerate(keys) if key in accepted]

    case["context"] = receipt.context
    case["actions"] = [receipt.actions[key] for key in keys]
    case["encoded"] = [[checked, receipt.encode([keys[i] for i in checked])]
                       for checked in ([], [2], [1, 0], [0, 1, 2, 3])]
    signed = receipt.encode([keys[1], keys[2]])

    def edited(**changes):
        return {**signed, **changes}

    def resigned(rows):
        return edited(actions=rows, mac=hmac.digest(KEY, pack([receipt.context, rows]), "sha256").hex())

    other = ObligationReceipt(model, f([False, [["v0b0", True]]]), args, KEY).encode([])
    rows = signed["actions"]
    candidates = [
        ["authentic", signed],
        ["extra member", edited(note="ignored")],
        ["unsorted and repeated rows, signed", resigned([rows[1], rows[0], rows[1]])],
        ["unknown row, signed", resigned([*rows, "0" * 64])],
        ["no rows, signed", resigned([])],
        ["another candidate's receipt", other],
        ["another key", edited(mac=hmac.digest(bytes(32), pack([receipt.context, rows]), "sha256").hex())],
        ["row added without the key", edited(actions=[*rows, case["actions"][0]])],
        ["row removed without the key", edited(actions=rows[:1])],
        ["zero mac", edited(mac="0" * 64)],
        ["upper-case mac", edited(mac=signed["mac"].upper())],
        ["short mac", edited(mac=signed["mac"][:63])],
        ["mac is not text", edited(mac=7)],
        ["rows are not a list", edited(actions={})],
        ["short row, signed", resigned([rows[0][:63]])],
        ["row is not text, signed", resigned([7])],
        ["not ASCII row, signed", resigned(["é" * 64])],
        ["no context", {name: value for name, value in signed.items() if name != "context"}],
        ["not an object", [signed]],
        ["null", None],
    ]
    case["checked"] = [[label, value, positions(receipt.checked(value))] for label, value in candidates]
    return case


def to_tuple(value):
    return tuple(map(to_tuple, value)) if isinstance(value, list) else value


def cache(root):
    path = root / "proof.json"
    namespace = ["bdd-v1", "Spec", "0" * 64, {"layout": [["pc"], ["v0b0"]]}, "current"]

    def proof(namespace=namespace):
        # A disabled instance, then the key and the context this script injects.
        result = VerifiedObligations(None, namespace, [])
        result.path, result.secret = path, KEY
        result.context = hashlib.sha256(pack(["source-obligation-cache-v1", namespace, IMPLEMENTATION])).hexdigest()
        result.prior, result.prior_groups, result.input_status = result.read()
        return result

    def unexpected():
        raise AssertionError("reused proof must not run a solver")

    # test_verified_obligations.py, with the key and the identity fixed.
    inputs = ["exact admitted action", "all configured conjuncts", "closed destination"]
    first = proof()
    assert first.unsat(["premise", "bad goal"], lambda: True)
    assert not first.unsat(["premise", "reachable goal"], lambda: False, remember_sat=True)
    assert first.group(inputs) is None
    first.group_proved(inputs, dict(action="Move", feasible=1))
    scenario = {"first": json.dumps(first.finish()), "file": path.read_text("ascii")}
    current = proof()
    assert current.unsat(["premise", "bad goal"], unexpected)
    assert not current.unsat(["premise", "reachable goal"], unexpected, remember_sat=True)
    assert current.group(inputs)["feasible"] == 1
    assert current.group([*inputs, "new requirement"]) is None
    scenario["current"] = json.dumps(current.finish())
    assert path.read_text("ascii") == scenario["file"]
    changed = proof([*namespace[:-1], "changed premises"])
    assert changed.group(inputs) is None
    assert not changed.unsat(["premise", "bad goal"], lambda: False)
    scenario["changed"] = json.dumps(changed.finish())
    data = json.loads(scenario["file"])
    data["mac"] = "0" * 64
    path.write_text(json.dumps(data))
    untrusted = proof()
    assert not untrusted.unsat(["premise", "bad goal"], lambda: False)
    assert untrusted.group(inputs) is None
    scenario["untrusted"] = json.dumps(untrusted.finish())
    assert json.loads(scenario["current"])["retained"] == 2
    assert json.loads(scenario["untrusted"])["input"] == "unauthenticated"

    context = first.context
    good = json.loads(scenario["file"])

    def signed(text):
        """`text` with MAC replaced by the tag of what Python reads from it."""
        read = json.loads(text.replace("MAC", "0" * 64))
        return text.replace("MAC", first.tag(read["obligations"], read["groups"]))

    def document(**changes):
        return json.dumps({**good, **changes})

    row = good["obligations"][0]
    exotic = ('{"context": "%s", "mac": "MAC", "obligations": ["%s"], "groups": {"n": [1.5, 1e22, 1E-7, -0.0, -0, '
              '1237940039285380274899124224, NaN, -Infinity, 0.1], "t": "é\\ud83d\\ude00\\/\\u00e9\\n", '
              '"d": {"b": null, "a": [true, false, {}]}, "twice": 1, "twice": [2]}}') % (context, row)
    texts = [
        ["no file", None],
        ["empty", ""],
        ["not JSON", "not json"],
        ["trailing text", scenario["file"] + "x"],
        ["trailing comma", scenario["file"].rstrip("}\n") + ",}"],
        ["raw control character", document(note="a\tb").replace("\\t", "\t")],
        ["an array", "[]"],
        ["null", "null"],
        ["no members", "{}"],
        ["authentic", scenario["file"]],
        ["authentic, other spacing and order", signed(json.dumps({**good, "mac": "MAC"}, indent=1, sort_keys=False))],
        ["authentic, byte order mark", "﻿" + scenario["file"]],
        ["authentic, unusual values", signed(exotic)],
        ["authentic, extra member", document(note="ignored")],
        ["another namespace", document(context="0" * 64)],
        ["context is not text", document(context=None)],
        ["zero mac", document(mac="0" * 64)],
        ["upper-case mac", document(mac=good["mac"].upper())],
        ["mac is not text", document(mac=None)],
        ["row removed without the key", document(obligations=good["obligations"][:1])],
        ["evidence edited without the key", scenario["file"].replace('"feasible":1', '"feasible":2')],
        ["groups dropped without the key", document(groups={})],
        ["short row, signed", signed(document(obligations=[row[:63]], mac="MAC"))],
        ["not ASCII row, signed", signed(document(obligations=["é" * 64], mac="MAC"))],
        ["groups are a list", document(groups=[])],
        ["no obligations", json.dumps({name: value for name, value in good.items() if name != "obligations"})],
    ]
    assert "\t" in texts[5][1] and '"feasible":2' in texts[20][1]
    rows = []
    for label, text in texts:
        path.unlink(missing_ok=True)
        if text is not None:
            path.write_bytes(text.encode("utf-8"))
        reader = proof()
        path.unlink(missing_ok=True)
        reader.finish()
        rows.append([label, text, reader.input_status, path.read_text("ascii") if path.exists() else None])
    return {"namespace": namespace, "context": context, "scenario": scenario, "inputs": rows}


def build():
    with TemporaryDirectory(prefix="dive-seal-") as directory:
        document = {"implementation": IMPLEMENTATION, "key": KEY.hex(), "seals": seals(),
                    "closure": closure(), "cache": cache(Path(directory))}
    return json.dumps(document, ensure_ascii=True, separators=(",", ":")) + "\n"


def main():
    text = build()
    if sys.argv[1:] == ["--check"]:
        if TARGET.read_text("ascii") != text:
            sys.exit(f"{TARGET.name} differs from what {Path(__file__).name} writes")
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        TARGET.write_text(text, "ascii")


if __name__ == "__main__":
    main()
