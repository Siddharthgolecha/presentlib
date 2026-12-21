#!/usr/bin/env bash
# Render slide previews for the documentation from the manifests in
# scripts/docs-images/*.tsv and write them to docs/images/<output>.
#
# Usage:
#   scripts/render-docs-images.sh           render every manifest entry
#   scripts/render-docs-images.sh --check   verify every manifest output exists
#
# Environment:
#   PRESENTLIB  path to the presentlib binary (default: target/debug/presentlib,
#               then target/release/presentlib, then `presentlib` on PATH)
#   SCALE       value for `build --png-scale` (default: 1, i.e. 96 DPI;
#               a 960x540 slide yields a 960 px wide PNG)
#   BUDGET_MB   size budget used for the summary warning (default: 6)
#   MANIFEST_DIR  directory holding the *.tsv manifests (default: scripts/docs-images)
#   SCRIPT_TIMEOUT_MS  deck-script budget passed as --script-timeout-ms (default: 5000;
#               the debug build runs the longer deck scripts past the 500 ms default)
#
# See scripts/docs-images/README.md for the manifest format.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MANIFEST_DIR="${MANIFEST_DIR:-scripts/docs-images}"
IMAGE_DIR="docs/images"
SCALE="${SCALE:-1}"
BUDGET_MB="${BUDGET_MB:-6}"

MODE=render
case "${1:-}" in
  "") ;;
  --check) MODE=check ;;
  -h|--help) sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) echo "error: unknown argument '$1' (expected --check)" >&2; exit 2 ;;
esac

TAB=$'\t'
ENTRIES="$(mktemp "${TMPDIR:-/tmp}/docs-images-entries.XXXXXX")"
WORK=""
cleanup() {
  rm -f "$ENTRIES"
  if [ -n "$WORK" ]; then rm -rf "$WORK"; fi
}
trap cleanup EXIT

# --- Read manifests into "deck<TAB>slide<TAB>output<TAB>alt<TAB>flag" lines ---
shopt -s nullglob
manifests=("$MANIFEST_DIR"/*.tsv)
shopt -u nullglob
if [ "${#manifests[@]}" -eq 0 ]; then
  echo "No manifests found in $MANIFEST_DIR/*.tsv; nothing to do."
  exit 0
fi

errors=0
for m in "${manifests[@]}"; do
  lineno=0
  while IFS= read -r line || [ -n "$line" ]; do
    lineno=$((lineno + 1))
    line="${line%$'\r'}"
    case "$line" in ""|\#*) continue ;; esac
    IFS="$TAB" read -r deck slide output alt flag _rest <<<"$line"
    where="$m:$lineno"
    if [ -z "${deck:-}" ] || [ -z "${slide:-}" ] || [ -z "${output:-}" ] || [ -z "${alt:-}" ]; then
      echo "error: $where: expected 4 tab-separated columns (deck, slide, output, alt)" >&2
      errors=$((errors + 1)); continue
    fi
    case "$slide" in *[!0-9]*|0*) echo "error: $where: slide must be a 1-based integer, got '$slide'" >&2; errors=$((errors + 1)); continue ;; esac
    case "$output" in /*|*..*) echo "error: $where: output must be relative to $IMAGE_DIR/ without '..': '$output'" >&2; errors=$((errors + 1)); continue ;; esac
    case "$output" in *.png) ;; *) echo "error: $where: output must end in .png: '$output'" >&2; errors=$((errors + 1)); continue ;; esac
    case "${flag:-}" in
      ""|boxes|roundtrip) ;;
      template=/*|template=*..*|diagram-config=/*|diagram-config=*..*|css=/*|css=*..*) echo "error: $where: path must be relative to the repository root without '..': '$flag'" >&2; errors=$((errors + 1)); continue ;;
      template=?*|diagram-config=?*|css=?*) ;;
      *) echo "error: $where: unknown flag '$flag' (expected 'boxes', 'roundtrip', 'template=PATH', 'diagram-config=PATH' or 'css=PATH')" >&2; errors=$((errors + 1)); continue ;;
    esac
    printf '%s\t%s\t%s\t%s\t%s\n' "$deck" "$slide" "$output" "$alt" "${flag:-}" >>"$ENTRIES"
  done <"$m"
done
if [ "$errors" -ne 0 ]; then exit 1; fi

total_entries=$(wc -l <"$ENTRIES" | tr -d ' ')
if [ "$total_entries" -eq 0 ]; then
  echo "Manifests contain no entries; nothing to do."
  exit 0
fi

# --- Duplicate outputs ---
dups="$(cut -f3 "$ENTRIES" | sort | uniq -d)"
if [ -n "$dups" ]; then
  echo "error: output listed more than once in the manifests:" >&2
  echo "$dups" | sed 's/^/  /' >&2
  exit 1
fi

# --- --check ---
if [ "$MODE" = check ]; then
  missing=0
  while IFS="$TAB" read -r _deck _slide output _alt _flag; do
    if [ ! -f "$IMAGE_DIR/$output" ]; then
      echo "missing: $IMAGE_DIR/$output" >&2
      missing=$((missing + 1))
    fi
  done <"$ENTRIES"
  if [ "$missing" -ne 0 ]; then
    echo "error: $missing of $total_entries manifest image(s) missing; run scripts/render-docs-images.sh" >&2
    exit 1
  fi
  echo "ok: all $total_entries manifest image(s) exist under $IMAGE_DIR/"
  exit 0
fi

# --- Locate the CLI ---
if [ -n "${PRESENTLIB:-}" ]; then
  BIN="$PRESENTLIB"
elif [ -x target/debug/presentlib ]; then
  BIN=target/debug/presentlib
elif [ -x target/release/presentlib ]; then
  BIN=target/release/presentlib
elif command -v presentlib >/dev/null 2>&1; then
  BIN="$(command -v presentlib)"
else
  echo "error: presentlib binary not found; build it (cargo build -p presentlib-cli) or set PRESENTLIB" >&2
  exit 1
fi

# Optional lossless/lossy optimisation (oxipng, else pngquant, else scripts/docs-images/quantize.py
# with Pillow); skipped silently when none is available.
optimise() {
  if command -v oxipng >/dev/null 2>&1; then
    oxipng -q --strip safe "$1" >/dev/null 2>&1 || true
  elif command -v pngquant >/dev/null 2>&1; then
    pngquant --force --skip-if-larger --quality 80-100 --output "$1" "$1" >/dev/null 2>&1 || true
  elif command -v python3 >/dev/null 2>&1; then
    # A 256-colour palette when it stays faithful; skipped quietly without Pillow.
    python3 -I scripts/docs-images/quantize.py "$1" >/dev/null 2>&1 || true
  fi
}

file_size() { wc -c <"$1" | tr -d ' '; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/docs-images.XXXXXX")"

# Distinct "deck<TAB>variant" build jobs (variant: plain, boxes, roundtrip, template=PATH,
# diagram-config=PATH or css=PATH).
jobs_file="$WORK/jobs"
awk -F'\t' '{ print $1 "\t" ($5 == "" ? "plain" : $5) }' "$ENTRIES" | sort -u >"$jobs_file"

# Build every job; each result directory is $WORK/<n>/png.
n=0
: >"$WORK/index"
while IFS="$TAB" read -r deck variant; do
  n=$((n + 1))
  if [ ! -f "$deck" ]; then
    echo "error: deck not found: $deck" >&2
    exit 1
  fi
  dir="$WORK/$n"
  mkdir -p "$dir"
  args=(--script-timeout-ms "${SCRIPT_TIMEOUT_MS:-5000}" build "$deck" --strict -o "$dir/x.pptx" --png "$dir/png" --png-scale "$SCALE")
  case "$variant" in
    boxes) args+=(--show-boxes) ;;
    template=*)
      template="${variant#template=}"
      if [ ! -f "$template" ]; then
        echo "error: template not found for $deck: $template (generate it first)" >&2
        exit 1
      fi
      args+=(--template "$template") ;;
    diagram-config=*)
      config="${variant#diagram-config=}"
      if [ ! -f "$config" ]; then
        echo "error: diagram config not found for $deck: $config" >&2
        exit 1
      fi
      args+=(--diagram-config "$config") ;;
    css=*)
      css="${variant#css=}"
      if [ ! -f "$css" ]; then
        echo "error: stylesheet not found for $deck: $css" >&2
        exit 1
      fi
      args+=(--css "$css") ;;
  esac
  echo "building $deck ($variant, scale $SCALE)"
  if ! "$BIN" "${args[@]}" >"$dir/log" 2>&1; then
    echo "error: strict build failed for $deck" >&2
    sed 's/^/  | /' "$dir/log" >&2
    exit 1
  fi
  if [ "$variant" = roundtrip ]; then
    # Preview the deck as decompile gives it back: decompile the built file, then rebuild that.
    rm -rf "$dir/png"
    if ! "$BIN" decompile "$dir/x.pptx" -o "$dir/decompiled" >>"$dir/log" 2>&1 ||
       ! "$BIN" build "$dir/decompiled/deck.html" --strict -o "$dir/rebuilt.pptx" --png "$dir/png" --png-scale "$SCALE" >>"$dir/log" 2>&1; then
      echo "error: round trip failed for $deck" >&2
      sed 's/^/  | /' "$dir/log" >&2
      exit 1
    fi
    rm -f "$dir/rebuilt.pptx"
  fi
  rm -f "$dir/x.pptx"
  printf '%s\t%s\t%s\n' "$deck" "$variant" "$dir/png" >>"$WORK/index"
done <"$jobs_file"

# Copy the requested slides.
total_bytes=0
count=0
while IFS="$TAB" read -r deck slide output _alt flag; do
  variant="${flag:-plain}"
  png_dir="$(awk -F'\t' -v d="$deck" -v v="$variant" '$1 == d && $2 == v { print $3; exit }' "$WORK/index")"
  src="$png_dir/slide-$slide.png"
  if [ ! -f "$src" ]; then
    echo "error: $deck has no slide $slide (no $(basename "$src") produced)" >&2
    exit 1
  fi
  dest="$IMAGE_DIR/$output"
  mkdir -p "$(dirname "$dest")"
  cp "$src" "$dest"
  optimise "$dest"
  size="$(file_size "$dest")"
  total_bytes=$((total_bytes + size))
  count=$((count + 1))
  printf '  %7d B  %s\n' "$size" "$dest"
done <"$ENTRIES"

# --- Summary ---
budget_bytes=$((BUDGET_MB * 1024 * 1024))
awk -v n="$count" -v b="$total_bytes" 'BEGIN { printf "rendered %d image(s), %.2f MB total\n", n, b / 1048576 }'
if [ "$total_bytes" -gt "$budget_bytes" ]; then
  awk -v b="$total_bytes" -v m="$BUDGET_MB" 'BEGIN { printf "warning: total image size %.2f MB exceeds the %d MB budget; lower SCALE or drop images\n", b / 1048576, m }' >&2
fi
