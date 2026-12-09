#!/usr/bin/env python3
"""Regenerate hand-rows.json: the rows of the hand-written relations from the Python originals on CUDD.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_hand_rows.py \
        --examples EXAMPLES/specifications --modules COMMUNITY_MODULES/modules

`--examples` is the `specifications` directory of the pinned Examples
checkout and `--modules` the `modules` directory of the pinned
CommunityModules checkout; both scripts check the digests of what they read.
`--check` compares with the committed file instead of writing it.

    ewd998    the line `scripts/perf/scale/ewd998.py --nodes N` prints, by N
    probe     the directed five-node control of `test_ewd998_probe.py`: the
              number of states in its source cube and the steps to detection
    kvs       the line `scripts/symbolic/kvs_symbolic.py SIZE` prints, by size
    history   `kvs_history.transaction_history_counts(keys, values, tx, symmetry)`
              as [keys, values, tx, symmetry, distinct, generated], the counts
              in decimal

`tests/hand_relations.rs` rebuilds every row with the Rust examples.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
SCALE = ROOT / "scripts" / "perf" / "scale"
SYMBOLIC = ROOT / "scripts" / "symbolic"
sys.path[:0] = [str(SCALE), str(SYMBOLIC)]

from ewd998 import Ring  # noqa: E402
from kvs_history import transaction_history_counts  # noqa: E402

OUTPUT = Path(__file__).with_name("hand-rows.json")
RING_SIZES = (2, 3)
KVS_SIZES = ("Small", "Medium")


def line(*argv):
    """The one line a script prints."""
    done = subprocess.run([sys.executable, *map(str, argv)], check=True, capture_output=True, text=True)
    (text,) = done.stdout.splitlines()
    json.loads(text)
    return text


def probe():
    """test_ewd998_probe.py, reporting what it asserts."""
    ring = Ring(5)
    values = {"pos": 4, "q": 0, "black": 0}
    for fields, digits in (
        (ring.active, [0] * 5),
        (ring.pending, [0] * 5),
        (ring.color, [0, 0, 0, 0, 1]),
        (ring.counter, [-12, 3, 3, 3, 3]),
    ):
        values.update(zip(fields, digits, strict=True))
    state = ring.conjunction(ring.eq(key, value) for key, value in values.items())
    return {
        "nodes": 5,
        "states": ring.state_count(state),
        "steps_to_detection": ring.finish_probe_outside_constraint(state),
    }


def history():
    rows = []
    for keys in range(1, 5):
        for values in range(1, 4):
            for tx in range(1, 4):
                for symmetry in (False, True):
                    distinct, generated = transaction_history_counts(keys, values, tx, symmetry)
                    rows.append([keys, values, tx, symmetry, str(distinct), str(generated)])
    return rows


def build(examples, modules):
    return {
        "oracle": "dd 0.6.0 on CUDD 3.0.0",
        "generator": "crates/dive-symbolic/tests/fixtures/make_hand_rows.py",
        "ewd998": {
            str(n): line(SCALE / "ewd998.py", examples / "ewd998", "--modules", modules, "--nodes", n)
            for n in RING_SIZES
        },
        "probe": probe(),
        "kvs": {
            size: line(SYMBOLIC / "kvs_symbolic.py", examples / "KeyValueStore", size) for size in KVS_SIZES
        },
        "history": history(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--examples", required=True, type=Path)
    parser.add_argument("--modules", required=True, type=Path)
    parser.add_argument("--check", action="store_true")
    options = parser.parse_args()
    text = json.dumps(build(options.examples, options.modules), separators=(",", ":")) + "\n"
    if options.check:
        if OUTPUT.read_text() != text:
            sys.exit(f"{OUTPUT.name} differs from the Python originals")
        return
    OUTPUT.write_text(text)


if __name__ == "__main__":
    main()
