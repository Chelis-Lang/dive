#!/usr/bin/env python3
"""Writes python-text.json: the text CPython produces where the symbolic
engine's results depend on it. tests/pyrepr.rs replays it against
dive_symbolic::pyrepr and dive_symbolic::pyjson.

    python3 -I make_python_text.py            write python-text.json beside this file
    python3 -I make_python_text.py --check    fail if the committed file differs
    python3 -I make_python_text.py --answer   read inputs on stdin, write answers on stdout

Write and --check need CPython 3.11 (Unicode 14.0.0): repr of a character
above U+00FF follows the Unicode database. Standard library only.

Inputs
  A key of the engine's alphabet is written
    "a"                 the model value a (a bare str)
    {"s": "a"}          ("string", "a")
    {"i": 1}            ("int", 1)
    {"b": true}         ("boolean", True)
    {"p": 3}            ("padding", 3)
    {"r": [["f", K]]}   ("record", (("f", K),))
    {"t": [K, ...]}     ("tuple", (K, ...))
    {"u": [K, ...]}     ("subset", (K, ...))
  A JSON value is written
    null, true, "text"  themselves
    {"i": "123"}        an int of any size, in decimal
    {"f": "3ff0..."}    a float, as the 16 hex digits of its IEEE 754 bits
    {"a": [V, ...]}     a list
    {"o": [["k", V]]}   a dict, in insertion order

Answers, one list per case
  strings  [s, repr(s), json.dumps(s), json.dumps(s, ensure_ascii=False)]
           repr is null when s has a character above U+00FF and the interpreter
           is not CPython 3.11 (Unicode 14.0.0), whose table the port carries.
  keys     [K, repr(key), json.dumps(key)]
  orders   [[K, ...], positions in sorted(keys, key=repr) order]
  paths    [[[K, ...], ...], positions in sorted(paths, key=lambda p: tuple(map(repr, p))) order]
  coords   [[[path, K], ...], [repr((path, key)), ...], positions in sorted(key=repr) order,
            json.dumps(sorted(coords, key=repr))]
  floats   [bits, repr(x), json.dumps(x)]
  json     [V, json.dumps(v), json.dumps(v, sort_keys=True), json.dumps(v, separators=(",", ":")),
            obligation_receipt.pack(v), occupancy_predicate's ensure_ascii=False compact text,
            check_named_induction.canonical(v), or null where it raises ValueError for a
            float outside JSON (the message differs between CPython versions)]
"""

import json
import random
import struct
import sys
import unicodedata
from pathlib import Path

TARGET = Path(__file__).with_name("python-text.json")
COMPACT = (",", ":")
# repr of a character above U+00FF follows the Unicode database: the
# committed answers come from CPython 3.11 (Unicode 14.0.0), and another
# version answers null for such a text.
PINNED = sys.version_info[:2] == (3, 11) and unicodedata.unidata_version == "14.0.0"


def key(enc):
    if isinstance(enc, str):
        return enc
    (tag, body), = enc.items()
    if tag == "s":
        return ("string", body)
    if tag == "i":
        return ("int", body)
    if tag == "b":
        return ("boolean", body)
    if tag == "p":
        return ("padding", body)
    if tag == "r":
        return ("record", tuple((name, key(item)) for name, item in body))
    if tag == "t":
        return ("tuple", tuple(map(key, body)))
    if tag == "u":
        return ("subset", tuple(map(key, body)))
    raise ValueError(f"unknown key tag {tag}")


def value(enc):
    if not isinstance(enc, dict):
        return enc
    (tag, body), = enc.items()
    if tag == "i":
        return int(body)
    if tag == "f":
        return struct.unpack(">d", bytes.fromhex(body))[0]
    if tag == "a":
        return [value(item) for item in body]
    if tag == "o":
        return {name: value(item) for name, item in body}
    raise ValueError(f"unknown value tag {tag}")


def positions(items, order):
    return sorted(range(len(items)), key=lambda i: order(items[i]))


def canonical(document):
    try:
        return json.dumps(document, separators=COMPACT, sort_keys=True, allow_nan=False)
    except ValueError:
        return None


def answer(inputs):
    out = {}
    out["strings"] = [
        [s, repr(s) if PINNED or all(ord(c) <= 0xFF for c in s) else None, json.dumps(s),
         json.dumps(s, ensure_ascii=False)]
        for s in inputs.get("strings", [])
    ]
    out["keys"] = [[enc, repr(key(enc)), json.dumps(key(enc))] for enc in inputs.get("keys", [])]
    out["orders"] = [[encs, positions([key(e) for e in encs], repr)] for encs in inputs.get("orders", [])]
    out["paths"] = [
        [paths, positions([tuple(map(key, p)) for p in paths], lambda p: tuple(map(repr, p)))]
        for paths in inputs.get("paths", [])
    ]
    out["coords"] = []
    for coords in inputs.get("coords", []):
        items = [(tuple(map(key, path)), key(member)) for path, member in coords]
        out["coords"].append(
            [coords, [repr(item) for item in items], positions(items, repr), json.dumps(sorted(items, key=repr))]
        )
    out["floats"] = []
    for bits in inputs.get("floats", []):
        x = struct.unpack(">d", bytes.fromhex(bits))[0]
        out["floats"].append([bits, repr(x), json.dumps(x)])
    out["json"] = []
    for enc in inputs.get("json", []):
        v = value(enc)
        out["json"].append([
            enc,
            json.dumps(v),
            json.dumps(v, sort_keys=True),
            json.dumps(v, separators=COMPACT),
            json.dumps(v, ensure_ascii=True, separators=COMPACT, sort_keys=True).encode("ascii").decode(),
            json.dumps(v, ensure_ascii=False, separators=COMPACT),
            canonical(v),
        ])
    return out


def bits(x):
    return struct.pack(">d", x).hex()


NAMES = ["a", "b", "p1", "p10", "p2", "n", "it's", 'say "hi"', "", "x y", "\\", "\t", "\xe9", "A", "_", "~", "\x7f"]
WORDS = ["", "a", "\xe9", "\u4e2d", "\U0001f600", "\uffff", "z", "it's", 'q"', "\n", "\x00", "\x7f", "key", "\u2028", "b\\"]


def random_key(rng, depth):
    kind = rng.randrange(8 if depth > 0 else 5)
    if kind == 0:
        return rng.choice(NAMES)
    if kind == 1:
        return {"s": rng.choice(NAMES)}
    if kind == 2:
        return {"i": rng.choice([0, 1, 2, 9, 10, 11, 100, -1, -10, rng.randrange(-(2**63), 2**63)])}
    if kind == 3:
        return {"b": rng.random() < 0.5}
    if kind == 4:
        return {"p": rng.randrange(300)}
    size = rng.randrange(4)
    if kind == 5:
        return {"r": [[rng.choice(NAMES), random_key(rng, depth - 1)] for _ in range(size)]}
    return {"t" if kind == 6 else "u": [random_key(rng, depth - 1) for _ in range(size)]}


def random_value(rng, depth):
    kind = rng.randrange(8 if depth > 0 else 6)
    if kind == 0:
        return rng.choice([None, True, False])
    if kind == 1:
        return rng.choice(WORDS)
    if kind == 2:
        return {"i": str(rng.choice([0, -7, 2**63, 2**64, -(2**64), rng.randrange(10**30)]))}
    if kind == 3:
        return {"i": str(rng.randrange(-1000, 1000))}
    if kind == 4:
        return {"f": bits(round(rng.random() * 10 ** rng.randrange(-3, 6), 6))}
    if kind == 5:
        return {"f": bits(rng.choice([0.0, -0.0, 0.5, 1e16, 1e-7, float("nan"), float("inf"), -float("inf")]))}
    size = rng.randrange(4)
    if kind == 6:
        return {"a": [random_value(rng, depth - 1) for _ in range(size)]}
    names = rng.sample(WORDS, size)
    return {"o": [[name, random_value(rng, depth - 1)] for name in names]}


def inputs():
    rng = random.Random(1409)
    strings = [chr(c) for c in range(0x100)]
    strings += [
        "", "p1", "p10", "p2", "it's", 'say "hi"', "both ' and \"", "''", '""', "a\\b", "a\\'b", "\\\"", "tab\there",
        "line\nfeed\r\n", "\x00\x01\x1f\x7f\x80\x9f\xa0\xad", "caf\xe9", "\xff\xfe", "a b", "\u0100", "\u0101", "\u4e2d\u6587",
        "\u2028\u2029", "\ufeff", "\ud7ff", "\ue000", "\uffff", "\U00010000", "\U0001f600", "\U0010ffff",
        "a\U0001f600'\"", "\u0378", "\u200b", "e\u0301", "/", "</script>", "\x08\x0c",
    ]

    nest = {"i": 0}
    for layer in range(12):
        nest = [{"t": [nest]}, {"u": [nest, "a"]}, {"r": [["f", nest]]}][layer % 3]
    keys = [
        "a", "p1", "p10", "p2", "it's", 'say "hi"', "both ' and \"", "", "\\", "\n", "\x7f", "caf\xe9", "\xa0\xad",
        "\u0101", "\U000e0001", {"s": "\u20ac"}, {"s": "\u200b"},
        {"s": "a"}, {"s": ""}, {"s": "it's"}, {"s": 'q"'}, {"s": "int"},
        {"i": 0}, {"i": 2}, {"i": 10}, {"i": -1}, {"i": 2**31}, {"i": 2**63 - 1}, {"i": -(2**63)},
        {"b": True}, {"b": False}, {"p": 0}, {"p": 3}, {"p": 255},
        {"t": []}, {"t": [{"i": 1}]}, {"t": [{"i": 1}, "a"]}, {"t": [{"t": []}]}, {"t": [{"t": [{"t": ["a"]}]}]},
        {"u": []}, {"u": ["a"]}, {"u": ["a", "b"]}, {"u": [{"u": []}, {"u": ["a"]}]},
        {"r": []}, {"r": [["f", {"i": 1}]]}, {"r": [["f", "a"], ["g", {"b": True}]]},
        {"r": [["it's", {"s": "x"}], ['q"', {"t": [{"u": [{"p": 1}]}]}]]},
        nest,
    ]
    keys += [random_key(rng, 3) for _ in range(90)]

    orders = [
        [{"i": 2}, {"i": 10}, {"i": 1}, {"i": -1}, {"i": 0}, {"i": 100}, {"i": -10}],
        ["p2", "p10", "p1", {"s": "p1"}, {"i": 1}, {"b": True}, {"p": 0}, {"t": []}, {"u": []}, {"r": []}],
        ["b", "a", "b", {"i": 1}, "a", {"i": 1}, {"t": ["a"]}, {"t": ["a"]}],
        ["it's", "its", 'q"', "'", '"', "a", "", "(", "!", "#", "~"],
        [{"b": True}, {"b": False}, {"s": "True"}, "True", {"i": 1}, {"p": 1}, {"p": 10}, {"p": 2}],
        [{"t": [{"i": 1}]}, {"t": [{"i": 1}, {"i": 2}]}, {"t": []}, {"u": [{"i": 1}]}, {"t": [{"i": 10}]}],
        ["\xe9", "e", "z", "\x7f", "\x80", "\xff", "\xa0", "\xa1", "\n", " "],
        [],
    ]
    orders += [[random_key(rng, 2) for _ in range(rng.randrange(2, 12))] for _ in range(25)]

    paths = [
        [["x"], ["x", {"i": 10}], ["x", {"i": 2}], ["y"], ["x", {"i": 2}, "a"], ["x", {"i": 2}, {"s": "a"}], ["X"]],
        [["f", "p2", "p1"], ["f", "p10", "p2"], ["f", "p1", "p10"], ["f", "p1"], ["f"], ["f", "p1", "p1"]],
        [["v", {"t": [{"i": 1}]}], ["v", {"t": [{"i": 1}, {"i": 0}]}], ["v", {"t": []}], ["v"], ["v"]],
    ]
    paths += [
        [[rng.choice(["x", "y", "it's"])] + [random_key(rng, 1) for _ in range(rng.randrange(3))]
         for _ in range(rng.randrange(2, 10))]
        for _ in range(12)
    ]

    coords = [
        [[["x"], {"i": 10}], [["x"], {"i": 2}], [["x", "a"], {"i": 1}], [["x", {"i": 1}], "a"], [["w"], "a"]],
        [[["s"], "p2"], [["s"], "p10"], [["s"], "p1"], [["s", "p1"], "p1"], [["s", "p1", "p2"], {"b": False}]],
        [[["it's"], {"s": "it's"}], [['q"'], {"u": ["a"]}], [["x"], {"r": [["f", {"i": 1}]]}]],
        [],
    ]
    coords += [
        [[[rng.choice(["x", "y"])] + [random_key(rng, 1) for _ in range(rng.randrange(3))], random_key(rng, 1)]
         for _ in range(rng.randrange(1, 8))]
        for _ in range(8)
    ]

    floats = [
        0.0, -0.0, 1.0, -1.0, 0.1, 0.5, 0.1 + 0.2, 1 / 3, 2 / 3, 100.0, 1e15, 9999999999999998.0, 1e16, -1e16,
        1.2345e16, 123456789012345680.0, 1e17, 1e21, 1e22, 1e23, 1e100, 0.001, 0.0001, 0.00012345, 0.00001, 1.5e-5,
        -1e-5, 1e-7, 1e-10, 5e-324, 2.2250738585072014e-308, 2.225073858507201e-308, 1.7976931348623157e308,
        2.0**53, 2.0**53 + 2, 4.35, 0.3, 2.5, 1e-323, 9.5e-322, 0.000123, 12.345678, 3.000001, 0.999999, 1234567.891,
        float("nan"), float("inf"), -float("inf"),
    ]
    floats = [bits(x) for x in floats]
    floats += [bits(round(rng.random() * 10 ** rng.randrange(-4, 5), 6)) for _ in range(60)]
    floats += [f"{rng.getrandbits(64):016x}" for _ in range(120)]
    floats += [bits(float(f"{rng.randrange(1, 10**rng.randrange(1, 18))}e{rng.randrange(-30, 30)}")) for _ in range(60)]
    # Exactly midway between two shortest candidates: repr rounds the last digit to even.
    floats += [bits(float(2**50 + rng.randrange(2**50)) + q) for q in (0.25, 0.75) for _ in range(12)]
    floats += [bits(float((rng.randrange(10**15, 10**16) * 10 + 5) * 10 ** rng.randrange(1, 8))) for _ in range(24)]
    floats += ["c319822c4082a4b5", "4314eebc423024f5"]

    deep = {"i": "1"}
    for layer in range(40):
        deep = {"a": [deep]} if layer % 2 else {"o": [["k", deep]]}
    values = [
        None, True, False, "", "a", {"i": "0"}, {"i": "-7"}, {"i": str(3**256)}, {"i": str(-(3**256))},
        {"i": str(2**64)}, {"i": str(10**40 + 1)}, {"i": str(2**63 - 1)},
        {"f": bits(0.0)}, {"f": bits(-0.0)}, {"f": bits(0.5)}, {"f": bits(1e16)}, {"f": bits(1.5e-5)},
        {"f": bits(0.000123)}, {"f": bits(float("nan"))}, {"f": bits(float("inf"))}, {"f": bits(-float("inf"))},
        {"a": []}, {"o": []}, {"a": [{"a": []}, {"o": []}]}, {"a": [None, True, {"i": "1"}, "x"]},
        {"o": [["verdict", "success"], ["distinct", {"i": "3"}], ["invariants", {"a": ["TypeOK"]}],
               ["seconds", {"f": bits(0.001234)}]]},
        {"o": [["b", {"i": "1"}], ["a", {"i": "2"}], ["B", {"i": "3"}], ["", {"i": "4"}], ["aa", {"i": "5"}]]},
        {"o": [["\U0001f600", {"i": "1"}], ["\uffff", {"i": "2"}], ["\xe9", {"i": "3"}], ["z", {"i": "4"}],
               ["\ue000", {"i": "5"}], ["\U00010000", {"i": "6"}], ["e\u0301", {"i": "7"}]]},
        {"o": [["10", None], ["9", None], ["1", None], ["a b", None], ["a", None], ["a\"", None], ["a\\", None]]},
        {"o": [["z", {"o": [["y", {"o": [["x", None], ["w", None]]}], ["a", {"a": [{"o": [["d", None], ["c", None]]}]}]]}],
               ["m", None]]},
        {"a": ["\x00\x1f\x7f\x80", "\u2028\u2029", "\"\\/", "\b\f\n\r\t", "\xe9\u4e2d\U0001f600\U0010ffff", "\ufeff\ud7ff"]},
        {"o": [["nan", {"a": [{"f": bits(float("nan"))}]}]]},
        deep,
    ]
    values += [random_value(rng, 3) for _ in range(45)]
    return dict(strings=strings, keys=keys, orders=orders, paths=paths, coords=coords, floats=floats, json=values)


def render(answers):
    lines = []
    for name, cases in answers.items():
        rows = ",\n".join(json.dumps(case, separators=COMPACT) for case in cases)
        lines.append(f"{json.dumps(name)}:[\n{rows}\n]" if cases else f"{json.dumps(name)}:[]")
    return "{\n" + ",\n".join(lines) + "\n}\n"


def main(argv):
    if argv == ["--answer"]:
        sys.stdout.write(json.dumps(answer(json.load(sys.stdin)), separators=COMPACT) + "\n")
        return 0
    if not PINNED:
        print("writing or checking the vectors needs CPython 3.11 (Unicode 14.0.0)", file=sys.stderr)
        return 2
    text = render(answer(inputs()))
    if argv == ["--check"]:
        if TARGET.read_text(encoding="ascii") != text:
            print(f"{TARGET.name} differs from this interpreter's output", file=sys.stderr)
            return 1
        return 0
    if argv:
        print(__doc__, file=sys.stderr)
        return 2
    TARGET.write_text(text, encoding="ascii")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
