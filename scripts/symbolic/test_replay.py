#!/usr/bin/env python3
"""Export the tiny replay model and replay it in a fresh process with CUDD alone.

Regenerate the committed fixture after a deliberate format or engine change:
    python scripts/symbolic/export_replay.py scripts/symbolic/fixtures/ReplayTiny.tla \
        scripts/symbolic/fixtures/ReplayTiny.cfg -o scripts/symbolic/fixtures/replay-tiny.json
"""

import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
FIXTURES = HERE / "fixtures"
EXPORTER = str(HERE.parents[1] / "target/release/examples/symbolic_input")


def export(output, config):
    subprocess.run([sys.executable, HERE / "export_replay.py", FIXTURES / "ReplayTiny.tla", config,
                    "--exporter", EXPORTER, "--output", output], check=True, capture_output=True, text=True)
    return json.loads(output.read_text())


def replay(fixture, *options):
    process = subprocess.run([sys.executable, HERE / "replay_reference.py", fixture, *options],
                             capture_output=True, text=True)
    return process.returncode, json.loads(process.stdout)


class ReplayFixture(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.folder = Path(directory.name)

    def test_committed_fixture_replays(self):
        for options in ((), ("--follow",)):
            status, report = replay(FIXTURES / "replay-tiny.json", *options)
            self.assertEqual((status, report["matches_expected"]), (0, True))
            # Three interchangeable processes: 7 orbits of 18 admitted states.
            self.assertEqual((report["distinct"], report["generated"], report["depth"], report["layers"]),
                             (7, 19, 5, 6))

    def test_export_reproduces_the_committed_fixture(self):
        fresh = export(self.folder / "fixture.json", FIXTURES / "ReplayTiny.cfg")
        committed = json.loads((FIXTURES / "replay-tiny.json").read_text())
        # The engine block carries the exporting run's timings.
        del fresh["engine"], committed["engine"]
        self.assertEqual(fresh, committed)
        sources = {layer["source"] for layer in fresh["expected"]["iterations"]}
        self.assertEqual(sources, {"frontier", "reached"})
        status, report = replay(self.folder / "fixture.json")
        self.assertEqual((status, report["matches_expected"]), (0, True))

    def test_violation_layer_and_name(self):
        config = self.folder / "Violated.cfg"
        config.write_text((FIXTURES / "ReplayTiny.cfg").read_text() + "INVARIANT NeverDone\n")
        fixture = export(self.folder / "violated.json", config)
        self.assertEqual({key: fixture["expected"][key] for key in ("verdict", "check", "depth")},
                         dict(verdict="violation", check="NeverDone", depth=3))
        status, report = replay(self.folder / "violated.json")
        self.assertEqual((status, report["verdict"], report["depth"]), (0, "violation", 3))

    def test_wrong_expectation_is_reported(self):
        document = json.loads((FIXTURES / "replay-tiny.json").read_text())
        document["expected"]["distinct"] = "8"
        document["expected"]["iterations"][2]["frontier_nodes"] += 1
        changed = self.folder / "changed.json"
        changed.write_text(json.dumps(document))
        status, report = replay(changed)
        self.assertEqual((status, report["mismatched"]), (1, ["iterations", "distinct"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exporter", default=EXPORTER)
    options, remaining = parser.parse_known_args()
    EXPORTER = options.exporter
    unittest.main(argv=[sys.argv[0], *remaining])
