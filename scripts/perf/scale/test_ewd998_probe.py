"""Check the five-node fair token path that leaves the graph constraint."""
from ewd998_native import run_ring


def main():
    row = run_ring("--directed-probe")
    if row != {"nodes": 5, "states": 1, "steps_to_detection": 9}:
        raise SystemExit(f"unexpected directed probe result: {row}")


if __name__ == "__main__":
    main()
