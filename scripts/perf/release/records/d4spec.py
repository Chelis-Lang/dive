#!/usr/bin/env python3
"""Wrap d4record.py output as a mkrecord.py spec. DIVE_CAMPAIGN=<version|file> d4spec.py <d4.json> <out-spec.json>"""
import json, sys

import campaign

c = campaign.load()
d = json.load(open(sys.argv[1]))
slush = d["rows"].get("specifications/SlushProtocol/SlushLarge.cfg")
extra = {}
if slush:
    d1_slush_ms = c.get("d4.d1_slush_large_ms")
    extra = {"SlushLarge_with_D1_one_worker_time": {
        "note": "D4's 1-worker SlushLarge runs stop at dive-bench's 3570 s time limit; D1 timed the same binary on the same "
                f"host type at {d1_slush_ms / 1000:.2f} s to completion. Speed-ups against that time:",
        "speedup4": round(d1_slush_ms / slush["w4"]["wall_ms_median"], 2),
        "speedup8": round(d1_slush_ms / slush["w8"]["wall_ms_median"], 2)}}
spec = {
    "measurement": "D4", "anchor": "d4-worker-scaling",
    "host": {"binding": c.get("d4.host_binding")},
    "nodes": c.get("d4.nodes"),
    "dive_bench_sha256": c.get("d4.dive_bench_sha256"),
    "command": c.text("d4.command"),
    "benchmark_set_sha256": d["set_sha256"],
    "selection": c.get("d4.selection"),
    "raw": d["raw"],
    "deviations": c.text("d4.deviations"),
    "summary": dict(d["summary"], **extra),
    "rows": d["rows"],
}
json.dump(spec, open(sys.argv[2], "w"), indent=1)
