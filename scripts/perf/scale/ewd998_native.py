"""Launch the checkout's native EWD998 ring example."""

import json
import os
from pathlib import Path
import subprocess


def run_ring(*args):
    example = os.environ.get("Y2_EWD998_RING") or (
        Path(__file__).resolve().parents[3] / "target/release/examples/ewd998_ring"
    )
    return json.loads(subprocess.check_output([example, *args]))
