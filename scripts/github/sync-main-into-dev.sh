#!/usr/bin/env bash
set -euo pipefail

REPO="${GITHUB_REPOSITORY}"
SYNC_BRANCH="sync/main-into-dev"

for _ in {1..5}; do
  COMMITS_MISSING_IN_DEV=$(gh api \
    "repos/$REPO/compare/dev...main" \
    --jq .ahead_by)

  if [ "$COMMITS_MISSING_IN_DEV" = "0" ]; then
    echo "dev already contains main — nothing to do."
    exit 0
  fi

  REFERENCES=$(gh api --paginate \
    "repos/$REPO/git/matching-refs/heads/$SYNC_BRANCH" \
    --jq '.[].ref')

  if grep -Fxq "refs/heads/$SYNC_BRANCH" <<<"$REFERENCES"; then
    COMMITS_OUTSIDE_MAIN=$(gh api \
      "repos/$REPO/compare/main...$SYNC_BRANCH" \
      --jq .ahead_by)

    if [ "$COMMITS_OUTSIDE_MAIN" != "0" ]; then
      echo "::error::Sync branch contains commits absent from main."
      exit 1
    fi

    COMMITS_MISSING_FROM_SYNC=$(gh api \
      "repos/$REPO/compare/dev...$SYNC_BRANCH" \
      --jq .ahead_by)

    if [ "$COMMITS_MISSING_FROM_SYNC" = "0" ]; then
      echo "Removing an already integrated synchronization branch."
      ./scripts/github/delete-branch.sh "$REPO" "$SYNC_BRANCH"
      continue
    fi

    echo "Resuming existing synchronization."
  else
    ./scripts/github/create-branch.sh "$SYNC_BRANCH" main
  fi

  ./scripts/github/open-and-wait-pr-merge.sh \
    "$SYNC_BRANCH" dev \
    "Sync main into dev" \
    "chore: sync main into dev"
done

echo "::error::Synchronization did not converge."
exit 1
