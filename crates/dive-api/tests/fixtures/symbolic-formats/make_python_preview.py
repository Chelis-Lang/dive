#!/usr/bin/env python3
"""Writes python-preview/: artifacts the Python symbolic preview wrote, for
tests/symbolic_formats.rs to read as the previous version of each format.

    target/symbolic-python/bin/python -I make_python_preview.py \\
        --exporter target/release/examples/symbolic_input --dive target/release/dive

Needs Python 3.11 with dd/CUDD (scripts/symbolic/requirements.txt) and a
release build of the exporter and dive from the same checkout. Each artifact
comes from the real engine (scripts/symbolic/check.py or
check_named_induction.py) run on the models in python-preview/models/ under
the fixed proof key KEY. The artifacts are written once and kept: they are
what a stored preview file looks like, so regenerating them is only needed
when a test wants a new one.

python-preview.json lists, per artifact, its file, the stable fields of the
row Python printed when writing it, and what a reader needs to check it:

  predicate    finite-state-predicate-v1 from a symbolic search
  closure      finite-state-predicate-v1 with a closure_receipt, from a
               property proof under KEY
  whole        dive-whole-values-predicate-v1, sealed under KEY
  certificate  dive-finite-induction-certificate-v1, sealed under KEY;
               "worker" is the sha256 of finite_certificate.py that the seal
               binds
  named        source-named-induction-v1
  cache        source-obligation-cache-v1 under KEY; "namespace" is the
               namespace VerifiedObligations was opened with and "context"
               the context it derived from it and the implementation
  support      dive-occupancy-support-v1; "verified" is the row of
               verifying it again
  path         dive-symbolic-path-receipt-v1

"implementation" is what obligation_receipt.implementation returned: the
identity every sealed artifact above binds.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
OUT = HERE / "python-preview"
MODELS = OUT / "models"
ENGINE = HERE.parents[4] / "scripts" / "symbolic"
KEY = bytes(range(101, 133))
VOLATILE = {"module", "config"}


def stable(row):
    """The row without paths and timings."""
    return {name: value for name, value in row.items()
            if name not in VOLATILE and not name.endswith("seconds")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exporter", type=Path, required=True)
    parser.add_argument("--dive", type=Path, required=True)
    args = parser.parse_args()
    exporter, dive = args.exporter.resolve(), args.dive.resolve()
    manifest = {"key": KEY.hex(), "artifacts": {}}
    with TemporaryDirectory() as temp:
        root = Path(temp)
        work = root / "models"
        shutil.copytree(MODELS, work)
        key = root / "key"
        key.write_bytes(KEY)
        key.chmod(0o600)
        env = dict(os.environ, DIVE_SYMBOLIC_PROOF_KEY=str(key))

        def check(name, module, config, *options, status=0, signed=True, keep=True):
            artifact = root / name
            command = [sys.executable, ENGINE / "check.py", work / module, work / config,
                       "--exporter", exporter, "--dive", dive, *options]
            command = [str(part) if part != "@" else str(artifact) for part in command]
            run = subprocess.run(command, capture_output=True, text=True, timeout=120,
                                 env=env if signed else {k: v for k, v in env.items()
                                                         if k != "DIVE_SYMBOLIC_PROOF_KEY"})
            if run.returncode != status:
                raise RuntimeError((command, run.returncode, run.stdout, run.stderr))
            row = json.loads(run.stdout.splitlines()[-1])
            if keep:
                shutil.copyfile(artifact, OUT / name)
            return {"file": name, "row": stable(row)}

        arts = manifest["artifacts"]
        arts["predicate"] = check("predicate.json", "Counter.tla", "Counter.cfg",
                                  "--type-invariant", "TypeOK", "--write-predicate", "@", signed=False)
        arts["closure"] = check("closure.json", "Families.tla", "Families.cfg", "--type-invariant",
                                "TypeOK", "--property-proof", "Diagonal", "--write-predicate", "@")
        arts["whole"] = check("whole.json", "WholeControl.tla", "WholeControl.cfg",
                              "--write-predicate", "@")
        arts["certificate"] = check("certificate.json", "Bounded.tla", "Bounded.cfg",
                                    "--finite-induction", "--write-predicate", "@")
        arts["certificate"]["worker"] = hashlib.sha256(
            (ENGINE / "finite_certificate.py").read_bytes()).hexdigest()
        arts["support"] = check("support.json", "Arm.tla", "Arm.cfg", "--occupancy",
                                "--type-invariant", "Bounds", "--write-predicate", "@")
        arts["support"]["verified"] = check("support.json", "Arm.tla", "Arm.cfg", "--occupancy",
                                            "--type-invariant", "Bounds", "--verify-predicate", "@",
                                            status=2, keep=False)["row"]
        arts["path"] = check("path.json", "PathControls.tla", "PathControls.cfg", "--type-invariant",
                             "TypeOK", "--symbolic-path", "--path-bound", "0", "--path-bound", "2",
                             "--k-induction", "2", "--write-path-receipt", "@")

        # Named induction runs in process so that the cache namespace can be
        # recorded as VerifiedObligations receives it.
        sys.path.insert(0, str(ENGINE))
        os.environ["DIVE_SYMBOLIC_PROOF_KEY"] = str(key)
        import obligation_receipt
        import verified_obligations
        opened = []
        original = verified_obligations.VerifiedObligations.__init__

        def record(self, path, namespace, implementations):
            original(self, path, namespace, implementations)
            opened.append((namespace, self.context))

        verified_obligations.VerifiedObligations.__init__ = record
        certificate, cache = root / "named.json", root / "cache.json"
        sys.argv = ["check_named_induction.py", str(work / "Bounds.tla"), str(work / "Bounds.cfg"),
                    "--exporter", str(exporter), "--layout", "Layout", "--candidate", "All",
                    "--property", "Safety", "--save", str(certificate), "--obligation-cache", str(cache)]
        try:
            runpy.run_path(str(ENGINE / "check_named_induction.py"), run_name="__main__")
        except SystemExit as stop:
            if stop.code:
                raise
        shutil.copyfile(certificate, OUT / "named.json")
        shutil.copyfile(cache, OUT / "cache.json")
        arts["named"] = {"file": "named.json"}
        arts["cache"] = {"file": "cache.json", "namespace": json.loads(json.dumps(opened[0][0])),
                         "context": opened[0][1]}
        manifest["implementation"] = obligation_receipt.implementation(str(exporter))
    (HERE / "python-preview.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
