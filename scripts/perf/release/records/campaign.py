"""The campaign constants the record builders share.

DIVE_CAMPAIGN names a campaign file (scripts/perf/release/campaign-<version>.toml,
or a path). Every builder reads its constants from that file, so one release's
records are rebuilt by naming its file and the next release fills in a new one.
An empty string in the file means "not known yet": reading it stops the build
with the key's name rather than writing a record with a blank field.
"""
import os
import sys
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
RELEASE = os.path.dirname(HERE)


def path():
    name = os.environ.get("DIVE_CAMPAIGN")
    if not name:
        sys.exit("set DIVE_CAMPAIGN to a campaign file, for example "
                 "DIVE_CAMPAIGN=0.3 (scripts/perf/release/campaign-0.3.toml) or a path")
    if os.path.exists(name):
        return name
    named = os.path.join(RELEASE, f"campaign-{name}.toml")
    if os.path.exists(named):
        return named
    sys.exit(f"DIVE_CAMPAIGN={name}: no such file, and no {named}")


class Campaign:
    def __init__(self, data, where):
        self.data, self.where = data, where

    def get(self, dotted):
        """The value at a dotted key; stops if it is missing or still empty."""
        node = self.data
        for part in dotted.split("."):
            if not isinstance(node, dict) or part not in node:
                sys.exit(f"{self.where}: {dotted} is missing")
            node = node[part]
        unset = [dotted] if node in ("", []) else []
        if isinstance(node, dict):
            unset = [f"{dotted}.{k}" for k, v in node.items() if v in ("", [])]
        if unset:
            sys.exit(f"{self.where}: {', '.join(unset)} not set yet")
        return node

    def text(self, dotted, **values):
        """A string (or list of strings) with {source} and other fields filled in."""
        fields = {"source": self.data.get("source", ""), "date": self.data.get("date", ""), **values}
        value = self.get(dotted)
        if isinstance(value, list):
            return [v.format(**fields) for v in value]
        return value.format(**fields)

    def raw_location(self, archive):
        return f"{self.get('raw.bucket')}, prefix {self.get('raw.prefix')}{archive}"


def load(where=None):
    where = where or path()
    with open(where, "rb") as f:
        return Campaign(tomllib.load(f), where)
