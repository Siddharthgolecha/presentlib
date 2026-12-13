# shellcheck shell=bash
# Shared gh-pages publication logic, sourced by publish-docs.sh and publish-playground.sh.
# Not executable on its own.
#
#   gh_pages_publish <remote-url> <commit-message> <label> <apply-function>
#
# Each attempt starts from the CURRENT remote gh-pages (shallow clone, or a new orphan
# branch if none exists), calls <apply-function> with $SITE set to the checkout so it can
# replace exactly the paths it owns, then amends the single gh-pages commit and pushes with
# --force-with-lease. If another publisher moved gh-pages in the meantime the lease fails and
# the whole attempt is repeated on top of their state, so two publishers (docs and playground)
# can never overwrite each other's paths: each one re-applies its own change to the newest tree.
#
# Environment (all optional):
#   PUBLISH_RETRY_DELAY               seconds multiplied by the attempt number between retries (default 3)
#   GH_PAGES_PUBLISH_BEFORE_PUSH      shell snippet run once per attempt just before the push
#                                     (used by the tests to simulate a racing publisher; $ATTEMPT is exported)
#   GIT_AUTHOR_NAME, GIT_AUTHOR_EMAIL commit identity (defaults to github-actions[bot])
#   GIT_DEFAULT_HASH                  object format for a newly created gh-pages when the repo format is unknown

_publish_lib_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

_publish_git_site() {
  git -C "$SITE" -c user.name="${GIT_AUTHOR_NAME:-github-actions[bot]}" \
    -c user.email="${GIT_AUTHOR_EMAIL:-41898282+github-actions[bot]@users.noreply.github.com}" "$@"
}

gh_pages_publish() {
  local remote=$1 message=$2 label=$3 apply=$4
  local obj_format attempt amend
  obj_format=$(git -C "$_publish_lib_dir/.." rev-parse --show-object-format 2>/dev/null || printf '%s' "${GIT_DEFAULT_HASH:-sha1}")
  PUBLISH_WORK=$(mktemp -d)
  trap 'rm -rf "$PUBLISH_WORK"' EXIT
  SITE="$PUBLISH_WORK/gh-pages"

  for attempt in 1 2 3 4 5; do
    rm -rf "$SITE"
    amend=false
    if git ls-remote --exit-code --heads "$remote" gh-pages >/dev/null 2>&1; then
      git clone --quiet --depth 1 --branch gh-pages "$remote" "$SITE"
      amend=true
    else
      git init --quiet --object-format="$obj_format" "$SITE"
      git -C "$SITE" checkout --quiet --orphan gh-pages
      git -C "$SITE" remote add origin "$remote"
    fi

    "$apply"

    _publish_git_site add -A
    if _publish_git_site diff --cached --quiet && [ "$amend" = true ]; then
      echo "gh-pages is already up to date"
      return 0
    fi

    if [ -n "${GH_PAGES_PUBLISH_BEFORE_PUSH:-}" ]; then
      ATTEMPT=$attempt eval "$GH_PAGES_PUBLISH_BEFORE_PUSH"
    fi

    if [ "$amend" = true ]; then
      _publish_git_site commit --quiet --amend -m "$message"
      if _publish_git_site push --quiet --force-with-lease=gh-pages origin HEAD:gh-pages; then
        echo "published $label"
        return 0
      fi
    else
      _publish_git_site commit --quiet -m "$message"
      if _publish_git_site push --quiet origin HEAD:gh-pages; then
        echo "published $label (created gh-pages)"
        return 0
      fi
    fi
    echo "push failed (attempt $attempt), retrying from the current remote" >&2
    sleep "$(awk -v a="$attempt" -v d="${PUBLISH_RETRY_DELAY:-3}" 'BEGIN{print a*d}')"
  done

  echo "error: could not publish $label after 5 attempts" >&2
  return 1
}
