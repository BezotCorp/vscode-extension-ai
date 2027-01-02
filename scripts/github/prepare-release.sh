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

# Recover the versioning merge independently of publication.
git checkout -B main "$MAIN_SHA"
SOURCE_SHA="$MAIN_SHA"
CURRENT_VERSION=$(version)

ensure_version_tag() {
  local release_version="$1"
  local release_sha="$2"
  local existing

  existing=$(tag_commit "$release_version")

  if [ -n "$existing" ]; then
    [ "$existing" = "$release_sha" ]
  else
    git tag "v$release_version" "$release_sha"
    git push origin "refs/tags/v$release_version"
  fi
}

delivery_required() {
  local release_version="$1"
  local release_sha="$2"
  local targets package_name expected_names release error_file

  targets=$(git show "$release_sha:.github/release-platforms.json" |
    jq -ce '.include | map(.target) | sort')

  package_name=$(git show "$release_sha:extension/package.json" |
    jq -er .name)

  expected_names=$(jq -ce \
    --arg name "$package_name" \
    --arg version "$release_version" \
    'map($name + "-" + . + "-" + $version + ".vsix") | sort' \
    <<< "$targets")

  error_file=$(mktemp)

  if release=$(gh release view "v$release_version" \
      --repo "$REPO" --json isDraft,assets 2>"$error_file"); then
    rm -f "$error_file"

    if jq -e '.isDraft' <<< "$release" >/dev/null; then
      printf 'true\n'
    elif jq -e --argjson names "$expected_names" '
      .isDraft == false
      and ([.assets[].name] | sort) == $names
    ' <<< "$release" >/dev/null; then
      printf 'false\n'
    else
      echo "::error::Unexpected assets in published GitHub Release." >&2
      return 1
    fi
  elif grep -Eiq 'release not found|HTTP 404' "$error_file"; then
    rm -f "$error_file"
    printf 'true\n'
  else
    cat "$error_file" >&2
    rm -f "$error_file"
    return 1
  fi
}

CURRENT_TAG_SHA=$(tag_commit "$CURRENT_VERSION")
CURRENT_RELEASE_SHA=""

# Recover only releases prepared by the release pipeline.
while read -r candidate; do
  [ -n "$candidate" ] || continue

  PREVIOUS_SOURCE=$(./scripts/github/release-merge-source.sh "$candidate")

  if [ -z "$PREVIOUS_SOURCE" ]; then
    continue
  fi

  candidate_version=$(git show "$candidate:extension/package.json" |
    jq -er .version)

  if [ "$candidate_version" != "$CURRENT_VERSION" ]; then
    break
  fi

  validate_prepared_commit "$PREVIOUS_SOURCE" \
    "$(git rev-parse "$candidate^2")"

  CURRENT_RELEASE_SHA="$candidate"

  ensure_version_tag "$CURRENT_VERSION" "$CURRENT_RELEASE_SHA"
  break
done < <(
  git log --first-parent --merges \
    --format=%H \
    --grep='^chore: release version bump$' \
    "$MAIN_SHA"
)

if [ -n "$CURRENT_TAG_SHA" ]; then
  git merge-base --is-ancestor "$CURRENT_TAG_SHA" "$MAIN_SHA"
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
    if [ -n "$CURRENT_RELEASE_SHA" ]; then
      REQUIRED=$(delivery_required "$VERSION" "$CURRENT_RELEASE_SHA")
      output "$REQUIRED" "$VERSION" "$CURRENT_RELEASE_SHA"
    else
      output false "$VERSION" ""
    fi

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

      VERSION=$(version)
      ensure_version_tag "$VERSION" "$MAIN_SHA"
      REQUIRED=$(delivery_required "$VERSION" "$MAIN_SHA")
      output "$REQUIRED" "$VERSION" "$MAIN_SHA"
      exit 0
    fi
  fi

  sleep 2
done

echo "::error::Main does not contain the expected release merge."
exit 1
