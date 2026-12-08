#!/usr/bin/env python3
"""Replay a `dive-symbolic-replay-v1` reachability fixture with CUDD alone.

The file imports nothing from the symbolic engine. `fixpoint` is the schedule
the fixture format defines; the exporter runs the same function on the
engine's live diagrams to record the expected per-layer numbers.
"""

import argparse
import gzip
import json
from pathlib import Path
import resource
import sys
import time
import warnings

from dd import cudd

FORMAT = "dive-symbolic-replay-v1"


def state_count(b, root, current):
    """Exact number of assignments to the `current` variables satisfying `root`."""
    width = len(current)
    positions = {name: i for i, name in enumerate(sorted(current, key=b.level_of_var))}
    memo = {int(b.true): (width, 1)}

    def below(edge, start):
        level, count = memo[int(edge) & ~1]
        if edge.negated:
            count = (1 << (width - level)) - count
        return count << (level - start)

    stack = [~root if root.negated else root]
    while stack:
        node = stack[-1]
        if int(node) in memo:
            stack.pop()
            continue
        low, high = node.low, node.high
        children = [~edge if edge.negated else edge for edge in (low, high)]
        missing = [child for child in children if int(child) not in memo]
        if missing:
            stack.extend(missing)
            continue
        level = positions[node.var]
        memo[int(node)] = (level, below(low, level + 1) + below(high, level + 1))
        stack.pop()
    return below(root, 0)


def image(b, states, action):
    result = states & action["guard"]
    for relation, quantify, rename in action["partitions"]:
        result = b.let(rename, cudd.and_exists(result, relation, quantify))
    return result


def fixpoint(b, problem, follow=None, retain=None):
    """Breadth-first layers; each layer expands the smaller of frontier and reached.

    `follow` replays recorded source choices in place of comparing node counts.
    `retain` overrides whether every frontier stays referenced until the end,
    as the engine keeps its layers for counterexample reconstruction.
    """
    false = b.false
    constraint = problem["constraint"]
    actions = problem["actions"]
    layer_checks = [check for check in problem["checks"] if check["when"] == "layer"]
    reached = frontier = last = problem["initial"]
    iterations = []
    result = {"iterations": iterations}
    layers = [] if (problem["retain_layers"] if retain is None else retain) else None
    while frontier != false:
        if layers is not None:
            layers.append(frontier)
        for check in layer_checks:
            if frontier & ~check["holds"] != false:
                result.update(verdict="violation", check=check["name"], depth=len(iterations) + 1)
                return result
        sources = frontier & constraint
        admitted = reached & constraint
        source_nodes, admitted_nodes = sources.dag_size, admitted.dag_size
        use_reached = admitted_nodes < source_nodes if follow is None else follow[len(iterations)] == "reached"
        iterations.append(dict(
            frontier_nodes=frontier.dag_size,
            reached_nodes=reached.dag_size,
            source="reached" if use_reached else "frontier",
            source_nodes=admitted_nodes if use_reached else source_nodes,
        ))
        if use_reached:
            sources = admitted
        successors = false
        for action in actions:
            successors |= image(b, sources, action)
        last = frontier
        frontier = successors & ~reached
        reached |= frontier
    final = reached & constraint
    for check in problem["checks"]:
        if check["when"] == "final" and final & ~check["holds"] != false:
            result.update(verdict="violation", check=check["name"], depth=len(iterations))
            return result
    started = time.monotonic()
    current = problem["current"]
    permutations = problem["count"]
    distinct = generated = 0
    for equations in permutations:
        subset = final
        for equation in equations:
            subset &= equation
            if subset == false:
                break
        distinct += state_count(b, subset, current)
        generated += sum(state_count(b, subset & action["count_guard"], current) for action in actions)
    if distinct % len(permutations) or generated % len(permutations):
        raise ArithmeticError("incomplete symmetry orbit")
    result.update(
        verdict="success",
        distinct=distinct // len(permutations),
        generated=problem["initial_generated"] + generated // len(permutations),
        depth=max(1, len(iterations) - int(last & constraint == false)),
        reachable_bdd_nodes=final.dag_size,
        count_seconds=time.monotonic() - started,
    )
    return result


def read(path):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt", encoding="ascii") as stream:
        document = json.load(stream)
    if document.get("format") != FORMAT:
        raise ValueError("expected a " + FORMAT + " fixture")
    return document


def load(document, b):
    """Rebuild every root in a fresh manager whose levels equal the fixture's."""
    names = [None] * document["levels"]
    for variable in document["variables"]:
        names[variable["current"]] = variable["name"]
        names[variable["next"]] = variable["name"] + "_next"
    b.configure(reordering=False)
    b.declare(*names)
    if any(b.level_of_var(name) != level for level, name in enumerate(names)):
        raise ValueError("manager levels differ from the fixture")
    variables = [b.var(name) for name in names]
    nodes = [None, b.true]

    def edge(ref):
        if type(ref) is not int or not 0 < abs(ref) < len(nodes):
            raise ValueError("invalid fixture edge")
        return nodes[ref] if ref > 0 else ~nodes[-ref]

    for level, low, high in document["nodes"]:
        nodes.append(b.ite(variables[level], edge(high), edge(low)))
    partitions = [
        (edge(part["relation"]), [names[level] for level in part["quantify"]],
         {names[source]: names[target] for source, target in part["rename"]})
        for part in document["partitions"]
    ]
    return dict(
        current=[variable["name"] for variable in document["variables"]],
        initial=edge(document["initial"]),
        constraint=edge(document["constraint"]),
        initial_generated=int(document["initial_generated"]),
        actions=[
            dict(guard=edge(action["guard"]), count_guard=edge(action["count_guard"]),
                 partitions=[partitions[index] for index in action["partitions"]])
            for action in document["actions"]
        ],
        checks=[dict(check, holds=edge(check["holds"])) for check in document["checks"]],
        count=[[edge(ref) for ref in equations] for equations in document["count"]["permutations"]],
        retain_layers=document["schedule"]["retain_layers"],
    )


def compare(result, expected):
    """Names of the expected fields the replay failed to reproduce."""
    wrong = []
    for key in ("verdict", "check", "depth", "reachable_bdd_nodes", "iterations"):
        if key in expected and result.get(key) != expected[key]:
            wrong.append(key)
    for key in ("distinct", "generated"):
        if key in expected and result.get(key) != int(expected[key]):
            wrong.append(key)
    return wrong


def resident_kib():
    with open("/proc/self/statm", encoding="ascii") as stream:
        return int(stream.read().split()[1]) * resource.getpagesize() >> 10


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    parser.add_argument("--follow", action="store_true",
                        help="take each layer's source from the fixture instead of comparing node counts")
    parser.add_argument("--drop-layers", action="store_true",
                        help="release each frontier after its layer even when the engine keeps them")
    args = parser.parse_args()
    started = time.monotonic()
    document = read(args.fixture)
    b = cudd.BDD(memory_estimate=document["engine"]["memory_estimate"])
    problem = load(document, b)
    expected = document["expected"]
    nodes = len(document["nodes"])
    del document
    loaded = time.monotonic()
    loaded_rss = resident_kib()
    follow = [layer["source"] for layer in expected["iterations"]] if args.follow else None
    result = fixpoint(b, problem, follow, False if args.drop_layers else None)
    finished = time.monotonic()
    wrong = compare(result, expected)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        statistics = b.statistics()
    count_seconds = result.pop("count_seconds", 0.0)
    report = dict(
        format="dive-symbolic-replay-report-v1",
        fixture=args.fixture.name,
        matches_expected=not wrong,
        mismatched=wrong,
        verdict=result["verdict"],
        distinct=result.get("distinct"),
        generated=result.get("generated"),
        depth=result["depth"],
        reachable_bdd_nodes=result.get("reachable_bdd_nodes"),
        layers=len(result["iterations"]),
        fixture_nodes=nodes,
        load_seconds=round(loaded - started, 6),
        fixpoint_seconds=round(finished - loaded - count_seconds, 6),
        count_seconds=round(count_seconds, 6),
        loaded_rss_kib=loaded_rss,
        peak_rss_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
        cudd_peak_live_nodes=statistics["peak_live_nodes"],
        cudd_memory_bytes=int(statistics["mem"]),
    )
    print(json.dumps(report), flush=True)
    return 0 if not wrong else 1


if __name__ == "__main__":
    sys.exit(main())
