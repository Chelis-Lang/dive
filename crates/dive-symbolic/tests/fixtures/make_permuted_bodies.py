"""Regenerate permuted-bodies.json: export_replay.py's fixtures of value-permutation models.

    python3.11 -m venv target/symbolic-python
    target/symbolic-python/bin/pip install --only-binary=dd -r scripts/symbolic/requirements.txt
    cargo build --release --locked -p dive-api --example symbolic_input
    target/symbolic-python/bin/python crates/dive-symbolic/tests/fixtures/make_permuted_bodies.py

`--check` compares with the committed file instead of writing it.

The format is that of replay-bodies.json (make_replay_bodies.py), for models
the engine binds as a `PermutedModel`: record-valued domains under a full
group, and a symmetry that is not a full group. `tests/permuted.rs` binds the
same modules with the Rust engine and compares its `fixture::export`.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from make_replay_bodies import body  # noqa: E402

OUT = Path(__file__).with_name("permuted-bodies.json")

PACKET = r"""---- MODULE PacketRoles ----
EXTENDS TLC
CONSTANTS Senders, Receivers, Preferred
VARIABLES last, messages
Packets == [sender : Senders, receiver : Receivers]
TypeInvariant == last \in Packets /\ messages \subseteq Packets
Init == /\ last \in Packets /\ messages = {}
Next == \E s \in Senders, r \in Receivers :
          /\ last' = [sender |-> s, receiver |-> r]
          /\ messages' = messages \cup {last}
Both == Permutations(Senders) \cup Permutations(Receivers)
One == Permutations(Senders)
Empty == messages = {}
OnlyPreferred == last.sender = Preferred
====
"""
COMMON = "CONSTANTS Senders={p,q} Receivers={a,b} Preferred=p\nINIT Init\nNEXT Next\nINVARIANT TypeInvariant\n"

MODELS = [
    ("packet-both", PACKET, COMMON + "SYMMETRY Both\n", []),
    ("packet-one-order-by-path", PACKET, COMMON + "SYMMETRY One\n", ["--order-by-path"]),
]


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
