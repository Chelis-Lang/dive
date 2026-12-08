#!/usr/bin/env bash
# Race decision-diagram back ends on symbolic replay fixtures and write one
# compact JSON summary. One process at a time, pinned with taskset, best of
# three for a run under a minute and a single run above.
#
#   scripts/perf/scale/replay-race.sh FIXTURE-DIRECTORY SUMMARY.json
#
# FIXTURE-DIRECTORY holds RUNG.json files written by replay-fixtures.sh.
# Environment:
#   RUNGS       rungs to run (default: the headline ladder below)
#   ENGINES     engines to run (default "cudd native oxidd"). An engine is
#                 cudd             scripts/symbolic/replay_reference.py --follow
#                 cudd-drop        the same with --drop-layers
#                 native, oxidd    the Rust replay with --follow --cluster NODES
#                 NAME-plain       the Rust replay with --follow alone: the
#                                  fixture's schedule operation for operation
#                 NAME-drop        NAME with --layers drop
#                 NAME-tN          NAME with --threads N
#   CPUS        comma-separated CPUs to pin to (default 2,3,4,5,6,7,8,9); a
#               run on N threads gets the first N. List one CPU per core.
#   CLUSTER     node limit of BddManager::cluster (default 10000)
#   MEMORY_MAX  cgroup memory cap per run (default 24G); needs systemd-run
#               --user, otherwise the run is uncapped and the summary says so
#   SLICE       systemd slice for the runs (optional)
#   WORK        directory for per-run output (default target/replay-race/work);
#               a run whose output is already there is not repeated
#   PY          Python with scripts/symbolic/requirements.txt
#               (default target/symbolic-python/bin/python)
#   REPLAY      the replay example (default target/release/examples/replay,
#               built with the oxidd feature when missing)
#   SUMMARIZE   when set, run nothing: summarize the runs WORK already holds,
#               so that passes over different engines share one summary
#   NOTE        free text stored in the summary, such as how busy the host was
set -eu
if [[ $# -ne 2 ]]; then
    echo "usage: $0 FIXTURE-DIRECTORY SUMMARY.json" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../../.." && pwd)
fixtures=$(realpath "$1")
summary=$(realpath -m "$2")
rungs=${RUNGS:-kvs-medium kvs-small kvs-large kvs-2tx-7 kvs-3tx-4 tcommit-64 tcommit-128 tcommit-160 ewd998-3 ewd998-4 emergency-f3 emergency-full emergency-local-1}
engines=${ENGINES:-cudd native oxidd}
cpus=${CPUS:-2,3,4,5,6,7,8,9}
cluster=${CLUSTER:-10000}
memory_max=${MEMORY_MAX:-24G}
work=$(realpath -m "${WORK:-$root/target/replay-race/work}")
py=$(realpath -s "${PY:-$root/target/symbolic-python/bin/python}")
replay=${REPLAY:-$root/target/release/examples/replay}

needs_rust=0
for engine in $engines; do [[ $engine == cudd* ]] || needs_rust=1; done
if [[ $needs_rust == 1 && ! -x $replay ]]; then
    (cd "$root" && CARGO_TARGET_DIR=target cargo build --release --locked -p dive-bdd --features oxidd --example replay)
fi

cap=()
capped=false
if systemd-run --user --scope -q true 2>/dev/null; then
    cap=(systemd-run --user --scope -q -p "MemoryMax=$memory_max" -p MemorySwapMax=0)
    [[ -n ${SLICE:-} ]] && cap+=("--slice=$SLICE")
    cap+=(--)
    capped=true
else
    echo "systemd-run --user is unavailable: runs are not memory-capped" >&2
fi

# The command of one engine on one fixture, and the CPUs it is pinned to.
command_for() {
    local engine=$1 fixture=$2 name threads=1 options=()
    name=${engine%%-*}
    if [[ $engine == cudd ]]; then
        command=("$py" "$root/scripts/symbolic/replay_reference.py" "$fixture" --follow)
    elif [[ $engine == cudd-drop ]]; then
        command=("$py" "$root/scripts/symbolic/replay_reference.py" "$fixture" --follow --drop-layers)
    elif [[ $name != native && $name != oxidd ]]; then
        return 1
    else
        command=("$replay" "$fixture" --backend "$name" --follow)
        local rest=${engine#"$name"}
        [[ $rest == *-plain* ]] || options+=(--cluster "$cluster")
        [[ $rest == *-drop* ]] && options+=(--layers drop)
        if [[ $rest =~ -t([0-9]+) ]]; then
            threads=${BASH_REMATCH[1]}
            options+=(--threads "$threads")
        fi
        command+=("${options[@]}")
    fi
    pinned=$(echo "$cpus" | cut -d, -f"1-$threads")
}

for rung in $rungs; do
    fixture=$fixtures/$rung.json
    [[ -f $fixture ]] || { echo "missing $fixture" >&2; exit 1; }
    mkdir -p "$work/$rung"
    for engine in $engines; do
        command_for "$engine" "$fixture" || { echo "unknown engine $engine" >&2; exit 2; }
        for run in 1 2 3; do
            out=$work/$rung/$engine.$run
            if [[ ! -s $out.time ]]; then
                [[ -z ${SUMMARIZE:-} ]] || break
                LC_ALL=C "${cap[@]}" taskset -c "$pinned" /usr/bin/time -f '%e %M' -o "$out.time.partial" \
                    "${command[@]}" > "$out.json" 2> "$out.err" || true
                tail -n 1 "$out.time.partial" > "$out.time"
                rm -f "$out.time.partial"
            fi
            echo "$rung $engine $run $(cat "$out.time")" >&2
            awk '{ exit !($1 >= 60) }' "$out.time" && break
        done
    done
done

mkdir -p "$(dirname "$summary")"
RUNGS=$rungs ENGINES=$engines CPUS=$cpus CLUSTER=$cluster MEMORY_MAX=$memory_max CAPPED=$capped \
    python3 - "$root" "$fixtures" "$work" "$summary" <<'PYTHON'
import datetime
import hashlib
import json
import os
import pathlib
import platform
import subprocess
import sys

root, fixtures, work, summary = map(pathlib.Path, sys.argv[1:])


def output(*command):
    try:
        return subprocess.run(command, capture_output=True, text=True, cwd=root).stdout.strip()
    except OSError:
        return ""


def cpu_model():
    for line in open("/proc/cpuinfo", encoding="ascii", errors="replace"):
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return ""


rows = []
for rung in os.environ["RUNGS"].split():
    reference = None
    for engine in os.environ["ENGINES"].split():
        runs = []
        for path in sorted((work / rung).glob(engine + ".[0-9].time")):
            wall, rss = path.read_text().split()
            try:
                report = json.loads(path.with_suffix(".json").read_text())
            except ValueError:
                report = {}
            runs.append((float(wall), int(rss), report))
        if not runs:
            continue
        wall, rss, report = min(runs, key=lambda run: run[0])
        row = dict(
            rung=rung,
            engine=engine,
            runs=len(runs),
            wall_s=wall,
            walls_s=[run[0] for run in runs],
            peak_rss_kib=max(run[1] for run in runs),
            matches_expected=all(run[2].get("matches_expected") is True for run in runs),
            fixpoint_s=round(report.get("fixpoint_seconds", 0), 3),
            count_s=round(report.get("count_seconds", 0), 3),
            peak_nodes=report.get("peak_nodes", report.get("cudd_peak_live_nodes")),
            gc_runs=report.get("gc_runs"),
            distinct=str(report.get("distinct")),
            generated=str(report.get("generated")),
            depth=report.get("depth"),
        )
        if "image_seconds" in report:
            row["image_s"] = round(report["image_seconds"], 3)
        if engine == "cudd":
            reference = row
        elif reference:
            row["wall_vs_cudd"] = round(wall / reference["wall_s"], 3)
            row["rss_vs_cudd"] = round(row["peak_rss_kib"] / reference["peak_rss_kib"], 3)
            row["same_counts_as_cudd"] = all(row[key] == reference[key] for key in ("distinct", "generated", "depth"))
        rows.append(row)

document = dict(
    schema="dive-symbolic-replay-race-v1",
    date=datetime.date.today().isoformat(),
    issue="https://github.com/jeffreykentjr/dive/issues/1408",
    note=os.environ.get("NOTE", ""),
    source=dict(
        commit=output("git", "rev-parse", "HEAD"),
        dirty=bool(output("git", "status", "--porcelain", "--untracked-files=no")),
    ),
    host=dict(
        cpu=cpu_model(),
        logical_cpus=os.cpu_count(),
        kernel=platform.release(),
        rustc=output("rustc", "--version"),
    ),
    method=dict(
        script="scripts/perf/scale/replay-race.sh",
        pinned_cpus=os.environ["CPUS"],
        memory_max=os.environ["MEMORY_MAX"] if os.environ["CAPPED"] == "true" else None,
        cluster_nodes=int(os.environ["CLUSTER"]),
        selection="best wall of three runs when the first is under 60 s, otherwise one run",
        wall="whole process, /usr/bin/time; fixpoint_s and count_s are the replay's own timers",
        peak_rss="largest /usr/bin/time maximum resident set over the runs",
        peak_nodes="Rust: decision nodes held, garbage included, summed over image workers; CUDD: peak live nodes",
    ),
    fixtures={
        rung: hashlib.sha256((fixtures / (rung + ".json")).read_bytes()).hexdigest()
        for rung in os.environ["RUNGS"].split()
    },
    rows=rows,
)
summary.write_text(json.dumps(document, indent=1) + "\n")
failed = [row["rung"] + " " + row["engine"] for row in rows if not row["matches_expected"]]
if failed:
    print("did not reproduce the expected results: " + ", ".join(failed), file=sys.stderr)
    sys.exit(1)
PYTHON
