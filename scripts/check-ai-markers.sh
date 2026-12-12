#!/bin/sh
# Thin entry point for the CI job `No AI authorship markers` until
# .github/workflows/ci.yml calls tools/bin/ai-markers directly. Checks the
# pinned binary against its sha256, then runs it with the same arguments
# (message <file> | range <base> <head> | all <head>).
set -eu
bin="$(cd "$(dirname "$0")/../tools/bin" && pwd)"
(cd "$bin" && sha256sum --quiet -c ai-markers.sha256)
exec "$bin/ai-markers" "$@"
