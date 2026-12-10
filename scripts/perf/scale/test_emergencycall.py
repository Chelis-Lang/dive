"""Exercise the EmergencyCall import and partial-predicate regressions."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from emergencycall import PARTITION, check_cell, default_checker


def compare_cells(helper, module, exporter, checker, dive, scratch):
    """Close four nonempty cells of the published Init1 with both checkers."""
    reduced = "INIT Init1\nNEXT Next\nINVARIANTS TypeInvariant SetInvariant F1\n"
    reduced_cfg = scratch / "reduced.cfg"
    reduced_cfg.write_text(reduced)
    core_dir = scratch / "core"
    core_dir.mkdir()
    core_module = core_dir / module.name
    core_cfg = core_dir / "cell.cfg"
    core_cfg.write_text(
        reduced.replace("INIT Init1", "INIT CellInit").replace("F1\n", "F1 CellInvariant\n")
    )
    source, footer = module.read_text().rsplit("\n====", maxsplit=1)
    for cell in range(4):
        symbolic = json.loads(subprocess.check_output(
            [sys.executable, helper, module, reduced_cfg, "--exporter", exporter,
             "--checker", checker, "--cell", str(cell)],
            text=True,
        ))
        policy = "\n".join(
            f"    /\\ {name} = {(cell >> bit) & 1}" for bit, name in enumerate(PARTITION)
        )
        core_module.write_text(
            f"{source}\nCellInvariant ==\n{policy}\n"
            f"CellInit == Init1 /\\ CellInvariant\n===={footer}"
        )
        core = json.loads(subprocess.check_output(
            [dive, "check", core_module, "--config", core_cfg, "--store", "exact",
             "--compat=tlc", "--workers", "1", "--seed", "0", "--fp", "0", "--output", "json"],
            text=True,
        ))
        stats = core["statistics"]
        observed = tuple(symbolic[key] for key in ("initial", "distinct", "generated", "depth"))
        expected = tuple(stats[key] for key in ("initial_generated", "distinct", "generated", "depth"))
        if (
            not symbolic["closed"] or symbolic["cell"] != cell or observed[0] == 0
            or core["verdict"] != "success" or stats["left_on_queue"] != 0 or observed != expected
        ):
            raise AssertionError((cell, symbolic, core))
        print(f"Init1 cell {cell}: exact Core and whole_cells agree {observed}", flush=True)


def check_trace_publication(helper, module, exporter, checker, dive, scratch):
    cfg = scratch / "witness.cfg"
    cfg.write_text("INIT Init\nNEXT Next\nINVARIANTS TypeInvariant SetInvariant F1\n")
    trace_path = scratch / "witness.json"

    def run(candidate, cell):
        return subprocess.run(
            [sys.executable, helper, module, cfg, "--exporter", exporter, "--checker", candidate,
             "--validator", dive, "--trace", trace_path, "--cell", str(cell)],
            capture_output=True,
            text=True,
        )

    positive = run(checker, 0)
    row = json.loads(positive.stdout)
    trace = json.loads(trace_path.read_bytes())
    if (
        positive.returncode != 1 or positive.stderr or row["cell"] != 0
        or row["ending"] != {"kind": "invariant", "name": "F1"} or not row["trace_validated"]
    ):
        raise AssertionError(positive)

    checker_row = {key: row[key] for key in ("closed", "depth", "ending")}
    checker_row["trace"] = trace
    adapter = scratch / "checker-adapter"
    preserved = trace_path.read_bytes()

    def refuse(candidate_row, cell, reason):
        adapter.write_text(f"#!{sys.executable}\nprint({json.dumps(candidate_row)!r})\n")
        adapter.chmod(0o700)
        result = run(adapter, cell)
        if (result.returncode, result.stdout, result.stderr.strip(), trace_path.read_bytes()) != (
            1, "", f"unsupported: {reason}", preserved
        ):
            raise AssertionError(result)

    refuse(checker_row, 63, "trace leaves the selected EmergencyCall cell")
    late_escape = deepcopy(checker_row)
    late_escape["trace"]["states"][-1]["values"][PARTITION[0]] = 1
    refuse(late_escape, 0, "trace leaves the selected EmergencyCall cell")
    refuse(checker_row | {"depth": row["depth"] + 1}, 0,
           "trace length does not match the reported depth")
    refuse(checker_row | {"ending": {"kind": "deadlock"}}, 0,
           "trace ending does not match the violation report")
    behavior = deepcopy(checker_row)
    behavior["ending"] = behavior["trace"]["ending"] = {"kind": "behavior"}
    refuse(behavior, 0, "trace ending does not match the violation report")
    shortened = deepcopy(checker_row)
    shortened["trace"]["states"] = shortened["trace"]["states"][:1]
    shortened["depth"] = 1
    refuse(shortened, 0, "independent source trace validation failed")
    print("F1 trace validation binds the selected cell, ending and depth", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", type=Path, help="published EmergencyCall module")
    parser.add_argument("--exporter", type=Path, required=True)
    parser.add_argument("--checker", type=Path, default=default_checker())
    parser.add_argument("--dive", type=Path, help="also compare four Init1 cells with exact Core")
    args = parser.parse_args()
    exporter = args.exporter.resolve()
    checker = args.checker.resolve()
    helper = Path(__file__).with_name("emergencycall.py")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        module = root / args.module.name
        module.write_bytes(args.module.read_bytes())
        if args.dive:
            compare_cells(helper, module, exporter, checker, args.dive.resolve(), root)
            check_trace_publication(helper, module, exporter, checker, args.dive.resolve(), root)
        cfg = root / "check.cfg"
        cfg.write_text("INIT Init1\nNEXT Next\nINVARIANT F1\n")
        bound = json.loads(subprocess.check_output([exporter, module, cfg]))
        standard = next(f["source"] for f in bound["ir"]["files"] if f["module"] == "TLC")
        lines = standard.splitlines(keepends=True)
        end = next(i for i, line in enumerate(lines) if line.startswith("===="))
        lines.insert(end, "AuditPartial == (CASE FALSE -> 0) /= 0\n")
        (root / "TLC.tla").write_text("".join(lines))
        cfg.write_text("INIT Init1\nNEXT Next\nINVARIANT AuditPartial\n")
        check = subprocess.run(
            [sys.executable, helper, module, cfg, "--exporter", exporter, "--checker", checker],
            capture_output=True,
            text=True,
        )
        if (check.returncode, check.stdout, check.stderr.strip()) != (
            1, "", "unsupported: unrecognized bound EmergencyCall module or import"
        ):
            raise AssertionError((check.returncode, check.stdout, check.stderr))
        bound = subprocess.check_output([exporter, module, cfg], text=True)
        try:
            check_cell(checker, bound, 0)
        except ValueError as error:
            if str(error) != "partial finite value in predicate or quantifier domain":
                raise
        else:
            raise AssertionError("undefined CASE operand admitted in a predicate")


if __name__ == "__main__":
    main()
