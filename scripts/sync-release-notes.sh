#!/usr/bin/env bash
set -euo pipefail

repo=${GITHUB_REPOSITORY:?Set GITHUB_REPOSITORY to OWNER/REPO}
source_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
selection=${1:---all}
mode=${2:-}
if [[ $# -gt 2 || ( -n "$mode" && "$mode" != --check ) ]]; then
  echo "Usage: $0 [TAG|--all] [--check]" >&2
  exit 2
fi

scratch=$(mktemp -d)
trap 'rm -r -- "$scratch"' EXIT

extract_notes() {
  local tag=$1 status
  if python3 "$source_dir/scripts/extract-release-notes.py" "$tag" > "$scratch/notes.md" 2>"$scratch/extract-error"; then
    return
  else
    status=$?
  fi
  if [[ $status -ne 1 ]]; then
    cat "$scratch/extract-error" >&2
    return "$status"
  fi

  # A tagged release can precede the matching changelog entry on the default branch.
  gh api --method GET -H 'Accept: application/vnd.github.raw+json'     "repos/$repo/contents/CHANGELOG.md" --field "ref=$tag" > "$scratch/tag-changelog.md"
  python3 "$source_dir/scripts/extract-release-notes.py" "$tag"     "$scratch/tag-changelog.md" > "$scratch/notes.md"
}

sync_release() {
  local tag=$1 current
  if [[ ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    printf 'Skipping non-version tag %s\n' "$tag"
    return
  fi

  gh release view "$tag" --repo "$repo" --json body,isDraft > "$scratch/release.json"
  if [[ $(jq -r '.isDraft' "$scratch/release.json") == true ]]; then
    return
  fi
  extract_notes "$tag"
  current=$(jq -r '.body // ""' "$scratch/release.json")
  if [[ "$current" == "$(cat "$scratch/notes.md")" ]]; then
    printf '%s matches the changelog\n' "$tag"
  elif [[ "$mode" == --check ]]; then
    printf '%s release notes differ from the changelog\n' "$tag" >&2
    return 1
  else
    gh release edit "$tag" --repo "$repo" --notes-file "$scratch/notes.md"
  fi
}

if [[ "$selection" == --all ]]; then
  gh api --paginate "repos/$repo/releases"     --jq '.[] | select(.draft == false) | .tag_name' > "$scratch/tags"
  while IFS= read -r tag; do
    sync_release "$tag"
  done < "$scratch/tags"
else
  sync_release "$selection"
fi
