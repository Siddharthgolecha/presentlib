#!/usr/bin/env bash
# Build every chapter 7 example. Outputs go to build/ (ignored by git), except the two template
# files, which sit next to the decks that use them (also ignored by git).
#
#   bash examples/guide/07-templates-and-reuse/build.sh
#
# Uses $PRESENTLIB, else the repository's target/debug/presentlib, else presentlib on PATH.
set -euo pipefail

dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ -n "${PRESENTLIB:-}" ]]; then
  presentlib=$PRESENTLIB
elif [[ -x "$dir/../../../target/debug/presentlib" ]]; then
  presentlib="$dir/../../../target/debug/presentlib"
else
  presentlib=$(command -v presentlib) || { echo "presentlib not found: build it or set PRESENTLIB" >&2; exit 2; }
fi
out="$dir/build"
rm -rf "$out"
mkdir -p "$out"
check() { "$presentlib" lint "$1" --strict --accessibility --typography; }

echo "==> 1. Template: write the layouts, their placeholders and the sample slide as .pptx and .potx"
check "$dir/template-source.html"
"$presentlib" build "$dir/template-source.html" --strict -o "$out/template-source.pptx" --svg "$out/template"
"$presentlib" template build "$dir/template-source.html" -o "$dir/corporate-template.pptx"
"$presentlib" template build "$dir/template-source.html" -o "$dir/corporate-template.potx"
# This script is the template's owner: it approves the definitions slide that deck.html reuses, in
# template-policy.json, for the slide as just generated. A slide whose content changed is otherwise
# refused.
(cd "$dir" && "$presentlib" template approve-slide corporate-template.pptx 1 \
  --purpose "The delivery confidence rating definitions, in the approved wording" >/dev/null)

echo "==> 2. Deck on the template, with the approved slide reused from it"
check "$dir/deck.html"
"$presentlib" build "$dir/deck.html" --strict -o "$out/deck.pptx" --svg "$out/deck"
"$presentlib" build "$dir/deck.html" --strict --template "$dir/corporate-template.potx" -o "$out/deck-from-potx.pptx"

echo "==> 3. Deck with an HTML layout and no template"
check "$dir/layouts.html"
"$presentlib" build "$dir/layouts.html" --strict -o "$out/layouts.pptx" --svg "$out/layouts"

echo "==> 4. A layout and a template in one deck must fail"
if conflict=$("$presentlib" lint "$dir/conflict-demo.html" --strict 2>&1); then
  echo "conflict-demo.html passed lint, but it must fail" >&2
  exit 1
fi
if [[ "$conflict" != *"HTML layout 'portfolio-page' cannot be used with a corporate template"* ]]; then
  echo "conflict-demo.html failed for another reason:" >&2
  echo "$conflict" >&2
  exit 1
fi
echo "conflict-demo.html fails as intended: HTML layout 'portfolio-page' cannot be used with a corporate template"

echo "==> 5. Round trip: decompile a built deck, rebuild it and compare the native features"
"$presentlib" decompile "$out/layouts.pptx" -o "$out/decompiled" --verify-roundtrip \
  --report "$out/decompile-report.json"
# The decompiled deck copies layouts.pptx as it is, so it is not checked against its own layouts.
"$presentlib" build "$out/decompiled/deck.html" --strict --no-template-fidelity -o "$out/rebuilt.pptx"
"$presentlib" verify --native "$out/decompiled/deck.html" -o "$out/verify"

echo "==> Done. Outputs are in $out"
