#!/usr/bin/env python3
"""The single named EWD exception must not admit arbitrary refusals, and only on Core."""

import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tomllib
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

sys.dont_write_bytecode = True

SPEC = importlib.util.spec_from_file_location(
    "bare_use_smoke", Path(__file__).with_name("bare-use-smoke.py")
)
SMOKE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SMOKE)


class RefusalTests(unittest.TestCase):
    def test_only_exact_ewd_cases_are_admitted(self):
        report = {"verdict": "unsupported", "engine": "core", "message": SMOKE.VIEW_REFUSAL}
        self.assertTrue(SMOKE.expected_ewd_refusal("ewd998/EWD998ChanID", 3, report))
        for model in SMOKE.MODELS:
            if model != "ewd998/EWD998ChanID":
                self.assertFalse(SMOKE.expected_ewd_refusal(model, 3, report))
        for field, value in [
            ("message", "another unsupported feature"),
            # Refusals Core no longer gives for this model.
            ("message", "a recursive function used other than applied (M1 core)"),
            ("message", "an operator parameter of a recursive operator (M1 core)"),
            ("message", report["message"] + " with unproved context"),
            ("verdict", "evaluation-error"),
            ("engine", "auto"),
            ("engine", "reference"),
        ]:
            self.assertFalse(SMOKE.expected_ewd_refusal(
                "ewd998/EWD998ChanID", 3, {**report, field: value}
            ))
        self.assertFalse(SMOKE.expected_ewd_refusal("ewd998/EWD998ChanID", 13, report))
        without_engine = {k: v for k, v in report.items() if k != "engine"}
        self.assertFalse(SMOKE.expected_ewd_refusal("ewd998/EWD998ChanID", 3, without_engine))

    def test_core_view_refusal_is_admitted_and_the_reference_form_is_not(self):
        view = ("graph capture with VIEW requires quotient edge and closing-state evidence")
        core = {"verdict": "unsupported", "engine": "core",
                "message": f"temporal properties: {view} (core)"}
        self.assertTrue(SMOKE.expected_ewd_refusal("ewd998/EWD998ChanID", 3, core))
        self.assertFalse(SMOKE.expected_ewd_refusal(
            "ewd998/EWD998ChanID", 3, {**core, "message": view}
        ))


class ArchiveSmokeTests(unittest.TestCase):
    def test_archive_checks_original_examples_with_an_empty_dive_environment(self):
        root = Path(SMOKE.__file__).resolve().parent.parent
        corpora = tomllib.loads((root / "conformance/corpora.toml").read_text())
        pin = next(entry for entry in corpora["corpus"] if entry["id"] == "examples")
        results = [subprocess.CompletedProcess([], 0)]
        for model in SMOKE.MODELS:
            results.append(subprocess.CompletedProcess([], 0, '{"accepted": true}', ""))
            verdict = {"verdict": "success", "engine": "core"}
            if model == "ewd998/EWD998ChanID":
                verdict.update(verdict="unsupported", message=SMOKE.VIEW_REFUSAL)
                results.append(subprocess.CompletedProcess([], 3, json.dumps(verdict), ""))
            else:
                results.append(subprocess.CompletedProcess([], 0, json.dumps(verdict), ""))
        binary = str(Path("/unpacked/dive").resolve())
        with (patch.object(sys, "argv", ["bare-use-smoke.py", binary, "--archive"]),
              patch.object(SMOKE, "fetch_examples") as fetch,
              patch.object(SMOKE.subprocess, "check_output", return_value=pin["commit"] + "\n") as head,
              patch.object(SMOKE.subprocess, "run", side_effect=results) as run,
              redirect_stdout(io.StringIO()) as stdout):
            self.assertEqual(SMOKE.main(), 0)

        checkout, repo, commit = fetch.call_args.args
        self.assertEqual((repo, commit), (pin["repo"], pin["commit"]))
        head.assert_called_once_with(["git", "-C", str(checkout), "rev-parse", "HEAD"], text=True)
        git_check, *children = run.call_args_list
        self.assertEqual(git_check.args[0], ["git", "-C", str(checkout), "diff", "--quiet", "HEAD", "--"])
        self.assertNotIn("env", git_check.kwargs)
        self.assertEqual(len(children), 2 * len(SMOKE.MODELS))
        for index, model in enumerate(SMOKE.MODELS):
            source = checkout / "specifications" / f"{model}.tla"
            for subcommand, child in zip(("analyze", "check"), children[index * 2:index * 2 + 2], strict=True):
                self.assertEqual(child.args[0][:3], [binary, subcommand, source.name])
                self.assertEqual(child.kwargs["cwd"], source.parent)
                self.assertEqual(child.kwargs["env"], {"PATH": ""})
                self.assertFalse(any(arg.startswith(("--module-path", "--library-path"))
                                     for arg in child.args[0]))
        self.assertIn("resolved=10, checked=9, refused=1", stdout.getvalue())


if __name__ == "__main__":
    unittest.main()
