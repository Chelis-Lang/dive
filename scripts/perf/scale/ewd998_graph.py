#!/usr/bin/env python3
"""Compare the native ring relation with the complete two-node TLC graph."""

import argparse
import json
from pathlib import Path

from ewd998_native import run_ring


def compare(path):
    return run_ring("--graph", path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dot", type=Path)
    print(json.dumps(compare(parser.parse_args().dot)))
