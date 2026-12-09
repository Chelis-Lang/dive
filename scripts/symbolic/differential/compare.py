#!/usr/bin/env python3
"""Compare two probe streams and stop at the first unequal event. README.md defines the protocol.

    compare.py run [--left CMD] [--right CMD] [--mode self|port] [--slice NAME]... [--entry ID]...
    compare.py diff LEFT.jsonl RIGHT.jsonl [--through STAGE] [--optional]
    compare.py selftest [--entry ID]...
    compare.py list

`run` builds every corpus entry of corpus/*.toml in a work directory, exports
its revisions, runs both probe commands on the same request and compares the
streams as far as gates/*.toml require. Exit status: 0 agreement, 1 a
divergence, 2 a harness failure.
"""

import argparse
import copy
from concurrent.futures import ThreadPoolExecutor
from fnmatch import fnmatchcase
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
KINDS = ("source", "permuted", "property", "induction", "path", "whole")
LOCATED = ("refusal", "retry", "grow", "unported")
ENVELOPE = ("stage", "index", "entry", "kind", "revision", "attempt", "trial")


class Harness(Exception):
    """The comparison could not be made."""


def load_tables(folder):
    for path in sorted((HERE / folder).glob("*.toml")):
        yield path, tomllib.loads(path.read_text())


def load_corpus():
    entries = {}
    for path, table in load_tables("corpus"):
        for entry in table.get("entry", []):
            if entry["id"] in entries:
                raise Harness(f"{path.name}: duplicate corpus entry {entry['id']}")
            if entry["kind"] not in KINDS:
                raise Harness(f"{path.name}: {entry['id']} has unknown kind {entry['kind']}")
            entries[entry["id"]] = {**entry, "slice": path.stem}
    return entries


def load_gates():
    """The stage order and every gate, from all gate files."""
    order, added, gates, mutations = [], [], [], []
    for path, table in load_tables("gates"):
        order.extend(table.get("order", []))
        added.extend((path, stage) for stage in table.get("stage", []))
        gates.extend({**gate, "slice": path.stem} for gate in table.get("gate", []))
        mutations.extend(table.get("mutation", []))
    for path, stage in added:
        if stage["after"] not in order:
            raise Harness(f"{path.name}: stage {stage['name']} follows undeclared {stage['after']}")
        order.insert(order.index(stage["after"]) + 1, stage["name"])
    if len(set(order)) != len(order):
        raise Harness("a stage is declared twice in gates/*.toml")
    return {name: rank for rank, name in enumerate(order)}, gates, mutations


def required_through(entry, gates, ranks, mode, slices):
    """The last stage this entry must agree through, or None when no gate requires it."""
    best = None
    for gate in gates:
        if gate.get("mode", "port") != mode or (slices and gate["slice"] not in slices):
            continue
        if "kinds" in gate and entry["kind"] not in gate["kinds"]:
            continue
        if not any(fnmatchcase(entry["id"], pattern) for pattern in gate["entries"]):
            continue
        if gate["through"] not in ranks:
            raise Harness(f"gates/{gate['slice']}.toml: undeclared stage {gate['through']}")
        if best is None or ranks[gate["through"]] > ranks[best]:
            best = gate["through"]
    return best


def volatile():
    """Dropped fields as (stage, path of field names, key pattern)."""
    table = tomllib.loads((HERE / "volatile.toml").read_text())
    return [(stage, names, pattern) for stage, *names, pattern in (item.split(".") for item in table["probe"]["drop"])]


def scrub(event, patterns):
    """The event without `seq`, `note` and its volatile fields. Nothing below a named field is touched."""
    event = {key: copy.deepcopy(value) for key, value in event.items() if key not in ("seq", "note")}
    for stage, names, pattern in patterns:
        node = event if stage == event["stage"] else None
        for name in names:
            node = node.get(name) if isinstance(node, dict) else None
        if isinstance(node, dict):
            for key in [key for key in node if fnmatchcase(key, pattern)]:
                del node[key]
    return event


def read_stream(path):
    events = []
    for number, line in enumerate(Path(path).read_text().splitlines(), 1):
        try:
            event = json.loads(line)
        except json.JSONDecodeError as error:
            raise Harness(f"{path}:{number}: not a JSON event: {error}") from error
        if not isinstance(event, dict) or "stage" not in event:
            raise Harness(f"{path}:{number}: an event is an object with a stage")
        events.append(event)
    return events


def rank(event, ranks):
    stage = event.get("at") if event["stage"] in LOCATED else event["stage"]
    if stage is None and event["stage"] == "unported":
        return 0
    if stage not in ranks:
        raise Harness(f"stage {stage!r} is not declared in gates/*.toml (event {event.get('seq')})")
    return ranks[stage]


def difference(left, right, path=""):
    """The first differing field as (path, left value, right value), or None."""
    if isinstance(left, dict) and isinstance(right, dict):
        keys = [key for key in ENVELOPE if key in left or key in right]
        keys += [key for key in left if key not in keys]
        keys += [key for key in right if key not in keys]
        for key in keys:
            where = f"{path}.{key}" if path else key
            if key not in left or key not in right:
                return where, left.get(key, "<absent>"), right.get(key, "<absent>")
            found = difference(left[key], right[key], where)
            if found:
                return found
        return None
    if isinstance(left, list) and isinstance(right, list):
        for index, (a, b) in enumerate(zip(left, right)):
            found = difference(a, b, f"{path}[{index}]")
            if found:
                return found
        if len(left) != len(right):
            return f"{path}.length", len(left), len(right)
        return None
    # bool is an int in Python; JSON true and 1 are different values.
    if type(left) is not type(right) or left != right:
        return path, left, right
    return None


def label(event):
    if event is None:
        return "end of stream"
    text = event["stage"] + (f"[{event['index']}]" if "index" in event else "")
    if event["stage"] in LOCATED:
        text += f" at {event.get('at')}"
    return text


def well_formed(name, events):
    if not events:
        raise Harness(f"the {name} stream is empty")
    if events[-1]["stage"] != "end":
        raise Harness(f"the {name} stream does not finish with an end event")
    if any(not isinstance(event.get("revision"), int) for event in events):
        raise Harness(f"the {name} stream has an event without a revision")


def select(events, ranks, limit):
    """The events a gate covers: every event up to its stage, in every revision, attempt and trial.

    A control event located past that stage ends its revision: what follows
    depends on work the gate does not require. Returns the kept events and the
    revision in which a refusal or `unported` past the stage ended the stream.
    """
    kept, stopped, ended = [], set(), None
    for event in events:
        if event["revision"] in stopped:
            continue
        if rank(event, ranks) <= limit:
            kept.append(event)
        elif event["stage"] in LOCATED:
            stopped.add(event["revision"])
            if event["stage"] in ("refusal", "unported"):
                ended = event["revision"]
    if ended is not None and any(event["revision"] > ended for event in kept):
        ended = None
    return kept, ended


def compare_streams(left, right, ranks, through=None, required=True, patterns=()):
    """Walk the covered events of both streams in step."""
    limit = ranks[through] if through is not None else max(ranks.values())
    well_formed("left", left)
    well_formed("right", right)
    selected = [select(side, ranks, limit) for side in (left, right)]
    # A side that stopped past the gate's stage does not say whether later revisions exist.
    last = min((ended for _, ended in selected if ended is not None), default=None)
    sides = [[event for event in kept if last is None or event["revision"] <= last] for kept, _ in selected]
    previous = reached = None
    for position in range(max(map(len, sides))):
        a, b = (side[position] if position < len(side) else None for side in sides)
        unported = next((event for event in (a, b) if event and event["stage"] == "unported"), None)
        if unported is not None and not required:
            return dict(status="partial", stage=unported.get("at"), feature=unported.get("feature"),
                        compared=position, last=previous, reached=reached)
        if a is None or b is None:
            found = ("stage", label(a), label(b))
        else:
            x, y = scrub(a, patterns), scrub(b, patterns)
            if a["stage"] == b["stage"] == "refusal" and "accidental" in (a.get("class"), b.get("class")):
                # An accidental Python exception text is compared by where it happened and its verdict.
                x.pop("reason", None)
                y.pop("reason", None)
            found = difference(x, y)
        if found:
            event = a or b
            located = event["stage"] in LOCATED
            return dict(status="diverged", stage=event.get("at") if located else event["stage"],
                        event=label(event), index=event.get("index"), field=found[0], left=found[1], right=found[2],
                        envelope={key: event.get(key) for key in ENVELOPE[2:]}, compared=position, last=previous,
                        left_seq=a and a.get("seq"), right_seq=b and b.get("seq"),
                        left_note=a and a.get("note"), right_note=b and b.get("note"))
        previous = label(a)
        stage = a.get("at") if a["stage"] in LOCATED else a["stage"]
        if reached is None or ranks[stage] > ranks[reached]:
            reached = stage
    return dict(status="agree", compared=len(sides[0]), last=previous, reached=reached)


def ratchet(outcome, through, ranks, exact=True):
    """Hold a port to its gate exactly: the furthest stage it emits and agrees on is the gate's stage.

    Behind the gate it has regressed. Ahead of it, a gate file must be raised
    in the same change, so that what a slice ported cannot be lost later.
    """
    if through is None or outcome["status"] == "diverged":
        return outcome
    reached = outcome["reached"]
    if reached is None or ranks[reached] < ranks[through]:
        return {**outcome, "status": "behind"}
    if exact and ranks[reached] > ranks[through]:
        return {**outcome, "status": "ahead"}
    return outcome


def short(value, width=300):
    text = json.dumps(value)
    return text if len(text) <= width else text[:width] + f"... ({len(text)} characters)"


def report(entry, through, outcome):
    if outcome["status"] == "agree":
        return f"{entry}: agree ({outcome['compared']} events{', through ' + through if through else ''})"
    if outcome["status"] in ("partial", "behind", "ahead"):
        missing = f"{outcome['stage']} ({outcome['feature']})" if outcome.get("feature") else outcome.get("stage")
        text = (f"{entry}: agree for {outcome['compared']} events through {outcome['reached'] or 'nothing'}"
                + (f", then not ported at {missing}" if missing else ""))
        if outcome["status"] == "behind":
            text += f"\n  BEHIND its gate, which requires agreement through {through}"
        if outcome["status"] == "ahead":
            text += (f"\n  AHEAD of its gate ({through}): add a [[gate]] with through = \"{outcome['reached']}\" "
                     "for this entry to the slice's file in gates/")
        return text
    envelope = ", ".join(f"{key} {value}" for key, value in outcome["envelope"].items() if key != "entry")
    lines = [f"{entry}: DIVERGED at {outcome['event']} ({envelope})",
             f"  last agreeing event: {outcome['last'] or 'none'}",
             f"  field {outcome['field']}",
             f"    left:  {short(outcome['left'])}",
             f"    right: {short(outcome['right'])}"]
    for side in ("left", "right"):
        if outcome.get(side + "_note"):
            lines.append(f"  {side} provenance: {short(outcome[side + '_note'], 600)}")
    return "\n".join(lines)


# README.md is the contract a second emitter is written from; a real stream must fit it.


def parse_sequence(text):
    """`a b* (c d?)+` as nested ("seq", items), ("*", item), ("+", item), ("?", item) and stage names."""
    tokens = re.findall(r"[a-z.]+|[()?*+]", text)

    def sequence(at):
        items = []
        while at < len(tokens) and tokens[at] != ")":
            if tokens[at] == "(":
                node, at = sequence(at + 1)
                at += 1
            else:
                node, at = tokens[at], at + 1
            if at < len(tokens) and tokens[at] in "?*+":
                node, at = (tokens[at], node), at + 1
            items.append(node)
        return ("seq", items), at

    return sequence(0)[0]


def reach(node, stages, starts, exhausted):
    """The positions at which `node` can stop, having started at any of `starts`."""
    if len(stages) in starts:
        exhausted.append(True)
    if isinstance(node, str):
        return {at + 1 for at in starts if at < len(stages) and stages[at] == node}
    operator, body = node
    if operator == "seq":
        for item in body:
            starts = reach(item, stages, starts, exhausted)
        return starts
    if operator == "?":
        return starts | reach(body, stages, starts, exhausted)
    found, frontier = (set(starts) if operator == "*" else set()), starts
    while frontier := reach(body, stages, frontier, exhausted) - found:
        found |= frontier
    return found


def readme_contract():
    text = (HERE / "README.md").read_text()
    rows = {}
    for line in text.splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        head = re.fullmatch(r"`([a-z.]+)(\[[a-z]\])?`(?: \(batch\))?", cells[0])
        if not line.startswith("|") or len(cells) != 4 or head is None:
            continue
        kinds = KINDS if cells[1] == "all" else tuple(kind.strip() for kind in cells[1].split(","))
        names = re.findall(r"`([a-z_0-9]+\??)`", cells[2])
        for kind in kinds:
            if kind not in KINDS or (head[1], kind) in rows:
                raise Harness(f"README.md: stage table row for {head[1]} and kind {kind!r} is unknown or repeated")
            rows[head[1], kind] = (head[2] is not None, {name for name in names if not name.endswith("?")},
                                   {name.rstrip("?") for name in names})
    block = re.search(r"```sequences\n(.*?)```", text, re.S)
    if block is None:
        raise Harness("README.md: no sequences block")
    sequences = {kind.strip(): parse_sequence(items) for kind, items in
                 (line.split(":", 1) for line in block[1].splitlines() if line.strip())}
    return rows, sequences


def check_contract(name, events, contract):
    """Every event has the README's fields and index, and every segment its kind's stage sequence."""
    rows, sequences = contract
    segments = []
    opened = None
    for event in events:
        stage, kind = event["stage"], event.get("kind")
        if (stage, kind) not in rows:
            raise Harness(f"{name}: README.md has no row for stage {stage} of kind {kind} (seq {event['seq']})")
        indexed, needed, allowed = rows[stage, kind]
        fields = set(event) - set(ENVELOPE) - {"seq", "note"}
        if not needed <= fields <= allowed:
            raise Harness(f"{name}: {label(event)} of kind {kind} has fields {sorted(fields)}, "
                          f"README.md says {sorted(needed)} of {sorted(allowed)}")
        if indexed != ("index" in event):
            raise Harness(f"{name}: {label(event)} of kind {kind} and README.md disagree on having an index")
        if stage in LOCATED or stage == "end":
            if stage != "end" and segments:
                segments[-1]["cut"] = True
            opened = event.get("cause", stage) if stage in ("retry", "grow") else None
            continue
        key = tuple(event[field] for field in ("revision", "attempt", "trial", "kind"))
        if not segments or opened is not None or segments[-1]["key"] != key:
            segments.append(dict(key=key, stages=[], counts={}, cut=False, opened=opened))
            opened = None
        segment = segments[-1]
        if indexed and event["index"] != segment["counts"].get(stage, 0):
            raise Harness(f"{name}: {label(event)} is event {segment['counts'].get(stage, 0)} of its stage "
                          f"in {key}; README.md numbers from 0")
        segment["counts"][stage] = segment["counts"].get(stage, 0) + 1
        segment["stages"].append(stage)
    for segment in segments:
        stages, kind = segment["stages"], segment["key"][3]
        exhausted = []
        whole = len(stages) in reach(sequences[kind], stages, {0}, exhausted)
        if not (whole or (segment["cut"] and exhausted)):
            raise Harness(f"{name}: segment {segment['key']} does not fit README.md's sequence for {kind}: "
                          f"{' '.join(stages)}")
        if (stages[0] == "input") == (segment["opened"] in ("value-permutation", "whole-values", "layout-growth")):
            raise Harness(f"{name}: segment {segment['key']} opened by {segment['opened']} "
                          f"{'has' if stages[0] == 'input' else 'lacks'} an input event")


# Building a corpus entry and running the two probes on it.


def root_of(scheme, roots):
    if scheme not in roots:
        raise Harness(f"unknown file root {scheme!r}")
    if roots[scheme] is None:
        raise Harness(f"the {scheme} corpus is not available")
    return roots[scheme]


def materialize(entry, folder, roots):
    for name, source in entry.get("files", {}).items():
        target = folder / name
        target.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(source, dict) and "text" in source:
            text = source["text"]
        else:
            origin = source if isinstance(source, str) else source["from"]
            scheme, _, relative = origin.partition(":")
            text = (root_of(scheme, roots) / relative).read_text()
            for old, new in ([] if isinstance(source, str) else source.get("replace", [])):
                if text.count(old) != 1:
                    raise Harness(f"{entry['id']}: {name}: expected one occurrence of {old!r}")
                text = text.replace(old, new)
        target.write_text(text)


def command_of(text):
    """Leading NAME=VALUE words set the environment of the command."""
    words = shlex.split(text)
    env = dict(os.environ)
    while words and "=" in words[0] and not words[0].startswith(("-", "/", ".")):
        name, _, value = words.pop(0).partition("=")
        env[name] = value
    return words, env


def run_entry(entry, args, roots, ranks, gates, patterns):
    folder = Path(args.work) / entry["id"]
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    try:
        materialize(entry, folder, roots)
    except OSError as error:
        raise Harness(f"{entry['id']}: {error}") from error
    revisions = []
    for number, (module, config) in enumerate(entry["revisions"]):
        document = f"revision-{number}.json"
        # Relative names keep the document, and so its digest, the same on every machine.
        exported = subprocess.run([args.exporter, module, config], cwd=folder, capture_output=True, text=True)
        if exported.returncode:
            raise Harness(f"{entry['id']}: the exporter refused {module} {config}: {exported.stderr.strip()}")
        (folder / document).write_text(exported.stdout)
        revisions.append(dict(module=module, config=config, document=document))
    request = dict(entry=entry["id"], kind=entry["kind"], options=entry.get("options", {}), revisions=revisions)
    (folder / "request.json").write_text(json.dumps(request, indent=1) + "\n")

    def probe(side, extra=()):
        words, env = command_of(getattr(args, side))
        with (folder / f"{side}.jsonl").open("w") as stream:
            return subprocess.Popen([*words, *extra, "request.json"], cwd=folder, env=env, stdout=stream,
                                    stderr=subprocess.PIPE, text=True)

    processes = {side: probe(side) for side in ("left", "right")}
    for side, process in processes.items():
        _, errors = process.communicate()
        if process.returncode:
            raise Harness(f"{entry['id']}: the {side} probe exited {process.returncode}: {errors.strip()[-2000:]}")
    through = required_through(entry, gates, ranks, args.mode, args.slice)
    left, right = (read_stream(folder / f"{side}.jsonl") for side in ("left", "right"))
    if args.mode == "port":
        # Everything a port emits must agree; its gate says how far it must get.
        # With --slice only that slice's gates are read, so later slices may have moved the entry on.
        outcome = ratchet(compare_streams(left, right, ranks, None, False, patterns), through, ranks,
                          exact=not args.slice)
    else:
        outcome = compare_streams(left, right, ranks, through, through is not None, patterns)
    if outcome["status"] == "diverged" and args.dump:
        for side in ("left", "right"):
            if outcome[side + "_seq"] is not None:
                target = Path(args.dump).resolve() / entry["id"] / side
                probe(side, ["--dump-seq", str(outcome[side + "_seq"]), "--dump-dir", str(target)]).communicate()
    return through, outcome


def examples_root():
    pins = tomllib.loads((REPO / "conformance/corpora.toml").read_text())["corpus"]
    commit = next(item["commit"] for item in pins if item["id"] == "examples")
    cache = Path(os.environ.get("DIVE_CACHE_DIR", Path.home() / ".cache/dive"))
    folder = cache / "git/examples" / commit / "specifications"
    return folder if folder.is_dir() else None


def recomp_root():
    fetched = subprocess.run([HERE.parent / "fetch-recomp-inputs.sh"], capture_output=True, text=True)
    return Path(fetched.stdout.strip()) if fetched.returncode == 0 else None


def command_run(args):
    if args.mode is None:
        args.mode = "self" if args.right == args.left else "port"
    ranks, gates, _ = load_gates()
    corpus = load_corpus()
    chosen = [corpus[name] for name in args.entry] if args.entry else list(corpus.values())
    roots = dict(repo=REPO, examples=Path(args.examples) if args.examples else examples_root(),
                 recomp=Path(args.recomp) if args.recomp else recomp_root())
    patterns = volatile()
    cleanup = None
    if args.work is None:
        cleanup = tempfile.TemporaryDirectory(prefix="dive-probe-")
        args.work = cleanup.name
    status = 0
    try:
        with ThreadPoolExecutor(args.jobs) as pool:
            jobs = [(entry, pool.submit(run_entry, entry, args, roots, ranks, gates, patterns)) for entry in chosen]
            for entry, job in jobs:
                try:
                    through, outcome = job.result()
                except Harness as error:
                    print(f"{entry['id']}: FAILED: {error}", flush=True)
                    status = 2
                    continue
                if args.json:
                    keys = ("status", "stage", "index", "field", "compared", "reached")
                    print(json.dumps(dict(entry=entry["id"], through=through,
                                          **{key: outcome.get(key) for key in keys})), flush=True)
                else:
                    print(report(entry["id"], through, outcome), flush=True)
                if outcome["status"] in ("diverged", "behind", "ahead"):
                    status = status or 1
    finally:
        if cleanup is not None:
            cleanup.cleanup()
    return status


def command_selftest(args):
    """The oracle agrees with itself under two hash seeds, and each planted mutation is found where declared."""
    ranks, gates, mutations = load_gates()
    corpus = load_corpus()
    roots = dict(repo=REPO, examples=Path(args.examples) if args.examples else examples_root(),
                 recomp=Path(args.recomp) if args.recomp else recomp_root())
    patterns = volatile()
    probe = f"{shlex.quote(sys.executable)} {shlex.quote(str(HERE / 'probe.py'))}"
    status = 0
    with tempfile.TemporaryDirectory(prefix="dive-probe-") as work, ThreadPoolExecutor(args.jobs) as pool:
        def submit(entry, folder, right):
            options = argparse.Namespace(work=str(Path(work) / folder), exporter=args.exporter, mode="self", slice=[],
                                         dump=None, left="PYTHONHASHSEED=1 " + probe, right=right)
            return pool.submit(run_entry, entry, options, roots, ranks, gates, patterns)

        contract = readme_contract()
        chosen = [corpus[name] for name in args.entry] if args.entry else list(corpus.values())
        jobs = [(entry["id"], None, submit(entry, "seeds", "PYTHONHASHSEED=2 " + probe)) for entry in chosen]
        jobs += [(f"{m['entry']} --mutate {m['name']}", m,
                  submit(corpus[m["entry"]], m["name"], f"PYTHONHASHSEED=1 {probe} --mutate {m['name']}"))
                 for m in mutations if not args.entry or m["entry"] in args.entry]
        for name, mutation, job in jobs:
            try:
                _, outcome = job.result()
            except Harness as error:
                print(f"{name}: FAILED: {error}", flush=True)
                status = 2
                continue
            if mutation is None:
                good = outcome["status"] == "agree"
                text = f"agree under two hash seeds ({outcome['compared']} events)" if good else None
                if good:
                    try:
                        check_contract(name, read_stream(Path(work) / "seeds" / name / "left.jsonl"), contract)
                    except Harness as error:
                        print(f"{name}: FAILED: {error}", flush=True)
                        status = 2
                        continue
            else:
                where = f"{mutation['stage']}[{mutation['index']}]"
                good = outcome["status"] == "diverged" and outcome["event"] == where
                text = f"found at {where}" if good else f"expected a divergence at {where}"
            print(f"{name}: {text}" if good else f"{name}: {text or 'UNEXPECTED'}\n{report(name, None, outcome)}",
                  flush=True)
            status = status or int(not good)
        if not status:
            for name, good in comparator_cases(Path(work) / "seeds", ranks, patterns):
                print(f"comparator: {name}: {'found' if good else 'MISSED'}", flush=True)
                status = status or int(not good)
    return status


def comparator_cases(streams, ranks, patterns):
    """Streams the comparator must not pass, built from the real ones (for the entries that were run)."""

    def stream(entry):
        path = streams / entry / "left.jsonl"
        return read_stream(path) if path.exists() else None

    def refused(left, right, **options):
        try:
            compare_streams(left, right, ranks, patterns=patterns, **options)
        except Harness:
            return True
        return False

    def planted(events, through, change, **where):
        """Change the last event matching `where`; the comparison must diverge there."""
        position = max(n for n, event in enumerate(events)
                       if all(event.get(key) == value for key, value in where.items()))
        edited = copy.deepcopy(events)
        change(edited[position])
        outcome = compare_streams(events, edited, ranks, through, patterns=patterns)
        return (outcome["status"] == "diverged" and outcome["event"] == label(events[position])
                and outcome["envelope"]["revision"] == events[position]["revision"])

    any_stream = next((events for events in map(stream, sorted(p.name for p in streams.iterdir())) if events), None)
    if any_stream:
        yield "two empty streams", refused([], [], through="end")
        yield "two streams cut before end", refused(any_stream[:-1], any_stream[:-1], through="end")
        yield "two streams cut before end, gated through input", refused(any_stream[:1], any_stream[:1], through="input")
    proof = stream("toy-mutex")
    if proof:
        yield "certify after the sweeps, gated through certify", planted(
            proof, "certify", lambda event: event.update(failed="planted"), stage="certify")
    session = stream("kvs-small-edits")
    if session:
        yield "layer of a later revision, gated through layer", planted(
            session, "layer", lambda event: event["reached"].update(nodes=event["reached"]["nodes"] + 1),
            stage="layer", revision=1, index=2)
    if any_stream:
        # A port's stream against its gate: stopping where the gate says passes, and nothing else does.
        def port(right, through):
            return ratchet(compare_streams(any_stream, right, ranks, None, False, patterns), through, ranks)["status"]

        def stops(count, at):
            head = any_stream[:count]
            envelope = {key: head[-1][key] for key in ENVELOPE[2:]}
            return [*head, dict(seq=count, stage="unported", at=at, **envelope),
                    dict(seq=count + 1, stage="end", exit=2, **envelope)]

        yield "a port that stops where its gate says passes", port(stops(1, "constants"), "input") == "partial"
        yield "a port behind its gate", port(stops(1, "constants"), "constants") == "behind"
        yield "a port ahead of its gate", port(stops(2, any_stream[2]["stage"]), "input") == "ahead"
        yield "a port that ends without saying where it stopped", port(stops(1, "constants")[::2], "input") == "diverged"
        yield "a port that stops with a wrong event before it", port(
            [any_stream[0], {**any_stream[1], "planted": True}, *stops(2, "spec")[2:]], "input") == "diverged"
        yield "an empty port stream", refused(any_stream, [], required=False)
    named = stream("volatile-names")
    if named:
        yield "a state variable named seconds", planted(
            named, None, lambda event: event["values"].update(seconds=7), stage="trace")
        yield "a record field named delay_ms", planted(
            named, None, lambda event: event["values"]["r"]["record"].update(delay_ms=7), stage="trace")


def command_diff(args):
    ranks, _, _ = load_gates()
    outcome = compare_streams(read_stream(args.left), read_stream(args.right), ranks, args.through,
                              not args.optional, volatile())
    print(report(f"{args.left} {args.right}", args.through, outcome))
    return int(outcome["status"] == "diverged")


def command_list(_args):
    ranks, gates, _ = load_gates()
    print("stages:", " ".join(ranks))
    for entry in load_corpus().values():
        needs = {mode: required_through(entry, gates, ranks, mode, ()) for mode in ("self", "port")}
        print(f"{entry['id']:28} {entry['kind']:10} {entry['slice']:4} "
              f"self through {needs['self'] or '-':12} port through {needs['port'] or '-'}")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("run", help="probe corpus entries with two commands and compare")
    python = f"{shlex.quote(sys.executable)} {shlex.quote(str(HERE / 'probe.py'))}"
    run.add_argument("--left", default=python, help="probe command; the request path is appended")
    run.add_argument("--right", default=python)
    run.add_argument("--mode", choices=("self", "port"),
                     help="which gates apply: the oracle against itself (the default without --right), "
                          "or the port against the oracle")
    run.add_argument("--slice", action="append", default=[], help="apply only this slice's gates")
    run.add_argument("--entry", action="append", default=[])
    run.add_argument("--exporter", default=str(REPO / "target/release/examples/symbolic_input"))
    run.add_argument("--examples", help="specifications directory of the pinned Examples corpus")
    run.add_argument("--recomp", help="directory printed by fetch-recomp-inputs.sh")
    run.add_argument("--work", help="keep requests, documents and streams here")
    run.add_argument("--dump", help="on a divergence, write both sides' diagrams of that event here")
    run.add_argument("--jobs", type=int, default=4)
    run.add_argument("--json", action="store_true", help="one JSON line per entry")
    run.set_defaults(function=command_run)
    diff = commands.add_parser("diff", help="compare two saved streams")
    diff.add_argument("left")
    diff.add_argument("right")
    diff.add_argument("--through")
    diff.add_argument("--optional", action="store_true", help="an unported event ends the comparison in agreement")
    diff.set_defaults(function=command_diff)
    selftest = commands.add_parser("selftest", help="two hash seeds over the corpus, then the planted mutations")
    selftest.add_argument("--entry", action="append", default=[])
    selftest.add_argument("--exporter", default=str(REPO / "target/release/examples/symbolic_input"))
    selftest.add_argument("--examples")
    selftest.add_argument("--recomp")
    selftest.add_argument("--jobs", type=int, default=4)
    selftest.set_defaults(function=command_selftest)
    commands.add_parser("list", help="print the stage order and every corpus entry").set_defaults(function=command_list)
    args = parser.parse_args()
    try:
        return args.function(args)
    except Harness as error:
        print(f"compare: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
