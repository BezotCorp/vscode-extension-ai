#!/usr/bin/env bash
set -euo pipefail

REPO="${GITHUB_REPOSITORY:?}"
BRANCH=release/pending
SOURCE_SHA="${GITHUB_SHA:?}"

main_sha() {
  gh api "repos/$REPO/git/ref/heads/main" --jq .object.sha
}

version() {
  node -p "require('./extension/package.json').version"
}

tag_commit() {
  git rev-parse --verify "refs/tags/v$1^{commit}" 2>/dev/null || true
}

output() {
  printf 'publish=%s\nversion=%s\nsource_sha=%s\n' \
    "$1" "$2" "$3" >> "$GITHUB_OUTPUT"
}

validate_prepared_commit() {
  local parent="$1"
  local prepared="$2"
  local changed

  [ "$(git rev-list --parents -n 1 "$prepared")" = "$prepared $parent" ]

  changed=$(git diff --name-only "$parent" "$prepared")

  [ "$changed" = "$(printf '%s\n' extension/CHANGELOG.md extension/package.json)" ]

  local prepared_version
  prepared_version=$(git show "$prepared:extension/package.json" |
    jq -er .version)

  [ "$(git log -1 --format=%s "$prepared")" = "chore: $prepared_version" ]

  [ "$(git show "$parent:extension/package.json" |
    jq -er .version)" != "$prepared_version" ]
}

git fetch origin main --tags

MAIN_SHA=$(main_sha)

# Recover a release that was already merged.
PREVIOUS_SOURCE=$(./scripts/github/release-merge-source.sh "$MAIN_SHA")

if [ -n "$PREVIOUS_SOURCE" ]; then
  git checkout --detach "$MAIN_SHA"

  validate_prepared_commit "$PREVIOUS_SOURCE" "$(git rev-parse HEAD^2)"

  VERSION=$(version)
  TAG_SHA=$(tag_commit "$VERSION")

  if [ -n "$TAG_SHA" ] && [ "$TAG_SHA" != "$MAIN_SHA" ]; then
    echo "::error::Release tag points to an unexpected commit."
    exit 1
  fi

  if [ -z "$TAG_SHA" ] || ! gh release view "v$VERSION" \
      --repo "$REPO" --json isDraft,assets |
      jq -e '.isDraft == false and (.assets | length) == 7' >/dev/null; then
    output true "$VERSION" "$MAIN_SHA"
  else
    output false "$VERSION" "$MAIN_SHA"
  fi

  exit 0
fi

if [ "$MAIN_SHA" != "$SOURCE_SHA" ]; then
  echo "::error::Main changed since the workflow was triggered."
  exit 1
fi

git checkout -B main "$SOURCE_SHA"

CURRENT_VERSION=$(version)

# Never calculate another release while the declared version
# has no corresponding publication tag.
if [ -z "$(tag_commit "$CURRENT_VERSION")" ]; then
  echo "::error::Current version has no publication tag."
  exit 1
fi

REFERENCES=$(gh api --paginate \
  "repos/$REPO/git/matching-refs/heads/$BRANCH" \
  --jq '.[].ref')

if grep -Fxq "refs/heads/$BRANCH" <<< "$REFERENCES"; then
  git fetch origin "refs/heads/$BRANCH"
  PREPARED_SHA=$(git rev-parse FETCH_HEAD)

  if git merge-base --is-ancestor "$PREPARED_SHA" "$SOURCE_SHA"; then
    ./scripts/github/delete-branch.sh "$REPO" "$BRANCH"
    PREPARED_SHA=""
  elif [ "$PREPARED_SHA" != "$SOURCE_SHA" ]; then
    validate_prepared_commit "$SOURCE_SHA" "$PREPARED_SHA"
  fi
else
  PREPARED_SHA=""
fi

if [ -z "$PREPARED_SHA" ] || [ "$PREPARED_SHA" = "$SOURCE_SHA" ]; then
  GITHUB_EVENT_NAME=push GITHUB_REF=refs/heads/main \
    pnpm --dir extension exec node prepare-release-version.mjs

  VERSION=$(version)

  if [ "$VERSION" = "$CURRENT_VERSION" ]; then
    output false "$VERSION" "$SOURCE_SHA"
    exit 0
  fi

  pnpm --dir extension exec biome format --write \
    package.json CHANGELOG.md

  git add extension/package.json extension/CHANGELOG.md
  git commit -m "chore: $VERSION"

  PREPARED_SHA=$(git rev-parse HEAD)

  validate_prepared_commit "$SOURCE_SHA" "$PREPARED_SHA"

  [ "$(main_sha)" = "$SOURCE_SHA" ]

  git push origin "HEAD:refs/heads/$BRANCH"
fi

[ "$(main_sha)" = "$SOURCE_SHA" ]

./scripts/github/open-and-wait-pr-merge.sh \
  "$BRANCH" main \
  "Release version bump" \
  "chore: release version bump"

for _ in {1..16}; do
  MAIN_SHA=$(main_sha)

  if [ "$MAIN_SHA" != "$SOURCE_SHA" ]; then
    MERGE_SOURCE=$(./scripts/github/release-merge-source.sh "$MAIN_SHA")

    if [ "$MERGE_SOURCE" = "$SOURCE_SHA" ]; then
      git fetch origin main
      git checkout --detach "$MAIN_SHA"

      [ "$(git rev-parse HEAD^2)" = "$PREPARED_SHA" ]

      output true "$(version)" "$MAIN_SHA"
      exit 0
    fi
  fi

  sleep 2
done

echo "::error::Main does not contain the expected release merge."
exit 1
