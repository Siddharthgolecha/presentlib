#!/usr/bin/env bash
# CI check for the London ridership report: rebuild it from the committed data.
# Usage: PRESENTLIB=/path/to/presentlib ./ci.sh   (defaults to `presentlib` on PATH)
#
# The data is not fetched here, so the check runs offline. To refresh it, run
# `python3 -I data/fetch_data.py`, then this script, read every headline again, and commit
# data/journeys.csv with any wording changes.
set -euo pipefail

PRESENTLIB="${PRESENTLIB:-presentlib}"
if [[ "$PRESENTLIB" == */* ]]; then
  # a path relative to the caller's directory still works after the cd below
  PRESENTLIB="$(cd "$(dirname "$PRESENTLIB")" && pwd)/$(basename "$PRESENTLIB")"
fi
cd "$(dirname "$0")"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT

# Deck scripts run under a 500 ms budget by default. Debug builds and CI runners are several times
# slower than a release build, so allow more here; set SCRIPT_TIMEOUT_MS=500 to test the default.
budget=(--script-timeout-ms "${SCRIPT_TIMEOUT_MS:-5000}")

# The refresh script must at least parse, even though CI never runs it.
python3 -I -c 'import ast, sys; ast.parse(open(sys.argv[1]).read(), sys.argv[1])' data/fetch_data.py

# ridership.js stops the build if data/journeys.csv does not reconcile.
"$PRESENTLIB" "${budget[@]}" lint deck.html --strict --accessibility --typography
"$PRESENTLIB" "${budget[@]}" build deck.html --strict -o "$OUT/report.pptx"
# check the package and compare a decompile and rebuild (no LibreOffice needed)
"$PRESENTLIB" "${budget[@]}" verify --native deck.html -o "$OUT/verify"

echo "ci: the ridership report rebuilds from data/journeys.csv"
