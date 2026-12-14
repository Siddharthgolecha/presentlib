#!/usr/bin/env bash
# Publish one built docs version to the gh-pages branch, keeping all others.
#
# Usage: scripts/publish-docs.sh <build-dir> <version> <remote-url> [commit-message]
#   <build-dir>   directory that contains the built <version>/ folder
#   <version>     "dev" or a release tag such as v0.1.0
#   <remote-url>  git remote to push to (may embed credentials)
#
# Only <version>/ technical content is replaced. scripts/update-versions.py
# refreshes the landing page, manifest and branding across all Sphinx versions. gh-pages is kept as a single commit
# (the new state amends the previous one) so rebuilding dev does not pile up
# megabytes of rustdoc in history. Racing publishers are handled by
# --force-with-lease plus a retry loop, which starts again from the new remote.
#
# The playground lives in playground/ on the same branch and is owned by
# scripts/publish-playground.sh. This script never touches playground/ (a docs
# version can never be named "playground": update-versions.py rejects it), and
# update-versions.py only reads playground/index.html to decide whether the
# landing page may link to it. Both publishers share scripts/publish-lib.sh, so
# when they race, the loser repeats its own change on top of the winner's tree.

set -euo pipefail

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
  echo "usage: $0 <build-dir> <version> <remote-url> [commit-message]" >&2
  exit 2
fi

build=$(cd "$1" && pwd)
version=$2
remote=$3
message=${4:-"docs: publish $version"}

if ! [[ "$version" =~ ^dev$|^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "error: invalid version '$version' (expected 'dev' or vMAJOR.MINOR.PATCH[-pre])" >&2
  exit 2
fi
if [ "$version" = playground ]; then
  echo "error: 'playground' is reserved for scripts/publish-playground.sh" >&2
  exit 2
fi
if [ ! -d "$build/$version" ]; then
  echo "error: $build/$version does not exist" >&2
  exit 2
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=scripts/publish-lib.sh
. "$here/publish-lib.sh"

apply_docs() {
  rm -rf "${SITE:?}/$version"
  cp -R "$build/$version" "$SITE/$version"
  python3 "$here/update-versions.py" "$SITE" "$version"
}

gh_pages_publish "$remote" "$message" "$version" apply_docs
