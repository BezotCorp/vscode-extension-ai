#!/usr/bin/env bash
set -euo pipefail

REPO="${GITHUB_REPOSITORY}"
MERGE_SHA="${1:?Expected merge SHA is required}"

COMMIT=$(gh api "repos/$REPO/git/commits/$MERGE_SHA")

if [ "$(jq '.parents | length' <<< "$COMMIT")" != "2" ]; then
  exit 0
fi

SOURCE_SHA=$(jq -r '.parents[0].sha' <<< "$COMMIT")
RELEASE_SHA=$(jq -r '.parents[1].sha' <<< "$COMMIT")

PR_NUMBER=$(gh api --paginate \
  "repos/$REPO/commits/$MERGE_SHA/pulls?per_page=100" \
  --jq ".[] | select(.merged_at != null and .merge_commit_sha == \"$MERGE_SHA\" and .base.ref == \"main\" and .head.ref == \"release/pending\" and .head.repo.full_name == \"$REPO\" and .head.sha == \"$RELEASE_SHA\" and .user.login == \"bezotcorp-release-bot[bot]\") | .number")

if [[ "$PR_NUMBER" =~ ^[0-9]+$ ]]; then
  printf '%s\n' "$SOURCE_SHA"
fi
