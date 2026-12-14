#!/usr/bin/env bash
# Publish the built playground (Vite dist) to playground/ on the gh-pages branch.
#
# Usage: scripts/publish-playground.sh <build-dir> <remote-url> [commit-message]
#   <build-dir>   the built playground itself: playground/dist (contains index.html)
#   <remote-url>  git remote to push to (may embed credentials)
#
# Only playground/ is replaced; every other path on gh-pages (all docs versions,
# the landing page, the manifest) is kept. scripts/update-versions.py then runs
# WITHOUT a version so the landing page, the manifest and the header of every
# Sphinx version pick up the playground link. update-versions.py renders that
# link only because playground/index.html now exists, which is why the build is
# validated first: an incomplete build is never published and never linked.
#
# gh-pages stays a single commit (amend + --force-with-lease + retry from the
# newest remote), implemented in scripts/publish-lib.sh and shared with
# scripts/publish-docs.sh. A docs publication and a playground publication that
# race therefore serialise on the push: the loser starts over from the winner's
# tree and re-applies only its own path.
#
# Environment (optional):
#   PLAYGROUND_SOURCE   commit the build came from, recorded in playground/publication.json

set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
  echo "usage: $0 <build-dir> <remote-url> [commit-message]" >&2
  exit 2
fi

if [ ! -d "$1" ]; then
  echo "error: $1 is not a directory" >&2
  exit 2
fi
build=$(cd "$1" && pwd)
remote=$2
message=${3:-"playground: publish"}
source_ref=${PLAYGROUND_SOURCE:-${GITHUB_SHA:-unknown}}

# Required build artifacts: the page, the compiler and the build metadata.
if [ ! -f "$build/index.html" ]; then
  echo "error: $build/index.html is missing (is this the Vite dist directory?)" >&2
  exit 2
fi
if [ -z "$(find "$build" -type f -name '*.wasm' -print -quit)" ]; then
  echo "error: no .wasm file under $build; run scripts/build-wasm.sh before building the playground" >&2
  exit 2
fi
if [ ! -f "$build/build-info.json" ]; then
  echo "error: $build/build-info.json is missing (written by scripts/build-wasm.sh)" >&2
  exit 2
fi
# Test-only hooks (`debug-hooks`, which adds Compiler.debugTrap()) must never reach users. The release
# variant is built with PLAYGROUND_DEBUG_HOOKS=0 and records an empty feature list.
if ! python3 - "$build/build-info.json" <<'PY'
import json, sys
features = json.load(open(sys.argv[1])).get("features")
if features != []:
    sys.exit(f"error: build-info.json lists compiler features {features!r}; only a release build (features: []) may be published")
PY
then
  exit 2
fi
# The site is served from a sub-path, so every URL must be relative.
if grep -Eq '(src|href)="/[^/]' "$build/index.html"; then
  echo "error: $build/index.html uses root-absolute URLs; build with base './'" >&2
  exit 2
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=scripts/publish-lib.sh
. "$here/publish-lib.sh"

apply_playground() {
  rm -rf "${SITE:?}/playground"
  mkdir -p "$SITE/playground"
  cp -R "$build"/. "$SITE/playground/"
  python3 - "$SITE/playground/publication.json" "$source_ref" <<'PY'
import json, sys
with open(sys.argv[1], "w", encoding="utf-8") as fh:
    json.dump({"channel": "dev", "source": sys.argv[2]}, fh, indent=2)
    fh.write("\n")
PY
  python3 "$here/update-versions.py" "$SITE"
}

gh_pages_publish "$remote" "$message" playground apply_playground
