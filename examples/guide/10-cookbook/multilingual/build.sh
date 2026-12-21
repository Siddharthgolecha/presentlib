#!/usr/bin/env bash
# Build the English, French and Arabic editions into build/, with PNG previews, and check each one.
#
#   ./build.sh                      uses presentlib from PATH
#   PRESENTLIB=path/to/presentlib ./build.sh
#
# Writes build/deck-en.pptx, build/deck-fr.pptx, build/deck-ar.pptx and build/png-<code>/slide-N.png.
# Each edition must pass lint --strict --accessibility --typography, a strict build and verify --native,
# and must embed its fonts. SCRIPT_TIMEOUT_MS raises the deck-script budget on slow machines.
set -euo pipefail

# A relative PRESENTLIB path is relative to where the script was started, so resolve it first.
bin=${PRESENTLIB:-presentlib}
if [[ $bin == */* ]]; then bin="$(cd "$(dirname "$bin")" && pwd)/$(basename "$bin")"; fi
cd "$(dirname "${BASH_SOURCE[0]}")"

pl() {
  if [[ -n "${SCRIPT_TIMEOUT_MS:-}" ]]; then "$bin" --script-timeout-ms "$SCRIPT_TIMEOUT_MS" "$@"; else "$bin" "$@"; fi
}

# deck.html is the English edition; deck-fr.html and deck-ar.html set the locale and include it.
editions=("en deck.html" "fr deck-fr.html" "ar deck-ar.html")

rm -rf build
mkdir -p build
for edition in "${editions[@]}"; do
  read -r code deck <<<"$edition"
  echo "==> $code ($deck)"
  pl lint "$deck" --strict --accessibility --typography
  pl build "$deck" --strict -o "build/deck-$code.pptx" --png "build/png-$code"
  pl verify --native "$deck"

  # Every edition embeds Noto Sans; the Arabic one also embeds Noto Sans Arabic.
  fonts=$(unzip -p "build/deck-$code.pptx" ppt/presentation.xml | grep -o '<p:font typeface="[^"]*"' | sort -u)
  want=("Noto Sans")
  if [[ $code == ar ]]; then want+=("Noto Sans Arabic"); fi
  for family in "${want[@]}"; do
    if ! grep -qx "<p:font typeface=\"$family\"" <<<"$fonts"; then
      echo "error: build/deck-$code.pptx does not embed $family" >&2
      exit 1
    fi
  done
done
echo "ok: built and checked ${#editions[@]} editions in build/"
