#!/usr/bin/env bash
# Generate the two brand templates that deck.html builds on, next to it (git ignores them):
#
#   corporate-template.pptx, .potx   chapter 7's corporate brand: template-source.html as it is
#   heritage-template.pptx, .potx    the same layouts and placeholders, with brands/heritage.css applied
#
#   bash examples/guide/10-cookbook/branded-deck/make-template.sh
#
# template-source.html and portfolio.css are copies of chapter 7's files; ci.sh checks that they stay
# identical. Uses $PRESENTLIB, else the repository's target/debug/presentlib, else presentlib on PATH.
set -euo pipefail

dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ -n "${PRESENTLIB:-}" ]]; then
  presentlib=$PRESENTLIB
elif [[ -x "$dir/../../../../target/debug/presentlib" ]]; then
  presentlib="$dir/../../../../target/debug/presentlib"
else
  presentlib=$(command -v presentlib) || { echo "presentlib not found: build it or set PRESENTLIB" >&2; exit 2; }
fi
out="$dir/build"
mkdir -p "$out"

for brand in corporate heritage; do
  css=()
  if [[ $brand != corporate ]]; then css=(--css "$dir/brands/$brand.css"); fi
  "$presentlib" build "$dir/template-source.html" --strict ${css[@]+"${css[@]}"} \
    -o "$out/$brand-source.pptx" --svg "$out/$brand-template"
  for ext in pptx potx; do
    "$presentlib" template build "$dir/template-source.html" ${css[@]+"${css[@]}"} \
      -o "$dir/$brand-template.$ext" >/dev/null
  done
done
