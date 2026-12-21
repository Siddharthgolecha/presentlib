#!/usr/bin/env bash
# Re-brand without touching the content: build deck.html against both brand templates and check both.
#
#   bash examples/guide/10-cookbook/branded-deck/ci.sh
#
# For each brand it runs strict lint (with --accessibility and --typography), a strict build with
# --template and native verification, then checks that the two decks carry the same slides and text
# under different themes. Outputs go to build/ (ignored by git). Uses $PRESENTLIB, else the
# repository's target/debug/presentlib, else presentlib on PATH. Needs python3. Set SCRIPT_TIMEOUT_MS
# to raise the 500 ms deck-script budget on a slow machine or a debug build.
set -euo pipefail

dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ -n "${PRESENTLIB:-}" ]]; then
  presentlib=$PRESENTLIB
elif [[ -x "$dir/../../../../target/debug/presentlib" ]]; then
  presentlib="$dir/../../../../target/debug/presentlib"
else
  presentlib=$(command -v presentlib) || { echo "presentlib not found: build it or set PRESENTLIB" >&2; exit 2; }
fi
export PRESENTLIB=$presentlib
budget=()
if [[ -n "${SCRIPT_TIMEOUT_MS:-}" ]]; then budget=(--script-timeout-ms "$SCRIPT_TIMEOUT_MS"); fi
out="$dir/build"
rm -rf "$out"
mkdir -p "$out"

echo "==> 1. The template files are chapter 7's, copied so that this folder builds on its own"
ch7="$dir/../../07-templates-and-reuse"
if [[ -d "$ch7" ]]; then
  for f in template-source.html make-template.py portfolio.css data/gmpp-2026.csv data/report-2026.json tools/derive-gmpp.py; do
    cmp -s "$dir/$f" "$ch7/$f" || { echo "$f differs from chapter 7's $f: copy it again" >&2; exit 1; }
  done
  echo "the six shared files match chapter 7"
else
  echo "chapter 7 is not next to this folder; skipping the copy check"
fi

echo "==> 2. Generate both brand templates"
bash "$dir/make-template.sh"

for brand in corporate heritage; do
  template="$dir/$brand-template.potx"
  echo "==> 3. Content deck on the $brand brand"
  "$presentlib" ${budget[@]+"${budget[@]}"} lint "$dir/deck.html" --strict --accessibility --typography --template "$template"
  "$presentlib" ${budget[@]+"${budget[@]}"} build "$dir/deck.html" --strict --template "$template" -o "$out/deck-$brand.pptx" --png "$out/$brand"
  "$presentlib" ${budget[@]+"${budget[@]}"} verify --native "$dir/deck.html" --template "$template" -o "$out/verify-$brand"
done

echo "==> 4. Same slides and text, different theme colours and fonts"
python3 -I - "$out/deck-corporate.pptx" "$out/deck-heritage.pptx" <<'EOF'
import re
import sys
import zipfile

decks = [zipfile.ZipFile(path) for path in sys.argv[1:]]
slides = [sorted(n for n in d.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)) for d in decks]
if slides[0] != slides[1]:
    sys.exit("the two builds have different slides")
for name in slides[0]:
    text = [re.findall(r"<a:t>([^<]*)</a:t>", d.read(name).decode("utf-8")) for d in decks]
    if text[0] != text[1]:
        sys.exit(f"{name}: the text differs between the brands")


def theme(deck):
    xml = "".join(deck.read(n).decode("utf-8") for n in deck.namelist() if re.fullmatch(r"ppt/theme/theme\d+\.xml", n))
    accent = re.search(r"<a:accent1><a:srgbClr val=\"(\w+)\"", xml).group(1)
    fonts = re.findall(r"<a:(?:major|minor)Font><a:latin typeface=\"([^\"]*)\"", xml)
    return accent, fonts


(a_accent, a_fonts), (b_accent, b_fonts) = (theme(d) for d in decks)
if a_accent == b_accent or a_fonts == b_fonts:
    sys.exit("the two builds share a theme")
print(f"{len(slides[0])} slides with the same text; accent1 {a_accent} and {b_accent}; "
      f"fonts {' / '.join(a_fonts)} and {' / '.join(b_fonts)}")
EOF

echo "==> Done. Outputs are in $out"
