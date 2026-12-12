#!/usr/bin/env bash
# CI check for the chapter 9 decks.
# Usage: PRESENTLIB=/path/to/presentlib ./ci.sh   (defaults to `presentlib` on PATH)
set -euo pipefail

PRESENTLIB="${PRESENTLIB:-presentlib}"
cd "$(dirname "$0")"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT

# Decks that must stay clean. Add yours here.
for deck in fixed.html accessibility.html; do
  "$PRESENTLIB" lint "$deck" --strict --accessibility   # fail on layout or accessibility warnings
  "$PRESENTLIB" build "$deck" --strict -o "$OUT/${deck%.html}.pptx" --svg "$OUT/${deck%.html}-svg"
done

# The intentionally broken deck must keep failing, which proves the check still works.
if "$PRESENTLIB" lint broken.html --strict >/dev/null 2>&1; then
  echo "error: broken.html passed strict lint, so the CI check is not catching problems" >&2
  exit 1
fi
# A failed strict build must write nothing.
if "$PRESENTLIB" build broken.html --strict -o "$OUT/broken.pptx" >/dev/null 2>&1 || [ -e "$OUT/broken.pptx" ]; then
  echo "error: strict build of broken.html did not fail cleanly" >&2
  exit 1
fi

echo "ci: all checks passed"
