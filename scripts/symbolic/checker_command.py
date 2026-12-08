"""The checker command line that the differential tests spawn."""

import os
from pathlib import Path
import shlex
import sys


def checker():
    """Return the argv prefix of the checker under test.

    The default is the Python worker's entry point. DIVE_SYMBOLIC_CHECKER names
    another implementation that accepts the same arguments and prints the same
    JSON rows; run-differential.sh sets it from --checker.
    """
    override = os.environ.get("DIVE_SYMBOLIC_CHECKER")
    if override:
        return shlex.split(override)
    return [sys.executable, str(Path(__file__).with_name("check.py"))]
