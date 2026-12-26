#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: $0 <repository> <branch-name>" >&2
  exit 2
fi

REPO="$1"
BRANCH_NAME="$2"

git check-ref-format "refs/heads/$BRANCH_NAME"

REFERENCES=$(gh api --paginate \
  "repos/$REPO/git/matching-refs/heads/$BRANCH_NAME" \
  --jq '.[].ref')

if ! grep -Fxq "refs/heads/$BRANCH_NAME" <<< "$REFERENCES"; then
  echo "Branch $BRANCH_NAME already absent."
  exit 0
fi

if ! gh api -X DELETE "repos/$REPO/git/refs/heads/$BRANCH_NAME"; then
  REFERENCES=$(gh api --paginate \
    "repos/$REPO/git/matching-refs/heads/$BRANCH_NAME" \
    --jq '.[].ref')

  if grep -Fxq "refs/heads/$BRANCH_NAME" <<< "$REFERENCES"; then
    exit 1
  fi
fi

echo "Branch $BRANCH_NAME deleted."
