#!/usr/bin/env python3
"""Assemble one release record: common fields + rows.

DIVE_CAMPAIGN=<version|file> mkrecord.py <measurement-id> <spec.json> <out.json>
spec.json: {"measurement", "anchor", "command", "rows", "raw": {...}, "deviations": [...], "notes": [...], extra...}
The date, source, binary digest, oracle, corpus and host come from the campaign file.
"""
import json
import os
import sys

import campaign

_, mid, spec_path, out = sys.argv
c = campaign.load()
spec = json.load(open(spec_path))
rec = {
    "measurement": spec["measurement"],
    "plan": "docs/developer/release-performance-plan.md#" + spec["anchor"],
    "date": c.get("date"),
    "source": c.get("source"),
    "dive_binary_sha256": c.get("dive_binary_sha256"),
    "oracle": c.get("oracle"),
    "corpus": c.get("corpus"),
    "host": dict(c.get("host"), **spec.get("host", {})),
    "command": spec["command"],
    "raw": spec["raw"],
    "deviations": spec.get("deviations", []),
}
for k, v in spec.items():
    if k not in rec and k not in ("anchor", "host", "rows"):
        rec[k] = v
rec["rows"] = spec["rows"]
json.dump(rec, open(out, "w"), indent=1)
open(out, "a").write("\n")
print(out, os.path.getsize(out))
