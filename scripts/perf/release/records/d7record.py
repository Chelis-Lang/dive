#!/usr/bin/env python3
"""D7 Mac spot-check record from a local dive-bench runs.jsonl and startup.json.

DIVE_CAMPAIGN=<version|file> d7record.py <runs.jsonl> <startup.json> <sha.txt> <raw-sha256> <out.json>
"""
import json
import statistics
import sys

import campaign

c = campaign.load()

runs_p, start_p, sha_p, raw_sha, out = sys.argv[1:6]
rows = [json.loads(l) for l in open(runs_p)]
shas = dict(reversed(l.split()) for l in open(sha_p))
g = {}
for r in rows:
    g.setdefault((r["bench"], r["impl"]), []).append(r)
loads = [r["run"]["load_before"] for r in rows]
models = {}
for (b, impl), rs in sorted(g.items()):
    w = [x["wall_s"] for x in rs]
    rss = [x["max_rss_bytes"] for x in rs]
    models.setdefault(b, {"model": rs[0]["run"]["inputs"]["model"]})[impl] = {
        "reps": len(rs), "wall_ms_median": round(statistics.median(w) * 1000, 1),
        "wall_ms_range": [round(min(w) * 1000, 1), round(max(w) * 1000, 1)],
        "peak_rss_median": statistics.median(rss), "all_correct": all(x["correct"] for x in rs),
        "workers_used": sorted({x["workers_used"] for x in rs if x.get("workers_used") is not None})}
ratios = {}
for b, m in models.items():
    for w in (1, 4):
        d, t = m.get(f"dive-default-w{w}"), m.get(f"tlc-w{w}")
        if d and t:
            m[f"dive_over_tlc_w{w}"] = round(d["wall_ms_median"] / t["wall_ms_median"], 3)
            ratios.setdefault(w, []).append(m[f"dive_over_tlc_w{w}"])
geo = lambda xs: round(statistics.geometric_mean(xs), 3)
p0 = rows[0]["provenance"]
rec = {
    "measurement": "D7", "informational": True,
    "plan": "docs/developer/release-performance-plan.md#d7-macos-arm64-spot-check",
    "date": c.get("d7.date"),
    "source": c.get("d7.source"),
    "dive_binary_sha256": shas["target/release/dive"],
    "dive_bench_sha256": shas["target/release/dive-bench"],
    "oracle": p0["oracle"]["id"], "corpus": "examples@" + p0["corpus_commit"],
    # The campaign's Mac host facts, with the run's JRE after "os" as in earlier records.
    "host": {**{k: v for k, v in c.get("d7.host").items() if k in ("machine", "chip", "memory", "os")},
             "java": p0["oracle_runtime"]["java"]["version_line"],
             **{k: v for k, v in c.get("d7.host").items() if k not in ("machine", "chip", "memory", "os")},
             "load_average_1m_range": [min(float(l.strip('{} ').split()[0]) for l in loads),
                                       max(float(l.strip('{} ').split()[0]) for l in loads)]},
    "command": {"benchmark_set": c.text("d7.benchmark_set", source=c.get("d7.source")),
                "startup": c.get("d7.startup"), "build": c.get("d7.build")},
    "benchmark_set_sha256": p0["benchmark_set_sha256"],
    "raw": {"location": c.raw_location(c.get("d7.raw_archive")), "sha256": raw_sha},
    "deviations": c.text("d7.deviations"),
    "summary": {"models": len(models), "all_correct": all(v["all_correct"] for m in models.values() for k, v in m.items() if isinstance(v, dict)),
                "geomean_dive_over_tlc_w1": geo(ratios[1]), "geomean_dive_over_tlc_w4": geo(ratios[4]),
                "max_dive_over_tlc_w1": max(ratios[1]), "max_dive_over_tlc_w4": max(ratios[4])},
    "rows": {"benchmark_set": models, "startup": json.load(open(start_p))},
}
json.dump(rec, open(out, "w"), indent=1)
open(out, "a").write("\n")
print(json.dumps(rec["summary"]))
