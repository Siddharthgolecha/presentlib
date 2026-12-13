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

set -euo pipefail

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
  echo "usage: $0 <build-dir> <version> <remote-url> [commit-message]" >&2
  exit 2
fi

build=$(cd "$1" && pwd)
version=$2
remote=$3
message=${4:-"docs: publish $version"}

if [ ! -d "$build/$version" ]; then
  echo "error: $build/$version does not exist" >&2
  exit 2
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
obj_format=$(git -C "$here/.." rev-parse --show-object-format 2>/dev/null || printf '%s' "${GIT_DEFAULT_HASH:-sha1}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
site="$work/gh-pages"

git_site() { git -C "$site" -c user.name="${GIT_AUTHOR_NAME:-github-actions[bot]}" \
  -c user.email="${GIT_AUTHOR_EMAIL:-41898282+github-actions[bot]@users.noreply.github.com}" "$@"; }

for attempt in 1 2 3 4 5; do
  rm -rf "$site"
  amend=false
  if git ls-remote --exit-code --heads "$remote" gh-pages >/dev/null 2>&1; then
    git clone --quiet --depth 1 --branch gh-pages "$remote" "$site"
    amend=true
  else
    git init --quiet --object-format="$obj_format" "$site"
    git -C "$site" checkout --quiet --orphan gh-pages
    git -C "$site" remote add origin "$remote"
  fi

  rm -rf "${site:?}/$version"
  cp -R "$build/$version" "$site/$version"
  python3 "$here/update-versions.py" "$site" "$version"

  git_site add -A
  if git_site diff --cached --quiet && [ "$amend" = true ]; then
    echo "gh-pages is already up to date"
    exit 0
  fi

  if [ "$amend" = true ]; then
    git_site commit --quiet --amend -m "$message"
    if git_site push --quiet --force-with-lease=gh-pages origin HEAD:gh-pages; then
      echo "published $version"
      exit 0
    fi
  else
    git_site commit --quiet -m "$message"
    if git_site push --quiet origin HEAD:gh-pages; then
      echo "published $version (created gh-pages)"
      exit 0
    fi
  fi
  echo "push failed (attempt $attempt), retrying from the current remote" >&2
  sleep $((attempt * 3))
done

echo "error: could not publish $version after 5 attempts" >&2
exit 1
