#!/usr/bin/env bash
# Copy docs/ to an output directory and rewrite repo-relative links to GitHub URLs.
#
# The markdown under docs/ links to source files with paths such as
#   ../crates/presentlib-style/src/lib.rs:244
#   ../examples/smartart_gallery.html
#   ../examples
# Those work on GitHub and in editors, but not in the published book. This
# script rewrites them in the copy only; docs/ itself is never modified.
#
# (<top> is crates, examples, test-support, playground or scripts.)
#   ../<path>.<ext>:LINE  ->  https://github.com/<slug>/blob/<ref>/<path>.<ext>#L<LINE>
#   ../<path>.<ext>       ->  https://github.com/<slug>/blob/<ref>/<path>.<ext>
#   ../<dir>              ->  https://github.com/<slug>/tree/<ref>/<dir>
#
# Usage: scripts/rewrite-docs-links.sh <repo-slug> <ref> <output-dir>
#   <repo-slug>   GitHub "owner/name", for example from ${{ github.repository }}
#   <ref>         commit SHA or tag the links should point at
#   <output-dir>  directory to create; it is removed first if it exists
#
# Works with GNU sed and BSD sed (macOS): only `sed -E` and stdout redirection.

set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <repo-slug> <ref> <output-dir>" >&2
  exit 2
fi

slug=$1
ref=$2
out=$3

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
docs_dir=$(cd "$script_dir/../docs" && pwd)

# Refuse to delete anything that contains or sits inside the docs directory.
mkdir -p "$out"
out=$(cd "$out" && pwd)
case "$docs_dir/" in
  "$out"/*) echo "error: output dir must not contain docs/" >&2; exit 2 ;;
esac
case "$out/" in
  "$docs_dir"/*) echo "error: output dir must not be inside docs/" >&2; exit 2 ;;
esac

rm -rf "$out"
mkdir -p "$out"
cp -R "$docs_dir"/. "$out"/
if [ -f "$script_dir/../CHANGELOG.md" ]; then
  cp "$script_dir/../CHANGELOG.md" "$out/changelog.md"
fi

base="https://github.com/$slug"
# '@' is the sed delimiter below; escape it and the replacement specials.
esc_base=$(printf '%s' "$base" | sed -e 's/[&@\\]/\\&/g')
esc_ref=$(printf '%s' "$ref" | sed -e 's/[&@\\]/\\&/g')

if [ -f "$out/changelog.md" ]; then
  adjusted=$(mktemp)
  sed -E -e 's@\]\(docs/@](@g' -e 's@\]\(examples/@](../examples/@g' \
    "$out/changelog.md" > "$adjusted"
  cat "$adjusted" > "$out/changelog.md"
  rm -f "$adjusted"
fi

# Pages in subdirectories (docs/guide/) reach the repo root with ../../, so one
# or more leading ../ are accepted. The path itself is capture group 2.
rewrite() {
  local file=$1 tmp
  tmp=$(mktemp)
  sed -E \
    -e "s@\]\((\.\./)+((crates|examples|test-support|playground|scripts)/[^):]*):([0-9]+)\)@](${esc_base}/blob/${esc_ref}/\2#L\4)@g" \
    -e "s@\]\((\.\./)+((crates|examples|test-support|playground|scripts)/[^)]*\.[^)/]*)\)@](${esc_base}/blob/${esc_ref}/\2)@g" \
    -e "s@\]\((\.\./)+((crates|examples|test-support)[^)]*|(playground|scripts)(/[^)]*)?)\)@](${esc_base}/tree/${esc_ref}/\2)@g" \
    "$file" > "$tmp"
  cat "$tmp" > "$file"
  rm -f "$tmp"
}

while IFS= read -r -d '' f; do
  rewrite "$f"
done < <(find "$out" -type f -name '*.md' -print0)

# Guide chapters use ../ for valid links to parent pages. Look for repository
# paths that should have been rewritten.
if leftover=$(grep -rnE '\]\((\.\./)+(crates|examples|test-support|playground|scripts)(/|\))' "$out" --include='*.md'); then
  echo "warning: links that still point outside docs/:" >&2
  echo "$leftover" >&2
fi
