#!/usr/bin/env python3
"""Run declared checks through both engines and compare what they report.

    rowdiff.py --dive PATH --exporter PATH [--rust 'CMD ARGS'] [--row ID]... [--work DIR]

Each `[[row]]` of rows/*.toml is one checker invocation on the files of a
corpus entry. The Python checker (`check.py`) and the Rust one (`--rust`) run
it in separate copies of those files; their exit codes, the rows they print
and the artifacts the row names must be equal once the fields of
volatile.toml and the declared differences of normalize/*.toml are dropped.
README.md describes the files. Exit status: 0 agreement, 1 a difference,
2 a harness failure. Without `--rust`, or where the Rust checker answers
`not ported to the Rust engine`, a row is reported as not ported and does
not fail.
"""

import argparse
from fnmatch import fnmatchcase
import json
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import tomllib

import compare
from compare import HERE, REPO, Harness

NOT_PORTED = "not ported to the Rust engine: "


def load_rows():
    rows = {}
    for path, table in compare.load_tables("rows"):
        for row in table.get("row", []):
            if row["id"] in rows:
                raise Harness(f"{path.name}: duplicate row {row['id']}")
            rows[row["id"]] = {**row, "slice": path.stem}
    return rows


def load_rules():
    rules = []
    for path, table in compare.load_tables("normalize"):
        for rule in table.get("rule", []):
            if not rule.get("reason"):
                raise Harness(f"{path.name}: rule {rule.get('id')} gives no reason")
            rules.append(rule)
    return rules


def scrub(value, patterns):
    """Drop engine fields by key at any depth, except inside a trace, whose keys a specification chooses."""
    if isinstance(value, dict):
        return {key: item if key in ("trace", "values") else scrub(item, patterns)
                for key, item in value.items() if not any(fnmatchcase(key, pattern) for pattern in patterns)}
    if isinstance(value, list):
        return [scrub(item, patterns) for item in value]
    return value


def patterns_for(row, rules):
    volatile = tomllib.loads((HERE / "volatile.toml").read_text())["row"]
    # Each engine exports in its own copy of the files, so the path digests differ.
    drop = [*volatile["drop"], *volatile["paths"]]
    applied = []
    for rule in rules:
        if any(fnmatchcase(row["id"], pattern) for pattern in rule["rows"]):
            drop += rule.get("drop", [])
            applied.append(rule["id"])
    return drop, applied


def run(command, row, folder):
    done = subprocess.run([*command, *row["argv"]], cwd=folder, capture_output=True, text=True,
                          stdin=subprocess.DEVNULL)
    lines = []
    for line in done.stdout.splitlines():
        try:
            lines.append(json.loads(line))
        except json.JSONDecodeError as error:
            raise Harness(f"{row['id']}: {command[0]} printed a line that is not JSON: {error}") from error
    artifacts = {}
    for name in row.get("artifacts", []):
        path = folder / name
        artifacts[name] = json.loads(path.read_text()) if path.exists() else None
    return dict(exit=done.returncode, rows=lines, artifacts=artifacts)


def diff_row(row, corpus, roots, python, rust, rules, work):
    entry = corpus.get(row["entry"])
    if entry is None:
        raise Harness(f"{row['id']}: no corpus entry {row['entry']}")
    results = {}
    for side, command in (("python", python), ("rust", rust)):
        if command is None:
            continue
        folder = Path(work) / row["id"] / side
        folder.mkdir(parents=True, exist_ok=True)
        try:
            compare.materialize(entry, folder, roots)
        except OSError as error:
            raise Harness(f"{row['id']}: {error}") from error
        results[side] = run(command, row, folder)
    oracle = results["python"]
    if "exit" in row and oracle["exit"] != row["exit"]:
        raise Harness(f"{row['id']}: the Python checker exited {oracle['exit']}, the row declares {row['exit']}")
    port = results.get("rust")
    if port is None:
        return "not ported", "no Rust checker"
    refusals = [item.get("reason", "") for item in port["rows"] if isinstance(item, dict)]
    missing = next((reason for reason in refusals if reason.startswith(NOT_PORTED)), None)
    if missing is not None:
        return "not ported", missing.removeprefix(NOT_PORTED)
    drop, applied = patterns_for(row, rules)
    found = compare.difference(scrub(oracle, drop), scrub(port, drop))
    if found:
        return "DIFFERENT", f"{found[0]}: python {compare.short(found[1])}, rust {compare.short(found[2])}"
    return "agree", ", ".join(applied)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dive", required=True)
    parser.add_argument("--exporter", required=True)
    parser.add_argument("--rust", help="the Rust checker command; the row's arguments are appended")
    parser.add_argument("--row", action="append", default=[])
    parser.add_argument("--examples")
    parser.add_argument("--recomp")
    parser.add_argument("--work")
    args = parser.parse_args()
    try:
        rows, rules, corpus = load_rows(), load_rules(), compare.load_corpus()
        chosen = [rows[name] for name in args.row] if args.row else list(rows.values())
        roots = dict(repo=REPO, examples=Path(args.examples) if args.examples else compare.examples_root(),
                     recomp=Path(args.recomp) if args.recomp else compare.recomp_root())
        tools = ["--dive", str(Path(args.dive).resolve()), "--exporter", str(Path(args.exporter).resolve())]
        python = [sys.executable, str(HERE.parent / "check.py"), *tools]
        rust = [*shlex.split(args.rust), *tools] if args.rust else None
        status = compared = 0
        with tempfile.TemporaryDirectory(prefix="dive-rows-") as scratch:
            for row in chosen:
                try:
                    result, detail = diff_row(row, corpus, roots, python, rust, rules, args.work or scratch)
                except Harness as error:
                    print(f"{row['id']}: FAILED: {error}", flush=True)
                    status = 2
                    continue
                print(f"{row['id']}: {result}" + (f" ({detail})" if detail else ""), flush=True)
                compared += result != "not ported"
                if result == "DIFFERENT":
                    status = status or 1
        print(f"{len(chosen)} rows, {compared} compared" + ("" if compared else ": the checker is not ported"))
        return status
    except Harness as error:
        print(f"rowdiff: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
