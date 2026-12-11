#!/usr/bin/env python3
"""Export the documents of the frozen probe entries for tests/probes.rs.

    probe_documents.py --out DIR [--exporter PATH] [--examples DIR] [--recomp DIR] [--jobs N]

For every entry that crates/dive-symbolic/tests/fixtures/probes/<slice>.json
names, this materialises the entry's files from its corpus table in
crates/dive-symbolic/tests/fixtures/probe-corpus/ and runs the symbolic_input
exporter on each revision, writing DIR/<entry>/revision-N.json. It runs no
engine. Then:

    cargo build -p dive-symbolic --example probe
    DIVE_PROBE_DOCUMENTS=DIR cargo test -p dive-symbolic --test probes

A corpus file names its sources as `repo:PATH`, `examples:PATH` (the pinned
Examples corpus) or `recomp:PATH` (scripts/symbolic/fetch-recomp-inputs.sh),
optionally with `replace` edits, or gives the text inline.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
FIXTURES = REPO / "crates/dive-symbolic/tests/fixtures"


class Refused(Exception):
    """The documents could not be written."""


def load_corpus():
    entries = {}
    for path in sorted((FIXTURES / "probe-corpus").glob("*.toml")):
        for entry in tomllib.loads(path.read_text()).get("entry", []):
            if entry["id"] in entries:
                raise Refused(f"{path.name}: duplicate corpus entry {entry['id']}")
            entries[entry["id"]] = entry
    return entries


def examples_root():
    pins = tomllib.loads((REPO / "conformance/corpora.toml").read_text())["corpus"]
    commit = next(item["commit"] for item in pins if item["id"] == "examples")
    cache = Path(os.environ.get("DIVE_CACHE_DIR", Path.home() / ".cache/dive"))
    folder = cache / "git/examples" / commit / "specifications"
    return folder if folder.is_dir() else None


def recomp_root():
    fetched = subprocess.run([HERE / "fetch-recomp-inputs.sh"], capture_output=True, text=True)
    return Path(fetched.stdout.strip()) if fetched.returncode == 0 else None


def materialize(entry, folder, roots):
    for name, source in entry.get("files", {}).items():
        target = folder / name
        target.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(source, dict) and "text" in source:
            text = source["text"]
        else:
            origin = source if isinstance(source, str) else source["from"]
            scheme, _, relative = origin.partition(":")
            if roots.get(scheme) is None:
                raise Refused(f"{entry['id']}: the {scheme} corpus is not available")
            text = (roots[scheme] / relative).read_text()
            for old, new in ([] if isinstance(source, str) else source.get("replace", [])):
                if text.count(old) != 1:
                    raise Refused(f"{entry['id']}: {name}: expected one occurrence of {old!r}")
                text = text.replace(old, new)
        target.write_text(text)


def export(entry, folder, roots, exporter):
    folder.mkdir(parents=True, exist_ok=True)
    materialize(entry, folder, roots)
    for number, (module, config) in enumerate(entry["revisions"]):
        exported = subprocess.run([exporter, module, config], cwd=folder, capture_output=True, text=True)
        if exported.returncode:
            raise Refused(f"{entry['id']}: the exporter refused {module} {config}: {exported.stderr.strip()}")
        (folder / f"revision-{number}.json").write_text(exported.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--exporter", default=str(REPO / "target/release/examples/symbolic_input"))
    parser.add_argument("--examples", type=Path, help="specifications directory of the pinned Examples corpus")
    parser.add_argument("--recomp", type=Path, help="directory printed by fetch-recomp-inputs.sh")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    try:
        corpus = load_corpus()
        names = sorted({record["entry"] for path in sorted((FIXTURES / "probes").glob("*.json"))
                        if path.name != "vectors.json" for record in json.loads(path.read_text())["entries"]})
        missing = [name for name in names if name not in corpus]
        if missing:
            raise Refused(f"the digest files name entries the corpus does not have: {', '.join(missing)}")
        roots = dict(repo=REPO, examples=args.examples or examples_root(), recomp=args.recomp or recomp_root())
        out = args.out.resolve()
        with ThreadPoolExecutor(args.jobs) as pool:
            for job in [pool.submit(export, corpus[name], out / name, roots, args.exporter) for name in names]:
                job.result()
    except Refused as error:
        print(f"probe_documents: {error}", file=sys.stderr)
        return 2
    print(f"{len(names)} entries exported to {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
