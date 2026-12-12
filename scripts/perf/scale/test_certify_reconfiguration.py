#!/usr/bin/env python3
"""Offline tests of certify_reconfiguration's command line: the checker it runs.

Run with `python3 scripts/perf/scale/test_certify_reconfiguration.py`.
"""

import contextlib
import io
from pathlib import Path
import unittest

from certify_reconfiguration import parse_args


class CheckerSelection(unittest.TestCase):
    def test_the_default_checker_sits_beside_the_exporter(self):
        args = parse_args(["src", "--exporter", "/opt/bin/symbolic_input", "--dive", "/opt/bin/dive"])
        self.assertEqual(args.checker, [Path("/opt/bin/named_induction")])

    def test_an_explicit_checker_is_run_directly(self):
        args = parse_args(["src", "--exporter", "/opt/bin/symbolic_input", "--dive", "/opt/bin/dive",
                           "--named-induction", "/opt/other/named_induction"])
        self.assertEqual(args.checker, [Path("/opt/other/named_induction")])

    def test_the_python_checker_option_is_gone(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as stop:
            parse_args(["src", "--exporter", "/opt/bin/symbolic_input", "--dive", "/opt/bin/dive",
                        "--python", "/usr/bin/python3"])
        self.assertEqual(stop.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
