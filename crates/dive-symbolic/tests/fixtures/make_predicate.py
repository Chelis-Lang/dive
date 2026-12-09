"""Regenerate predicate.json: what the Python engine's induction.py writes and reads.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_predicate.py

`--check` compares with the committed file instead of writing it. The output
does not depend on PYTHONHASHSEED. tests/predicate.rs replays every case
against dive_symbolic::predicate.

The code under test is the engine's own: induction.encode, store, read,
decode and load from scripts/symbolic, on dd.cudd in the engine's variable
order. A model is `bits` state bits named as the engine names them; only its
`b` and `variables` are read.

Fields
  ops      make_cudd_counts.py's program: op i builds function i
  written  [{name, f, width, receipt, file}]: induction.store of function f
           over b0 .. b<width-1>, with the receipt when it is not null
  encoded  [{name, f, width, max_nodes, error}]: induction.encode with that
           node limit; error is null when it succeeds
  read     [{name, width, input, error, file, receipt}]: induction.load of the
           input bytes (hex) with include_receipt=True. On success, file is
           induction.store of the loaded function and receipt what load
           returned beside it; error is [exception type, str(exception)]
  limits   cases at a small limit ("decode": `count` copies of [0,-1,1]
           decoded with max_nodes) and at the real limits, built by rule so the file stays small:
           "read" pads a true predicate with spaces to `size` bytes; "nodes"
           lists `count` copies of [0,-1,1]; "chain" stores b0 /\\ ... /\\
           b<count-1>; "receipt" stores b0 with the receipt {"pad": "x" * k}
           where k makes the signed file `size` bytes. Each records the error,
           or the length and SHA-256 of what was written
"""

import gc
import hashlib
import json
import sys
import tempfile
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "symbolic"))
sys.path.insert(0, str(HERE))

from dd import cudd  # noqa: E402

import induction  # noqa: E402
from make_cudd_counts import Group  # noqa: E402

OUTPUT = HERE / "predicate.json"
BITS = 24
KNOWN = (ValueError, KeyError, TypeError, IndexError, RecursionError)


def model(b, width):
    return types.SimpleNamespace(b=b, variables=[f"b{i}" for i in range(width)])


def failure(error):
    return [type(error).__name__, str(error)]


class Cases:
    def __init__(self):
        self.g = Group("predicate", BITS)
        self.written, self.encoded, self.read, self.limits = [], [], [], []
        self.dir = Path(tempfile.mkdtemp())

    def model(self, width):
        return model(self.g.b, width)

    def store(self, m, u, receipt=None):
        path = self.dir / "out.json"
        induction.store(path, m, u, receipt)
        return path.read_bytes()

    def write(self, name, f, width, receipt=None):
        data = self.store(self.model(width), f.u, receipt)
        self.written.append(dict(name=name, f=f.i, width=width, receipt=receipt, file=data.decode("ascii")))
        # Python reads back what it wrote, to the same function.
        assert induction.load(self.dir / "out.json", self.model(width)) == f.u, name

    def encode(self, name, f, width, max_nodes):
        try:
            induction.encode(self.model(width), f.u, max_nodes)
            error = None
        except KNOWN as err:
            error = failure(err)
        self.encoded.append(dict(name=name, f=f.i, width=width, max_nodes=max_nodes, error=error))

    def load(self, name, width, data):
        if isinstance(data, str):
            data = data.encode("utf-8")
        path = self.dir / "in.json"
        path.write_bytes(data)
        m = self.model(width)
        case = dict(name=name, width=width, input=data.hex(), error=None, file=None, receipt=None)
        try:
            states, receipt = induction.load(path, m, include_receipt=True)
            case.update(file=self.store(m, states).decode("ascii"), receipt=receipt)
        except KNOWN as err:
            case["error"] = failure(err)
        self.read.append(case)


def doc(nodes, root, **extra):
    return json.dumps({"format": "finite-state-predicate-v1", "nodes": nodes, "root": root, **extra})


def functions(c):
    g = c.g
    x = [g.bit(i) for i in range(BITS)]
    c.write("true", g.true, 3)
    c.write("false", g.false, 3)
    c.write("bit", x[0], 1)
    c.write("not-bit", ~x[2], 3)
    c.write("and", x[0] & ~x[1], 2)
    c.write("or", x[1] | x[3], 4)
    c.write("ite", g.ite(x[0], x[1] ^ x[2], ~x[3]), 4)
    parity = g.parity(range(0, 2 * BITS, 2))
    c.write("parity", parity, BITS)
    c.write("even-parity", ~parity, BITS)
    # Two 6-bit numbers, interleaved: x < y.
    less = g.false
    for i in range(6):
        a, b = x[2 * i], x[2 * i + 1]
        less = (~a & b) | (a.equiv(b) & less)
    c.write("less", less, 12)
    # At most two of the first twelve bits.
    none, one, two = g.true, g.false, g.false
    for bit in x[:12]:
        two = (two & ~bit) | (one & bit)
        one = (one & ~bit) | (none & bit)
        none = none & ~bit
    at_most_two = none | one | two
    c.write("at-most-two", at_most_two, 12)
    # A layered reach set as the engine stores one: a counter on bits 0..3
    # with a flag on bit 4 that is set only at 15.
    counter = g.false
    for value in range(16):
        state = g.all(x[i] if value >> i & 1 else ~x[i] for i in range(4))
        counter = counter | (state & (x[4] if value == 15 else ~x[4]))
    c.write("counter", counter, 5)
    # Every bit of a wider model is free but one.
    c.write("free-bits", ~x[7], BITS)

    # Receipt members are in sorted order, so a reader that sorts them (the
    # test reads this file with serde_json) keeps Python's order.
    receipt = {"actions": ["cd" * 32, "ef" * 32], "context": "ab" * 32, "mac": "01" * 32}
    c.write("signed", at_most_two, 12, receipt)
    c.write("signed-true", g.true, 0, receipt)
    c.write("signed-null", x[0], 1, {"mac": None, "nested": [1.5, -0.0, True, "é\U0001f600"]})

    size = at_most_two.u.dag_size - 1
    for max_nodes in (size - 1, size, size + 1):
        c.encode(f"at-most-two-{max_nodes}", at_most_two, 12, max_nodes)
    c.encode("false-0", g.false, 1, 0)
    c.encode("bit-0", x[0], 1, 0)
    c.encode("bit-1", x[0], 1, 1)


def files(c):
    c.load("true", 1, doc([], 1))
    c.load("false", 1, doc([], -1))
    c.load("bit", 2, doc([[1, -1, 1]], 2))
    c.load("complement", 2, doc([[1, -1, 1]], -2))
    # Unreduced: a node whose children agree, and the same node twice.
    c.load("unreduced", 2, doc([[0, 1, 1], [1, -1, 1], [1, -1, 1], [0, 3, -4]], 5))
    # Unordered: a parent below its child in the variable order.
    c.load("unordered", 3, doc([[0, -1, 1], [2, 2, -2], [1, 3, 1]], -4))
    # The root need not be the last node.
    c.load("early-root", 2, doc([[0, -1, 1], [1, -1, 2]], 2))
    c.load("compact", 2, '{"format":"finite-state-predicate-v1","nodes":[[1,-1,1]],"root":-2}\n')
    c.load("spaced", 2, ' \t\r\n{ "root" : 2 , "nodes" : [ [ 1 , 1 , -1 ] ] ,'
           ' "format" : "finite-state-predicate-v1" } \n ')
    c.load("extra-members", 1, doc([[0, -1, 1]], 2, extra=[1, {"a": None}], big=10 ** 40, nan=float("nan")))
    c.load("receipt", 1, doc([[0, -1, 1]], 2, closure_receipt={"context": "00", "actions": [], "mac": "11"}))
    c.load("receipt-null", 1, doc([[0, -1, 1]], 2, closure_receipt=None))
    c.load("receipt-list", 1, doc([[0, -1, 1]], 2, closure_receipt=[1, 2]))
    c.load("repeated-member", 2, '{"format":"x","nodes":[[1,-1,1]],"root":1,"root":-2,'
           '"format":"finite-state-predicate-v1"}')
    c.load("escaped-format", 1, '{"format":"finite-state-predicate-\\u0076\\u0031","nodes":[],"root":1}')
    c.load("bom", 1, b"\xef\xbb\xbf" + doc([], 1).encode())
    c.load("utf16-le", 1, doc([[0, -1, 1]], 2).encode("utf-16-le"))
    c.load("utf16-be", 1, doc([[0, -1, 1]], -2).encode("utf-16-be"))
    c.load("utf16-bom", 1, doc([], 1).encode("utf-16"))
    c.load("utf32-le", 1, doc([[0, -1, 1]], 2).encode("utf-32-le"))
    c.load("utf32-be", 1, doc([], -1).encode("utf-32-be"))
    c.load("utf32-bom", 1, doc([], 1).encode("utf-32"))
    c.load("surrogate-member", 1, '{"format":"finite-state-predicate-v1","nodes":[],"root":1,"x\\ud800":0}')
    c.load("surrogate-utf8", 1, b'{"format":"finite-state-predicate-v1","nodes":[],"root":1,"\xed\xa0\x80":0}')
    c.load("nodes-empty-object", 1, '{"format":"finite-state-predicate-v1","nodes":{},"root":-1}')
    c.load("nodes-empty-string", 1, '{"format":"finite-state-predicate-v1","nodes":"","root":1}')
    c.load("float-exponent", 1, doc([], 1, x="1E+400", y=None).replace('"1E+400"', "1E+400"))
    c.load("deep-member", 1, doc([], 1)[:-1] + ',"deep":' + "[" * 500 + "]" * 500 + "}")

    # Python's own refusals.
    c.load("wrong-format", 1, doc([], 1).replace("v1", "v2"))
    c.load("format-not-string", 1, '{"format":1,"nodes":[],"root":1}')
    c.load("format-first", 1, '{"format":"other"}')
    c.load("bit-too-large", 2, doc([[2, -1, 1]], 2))
    c.load("bit-negative", 2, doc([[-1, -1, 1]], 2))
    c.load("bit-boolean", 2, doc([[True, -1, 1]], 2))
    c.load("bit-float", 2, doc([[0.0, -1, 1]], 2))
    c.load("bit-huge", 2, doc([[10 ** 30, -1, 1]], 2))
    c.load("bit-string", 2, doc([["0", -1, 1]], 2))
    c.load("bit-before-edges", 2, doc([[5, 0, 0]], 2))
    c.load("edge-zero", 2, doc([[0, 0, 1]], 2))
    c.load("edge-forward", 2, doc([[0, -1, 2]], 2))
    c.load("edge-self", 2, doc([[0, -1, 1], [1, 3, 1]], 3))
    c.load("edge-low", 2, doc([[0, 7, 1]], 2))
    c.load("edge-boolean", 2, doc([[0, True, 1]], 2))
    c.load("edge-float", 2, doc([[0, -1.0, 1]], 2))
    c.load("edge-huge", 2, doc([[0, -1, -(10 ** 30)]], 2))
    c.load("root-zero", 1, doc([], 0))
    c.load("root-forward", 1, doc([[0, -1, 1]], 3))
    c.load("root-string", 1, doc([], "1"))
    c.load("nodes-object", 2, '{"format":"finite-state-predicate-v1","nodes":{"abc":1},"root":1}')
    c.load("nodes-string", 2, '{"format":"finite-state-predicate-v1","nodes":"abc","root":1}')
    c.load("node-object", 2, doc([{"a": 1, "b": 2, "c": 3}], 2))
    c.load("node-string", 2, doc(["012"], 2))
    c.load("after-error-nodes", 1, doc([[0, -1, 1], [9, -1, 1]], 2))

    # Python's accidental refusals.
    c.load("not-json", 1, "{")
    c.load("empty", 1, "")
    c.load("trailing-data", 1, doc([], 1) + " x")
    c.load("trailing-comma", 1, '{"format":"finite-state-predicate-v1","nodes":[],"root":1,}')
    c.load("leading-zero", 1, '{"format":"finite-state-predicate-v1","nodes":[],"root":01}')
    c.load("control-character", 1, '{"format":"finite-state-predicate-v1\t","nodes":[],"root":1}')
    c.load("bad-escape", 1, '{"format":"finite-state-predicate-v1\\x","nodes":[],"root":1}')
    c.load("bad-unicode", 1, b'{"format":"\xff","nodes":[],"root":1}')
    c.load("odd-utf16", 1, doc([], 1).encode("utf-16-le") + b"\x20")
    c.load("long-integer", 1, doc([], 1, n=None).replace("null", "1" * 4301))
    c.load("integer-at-limit", 1, doc([], 1, n=None).replace("null", "1" * 4300))
    c.load("deep-nesting", 1, doc([], 1)[:-1] + ',"deep":' + "[" * 5000 + "]" * 5000 + "}")
    # Deeper than CPython reads under check.py's recursion limit, within the
    # Rust reader's 1000 levels (the document object is the first).
    c.load("deeper-than-python", 1, doc([], 1)[:-1] + ',"deep":' + "[" * 999 + "]" * 999 + "}")
    c.load("list-document", 1, "[]")
    c.load("string-document", 1, '"finite-state-predicate-v1"')
    c.load("number-document", 1, "1")
    c.load("no-format", 1, '{"nodes":[],"root":1}')
    c.load("no-nodes", 1, '{"format":"finite-state-predicate-v1","root":1}')
    c.load("no-root", 1, '{"format":"finite-state-predicate-v1","nodes":[[0,-1,1]]}')
    c.load("root-after-nodes", 1, '{"format":"finite-state-predicate-v1","nodes":[[3,-1,1]]}')
    c.load("nodes-number", 1, '{"format":"finite-state-predicate-v1","nodes":3,"root":1}')
    c.load("nodes-null", 1, '{"format":"finite-state-predicate-v1","nodes":null,"root":1}')
    c.load("node-short", 1, doc([[0, -1]], 2))
    c.load("node-long", 1, doc([[0, -1, 1, 1]], 2))
    c.load("node-number", 1, doc([7], 2))
    c.load("node-null", 1, doc([None], 2))
    c.load("nodes-long-string", 2, '{"format":"finite-state-predicate-v1","nodes":"ab","root":1}')

    # The reader's node limit, at a small limit.
    for count in (2, 3, 4):
        m = c.model(1)
        try:
            induction.decode(json.loads(doc([[0, -1, 1]] * count, 2)), m, max_nodes=3)
            error = None
        except KNOWN as err:
            error = failure(err)
        c.limits.append(dict(name=f"decode-{count}-of-3", kind="decode", count=count, max_nodes=3, error=error))


def digest(data):
    return dict(length=len(data), sha256=hashlib.sha256(data).hexdigest())


def limits(c):
    path = c.dir / "limit.json"
    small = doc([], 1).encode()
    for size in (induction.MAX_BYTES - 1, induction.MAX_BYTES, induction.MAX_BYTES + 1):
        path.write_bytes(small + b" " * (size - len(small)))
        try:
            induction.load(path, c.model(1))
            error = None
        except KNOWN as err:
            error = failure(err)
        c.limits.append(dict(name=f"read-{size}", kind="read", size=size, error=error))

    for count in (induction.MAX_NODES - 1, induction.MAX_NODES, induction.MAX_NODES + 1):
        path.write_text(doc([[0, -1, 1]] * count, 2))
        case = dict(name=f"nodes-{count}", kind="nodes", count=count, error=None)
        try:
            case.update(digest(c.store(c.model(1), induction.load(path, c.model(1)))))
        except KNOWN as err:
            case["error"] = failure(err)
        c.limits.append(case)

    receipt_bytes = len(c.store(c.model(1), c.g.bit(0).u, {"pad": ""}))
    for size in (induction.MAX_BYTES - 1, induction.MAX_BYTES, induction.MAX_BYTES + 1):
        pad = "x" * (size - receipt_bytes)
        case = dict(name=f"receipt-{size}", kind="receipt", size=size, error=None)
        case.update(digest(c.store(c.model(1), c.g.bit(0).u, {"pad": pad})))
        c.limits.append(case)

    # A chain of `count` nodes over as many bits, in a manager of its own.
    # encode recurses once per level, past check.py's recursion limit of
    # 1000 (normalize/E5a.toml, deep-encode), so the limit is raised here.
    sys.setrecursionlimit(4 * induction.MAX_NODES)
    for count in (induction.MAX_NODES - 1, induction.MAX_NODES, induction.MAX_NODES + 1):
        b = cudd.BDD()
        b.configure(reordering=False)
        for i in range(count):
            b.declare(f"b{i}", f"b{i}_next")
        chain = b.true
        for i in reversed(range(count)):
            chain = b.var(f"b{i}") & chain
        case = dict(name=f"chain-{count}", kind="chain", count=count, error=None)
        try:
            case.update(digest(c.store(model(b, count), chain)))
        except KNOWN as err:
            case["error"] = failure(err)
        c.limits.append(case)
        # encode's closure holds nodes in a cycle; free them before the manager.
        del chain
        gc.collect()
        del b
    sys.setrecursionlimit(1000)


def main():
    sys.setrecursionlimit(1000)
    c = Cases()
    functions(c)
    files(c)
    limits(c)
    document = dict(
        oracle="induction.py on dd 0.6.0 (CUDD 3.0.0), CPython 3.11",
        generator="crates/dive-symbolic/tests/fixtures/make_predicate.py",
        bits=BITS,
        max_bytes=induction.MAX_BYTES,
        max_nodes=induction.MAX_NODES,
        ops=c.g.ops,
        written=c.written,
        encoded=c.encoded,
        read=c.read,
        limits=c.limits,
    )
    text = json.dumps(document, indent=0, ensure_ascii=True) + "\n"
    if "--check" in sys.argv[1:]:
        if OUTPUT.read_text() != text:
            sys.exit(f"{OUTPUT} is stale")
        return
    OUTPUT.write_text(text)
    print(f"wrote {OUTPUT} ({len(text)} bytes)")


if __name__ == "__main__":
    main()
