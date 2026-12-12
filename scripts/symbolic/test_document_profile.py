#!/usr/bin/env python3
"""The profile of a run: DIVE_COMPAT by dive check's rule, and the bound document's required profile."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))

from engine import SourceModel, Unsupported  # noqa: E402
from worker_process import profile  # noqa: E402

MODULE = "---- MODULE Flag ----\nVARIABLE on\nTypeOK == on \\in {0, 1}\nInit == on = 0\nNext == on' = IF on = 0 THEN 1 ELSE 0\n====\n"
CFG = "INIT Init\nNEXT Next\nINVARIANT TypeOK\n"


def environment_rule():
    saved = os.environ.get("DIVE_COMPAT")
    try:
        for value, expected in [(None, "dive"), ("", "dive"), ("dive", "dive"), ("tlc", "tlc")]:
            os.environ.pop("DIVE_COMPAT", None)
            if value is not None:
                os.environ["DIVE_COMPAT"] = value
            assert profile() == expected, (value, expected)
        for value in ["TLC", "none", "1"]:
            os.environ["DIVE_COMPAT"] = value
            try:
                profile()
            except ValueError as error:
                assert str(error) == f"DIVE_COMPAT expects `tlc` or `dive`, not `{value}`", error
            else:
                raise AssertionError(value)
    finally:
        os.environ.pop("DIVE_COMPAT", None)
        if saved is not None:
            os.environ["DIVE_COMPAT"] = saved


def document_profile(exporter):
    with TemporaryDirectory() as temp:
        folder = Path(temp)
        (folder / "Flag.tla").write_text(MODULE)
        (folder / "Flag.cfg").write_text(CFG)
        environment = {key: value for key, value in os.environ.items() if key != "DIVE_COMPAT"}
        exported = subprocess.run([exporter, folder / "Flag.tla", folder / "Flag.cfg"], capture_output=True,
                                  text=True, check=True, env=environment)
    doc = json.loads(exported.stdout)
    assert doc["profile"] == "dive", doc["profile"]
    SourceModel(doc, "TypeOK")
    for edit in [lambda d: d.pop("profile"), lambda d: d.update(profile="TLC"), lambda d: d.update(profile=None)]:
        edited = json.loads(exported.stdout)
        edit(edited)
        try:
            SourceModel(edited, "TypeOK")
        except Unsupported as error:
            assert str(error) == "incompatible bound IR exporter", error
        else:
            raise AssertionError(edited.get("profile"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exporter", type=Path, required=True)
    exporter = parser.parse_args().exporter.resolve()
    environment_rule()
    document_profile(exporter)
    print("document profile: ok")


if __name__ == "__main__":
    main()
