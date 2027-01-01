#!/usr/bin/env bash
set -euo pipefail

HEAD_BRANCH="$1"
BASE_BRANCH="$2"
TITLE="$3"
MERGE_SUBJECT="$4"
REPO="${GITHUB_REPOSITORY}"

PR_NUMBER=$(gh api --paginate \
  "repos/$REPO/pulls?state=open&base=$BASE_BRANCH&head=${REPO%%/*}:$HEAD_BRANCH&per_page=100" \
  --jq ".[] | select(.head.repo.full_name == \"$REPO\" and .head.ref == \"$HEAD_BRANCH\") | .number")

if [[ "$PR_NUMBER" == *$'\n'* ]]; then
  echo "::error::Multiple matching pull requests found."
  exit 1
fi

if [ -z "$PR_NUMBER" ]; then
  PR_URL=$(gh pr create --repo "$REPO" \
    --base "$BASE_BRANCH" --head "$HEAD_BRANCH" \
    --title "$TITLE" \
    --body "Automated — merges automatically once required checks pass.")

  PR_NUMBER=$(gh pr view --repo "$REPO" "$PR_URL" \
    --json number --jq .number)
else
  PR_URL=$(gh pr view --repo "$REPO" "$PR_NUMBER" \
    --json url --jq .url)
fi

echo "PR: $PR_URL"

PR=$(gh pr view --repo "$REPO" "$PR_NUMBER" \
  --json state,mergeable,isCrossRepository,autoMergeRequest)

if [ "$(jq -r '.isCrossRepository' <<< "$PR")" != "false" ]; then
  echo "::error::Refusing to merge a cross-repository pull request."
  exit 1
fi

if [ "$HEAD_BRANCH" = "release/pending" ] && [ "$BASE_BRANCH" = "main" ]; then
  AUTHOR=$(gh api "repos/$REPO/pulls/$PR_NUMBER" --jq .user.login)

  if [ "$AUTHOR" != "bezotcorp-release-bot[bot]" ]; then
    echo "::error::Release pull request was not created by the release bot."
    exit 1
  fi
fi

if [ "$(jq -r '.state' <<< "$PR")" = "MERGED" ]; then
  echo "Merged successfully into $BASE_BRANCH."
  exit 0
fi

if [ "$(jq -r '.state' <<< "$PR")" != "OPEN" ]; then
  echo "::error::Pull request is no longer open."
  exit 1
fi

MERGEABLE=$(jq -r '.mergeable' <<< "$PR")

if [ "$MERGEABLE" = "CONFLICTING" ]; then
  echo "::error::Merge conflict between $HEAD_BRANCH and $BASE_BRANCH — cannot auto-resolve, needs manual review."
  echo "Resolve manually: $PR_URL"
  exit 1
fi


if [ "$HEAD_BRANCH" = "release/pending" ] && [ "$BASE_BRANCH" = "main" ]; then
  EXPECTED_HEAD=$(gh pr view --repo "$REPO" "$PR_NUMBER" \
    --json headRefOid --jq .headRefOid)

  TARGETS=$(jq -ce '.include | map(.target) | select(length > 0)' \
    .github/release-platforms.json)

  for _ in {1..80}; do
    CHECKS=$(gh pr checks --repo "$REPO" "$PR_NUMBER" \
      --json name,bucket 2>/dev/null) || true

    if [ -n "$CHECKS" ]; then
      if jq -e 'any(.[]; .bucket == "fail" or .bucket == "cancel")' \
        <<< "$CHECKS" >/dev/null; then
        echo "::error::Release CI failed."
        exit 1
      fi

      # Every configured platform must have passed its own control.
      if jq -e --argjson targets "$TARGETS" '
        . as $checks
        | all($targets[]; . as $target
            | any($checks[]; (.name | contains("CI control (\($target))"))
                and .bucket == "pass"))
        and all(.[]; .bucket == "pass" or .bucket == "skipping")
        and all(.[] | select(.name | contains("CI control (")); .bucket == "pass")
      ' <<< "$CHECKS" >/dev/null; then
        gh api -X PUT "repos/$REPO/pulls/$PR_NUMBER/merge" \
          -f merge_method=merge \
          -f sha="$EXPECTED_HEAD" \
          -f commit_title="$MERGE_SUBJECT" \
          --jq '.merged' | grep -Fx true
        exit 0
      fi
    fi

    sleep 30
  done

  echo "::error::Release CI did not complete within 40 minutes."
  exit 1
fi

if jq -e '.autoMergeRequest != null' <<< "$PR" >/dev/null; then
  if [ "$(jq -r '.autoMergeRequest.mergeMethod // empty' <<< "$PR")" != "MERGE" ]; then
    echo "::error::Existing auto-merge must use the merge commit method."
    exit 1
  fi

  echo "Auto-merge is already enabled."
elif MERGE_OUTPUT=$(gh pr merge --repo "$REPO" "$PR_NUMBER" --merge \
  --subject "$MERGE_SUBJECT" \
  --auto 2>&1); then
  printf '%s\n' "$MERGE_OUTPUT"
else
  MERGE_STATUS=$?
  printf '%s\n' "$MERGE_OUTPUT" >&2

  if [[ "$MERGE_OUTPUT" == *"Pull request is in clean status"* &&
    "$MERGE_OUTPUT" == *"enablePullRequestAutoMerge"* ]]; then
    echo "PR is already mergeable — requesting normal merge."

    gh pr merge --repo "$REPO" "$PR_NUMBER" --merge \
      --subject "$MERGE_SUBJECT"
  else
    exit "$MERGE_STATUS"
  fi
fi

for _ in {1..40}; do
  STATE=$(gh pr view --repo "$REPO" "$PR_NUMBER" --json state --jq .state 2>/dev/null || echo "UNKNOWN")

  if [ "$STATE" = "MERGED" ]; then
    echo "Merged successfully into $BASE_BRANCH."
    exit 0
  fi

  CHECKS_STATE=$(gh pr checks --repo "$REPO" "$PR_NUMBER" --json bucket --jq 'if any(.[]; .bucket == "fail" or .bucket == "cancel") then "FAILED" else "PENDING" end' 2>/dev/null) || true

  if [ "$CHECKS_STATE" = "FAILED" ]; then
    echo "::error::CI failed on the PR — a real issue was introduced, needs manual review."
    echo "Review here: $PR_URL"
    exit 1
  fi

  sleep 30
done

echo "::error::PR did not merge within 20 minutes — needs manual review."
echo "Review here: $PR_URL"
exit 1
