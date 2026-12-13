#!/usr/bin/env bash
# Rebuild the docs of an old release tag with the CURRENT Sphinx/Shibuya theme.
#
# v0.1.0 and v0.2.0 were published with mdBook. Their page text is kept as it was
# at the tag, but the site is rendered with today's docs-assets/ (conf.py, static
# files, Shibuya theme, version selector). Everything that mdBook needed and
# Sphinx does not is fixed in a staging copy only; the tag and the working tree
# are never modified.
#
# Usage: scripts/build-legacy-docs.sh <tag> <output-dir> [<docs-source-ref>]
#   <tag>              release tag whose docs/ is exported, for example v0.2.0
#   <output-dir>       directory that receives the built HTML; it is replaced
#   <docs-source-ref>  optional git ref that supplies docs/ instead of <tag>
#                      (default: <tag>). Links to source files still point at <tag>.
#
# Environment:
#   REPO_SLUG   GitHub "owner/name" used for source links (default Siddharthgolecha/presentlib)
#   SPHINX_BUILD  sphinx-build executable (default: sphinx-build)
#
# What the script does:
#   1. git archive <tag> docs CHANGELOG.md into a temporary directory.
#   2. Generates docs/index.md (include of README.md plus a hidden toctree per
#      "# Heading" in the tag's SUMMARY.md) and removes SUMMARY.md.
#   3. Runs a copy of scripts/rewrite-docs-links.sh against that tree, so repo
#      paths such as ../crates/... become GitHub links pinned to <tag>. The copy
#      also puts the tag's CHANGELOG.md at changelog.md, which replaces the
#      mdBook-only `{{#include ../CHANGELOG.md}}` stub.
#   4. Runs sphinx-build -W --keep-going with docs-assets/ as the config.
#
# The Rust API reference (api/) is not built here, because that needs cargo. The
# old sites did publish it (v0.1.0/api/ and v0.2.0/api/, both rustdoc output from
# `cargo doc --workspace --no-deps --locked`), and the pages link to it with
# relative api/... URLs. To keep those links working, build it from the tag in a
# throw-away worktree and copy it next to the HTML before publishing:
#
#   git worktree add /tmp/legacy-src <tag>
#   (cd /tmp/legacy-src && PYO3_PYTHON=python3.12 RUSTDOCFLAGS='-D warnings' \
#       cargo doc --workspace --no-deps --locked)
#   cp -R /tmp/legacy-src/target/doc <output-dir>/api
#   git worktree remove --force /tmp/legacy-src
#
# Then publish with scripts/publish-docs.sh, using the parent of the version
# directory as <build-dir> (for example `site/` for site/<tag>/).

set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
  echo "usage: $0 <tag> <output-dir> [<docs-source-ref>]" >&2
  exit 2
fi

tag=$1
out=$2
docs_ref=${3:-$tag}
slug=${REPO_SLUG:-Siddharthgolecha/presentlib}
sphinx=${SPHINX_BUILD:-sphinx-build}

if ! printf '%s' "$tag" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
  echo "error: '$tag' is not vMAJOR.MINOR.PATCH[-pre]" >&2
  exit 2
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/.." && pwd)

git -C "$repo" rev-parse --verify --quiet "$docs_ref^{commit}" >/dev/null || {
  echo "error: ref '$docs_ref' not found" >&2
  exit 2
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The rewrite script reads docs/ and CHANGELOG.md relative to its own location,
# so run a copy of it from a tree that holds the tag's content.
root="$work/root"
mkdir -p "$root/scripts"
cp "$here/rewrite-docs-links.sh" "$root/scripts/"
git -C "$repo" archive "$docs_ref" docs | tar -x -C "$root"
# CHANGELOG.md does not exist in every tag (v0.1.0 has none).
git -C "$repo" archive "$docs_ref" CHANGELOG.md 2>/dev/null | tar -x -C "$root" 2>/dev/null || true

docs="$root/docs"
summary="$docs/SUMMARY.md"
[ -f "$summary" ] || { echo "error: $docs_ref has no docs/SUMMARY.md" >&2; exit 1; }

# index.md: the overview page followed by one hidden toctree per SUMMARY.md part.
{
  printf '```{include} README.md\n```\n'
  awk '
    function close_block() { if (open) { print "```"; open = 0 } }
    /^# / {
      close_block()
      caption = substr($0, 3)
      if (caption == "Summary") next
      printf "\n```{toctree}\n:hidden:\n:caption: %s\n\n", caption
      open = 1
      next
    }
    /^[-*] \[/ && open {
      if (match($0, /\]\([^)]*\)/)) {
        target = substr($0, RSTART + 2, RLENGTH - 3)
        sub(/\.md$/, "", target)
        print target
      }
    }
    END { close_block() }
  ' "$summary"
} > "$docs/index.md"
rm -f "$summary"

# mdBook-only: docs/changelog.md is `{{#include ../CHANGELOG.md}}`. The rewrite
# script replaces it with the real file; without a CHANGELOG.md the stub must go.
if [ -f "$docs/changelog.md" ] && [ ! -f "$root/CHANGELOG.md" ]; then
  rm -f "$docs/changelog.md"
  sed -i.bak -E '/^changelog$/d' "$docs/index.md" && rm -f "$docs/index.md.bak"
fi

src="$work/src"
"$root/scripts/rewrite-docs-links.sh" "$slug" "$tag" "$src"

rm -rf "$out"
mkdir -p "$out"
"$sphinx" -q -b html -W --keep-going -c "$repo/docs-assets" "$src" "$out"
echo "built $tag docs in $out"
