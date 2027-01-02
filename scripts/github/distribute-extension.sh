#!/usr/bin/env bash
set -euo pipefail

REPO="${GITHUB_REPOSITORY:?}"
VERSION="${RELEASE_VERSION:?}"
SOURCE_SHA="${RELEASE_SOURCE_SHA:?}"
TAG="v$VERSION"

git fetch origin --tags

[ "$(git rev-parse "refs/tags/$TAG^{commit}")" = "$SOURCE_SHA" ]

[ "$(git show "$SOURCE_SHA:extension/package.json" |
  jq -er .version)" = "$VERSION" ]

RELEASE=$(gh release view "$TAG" --repo "$REPO" \
  --json databaseId,isDraft)

jq -e '.isDraft == false' <<< "$RELEASE" >/dev/null

RELEASE_ID=$(jq -er .databaseId <<< "$RELEASE")

TARGETS=$(git show "$SOURCE_SHA:.github/release-platforms.json" |
  jq -ce '.include | map(.target) | sort')

PACKAGE_NAME=$(git show "$SOURCE_SHA:extension/package.json" |
  jq -er .name)

EXPECTED_NAMES=$(jq -ce \
  --arg name "$PACKAGE_NAME" \
  --arg version "$VERSION" \
  'map($name + "-" + . + "-" + $version + ".vsix") | sort' \
  <<< "$TARGETS")

ASSETS=$(gh api --paginate \
  "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
  --jq '.[] | @json')

jq -se --argjson names "$EXPECTED_NAMES" '
  length == ($names | length)
  and all(.[]; .state == "uploaded"
    and (.digest | type == "string")
    and (.digest | test("^sha256:[0-9a-f]{64}$")))
  and ([.[].name] | sort) == $names
' <<< "$ASSETS" >/dev/null

DOWNLOADS=$(mktemp -d)
trap 'rm -rf "$DOWNLOADS"' EXIT

gh release download "$TAG" --repo "$REPO" \
  --pattern '*.vsix' --dir "$DOWNLOADS"

shopt -s nullglob
PACKAGES=("$DOWNLOADS"/*.vsix)

[ "${#PACKAGES[@]}" -eq "$(jq length <<< "$TARGETS")" ]

# Validate every downloaded package before distributing any package.
for FILE in "${PACKAGES[@]}"; do
  NAME=$(basename "$FILE")
  DIGEST="sha256:$(sha256sum "$FILE" | cut -d' ' -f1)"

  jq -se --arg name "$NAME" --arg digest "$DIGEST" '
    any(.[]; .name == $name and .digest == $digest)
  ' <<< "$ASSETS" >/dev/null
done

for FILE in "${PACKAGES[@]}"; do
  NAME=$(basename "$FILE")
  TARGET="${NAME#"$PACKAGE_NAME-"}"
  TARGET="${TARGET%"-$VERSION.vsix"}"

  pnpm --dir extension exec vsce publish \
    --oidc --skip-duplicate --packagePath "$FILE"

  pnpm --dir extension exec ovsx publish "$FILE" \
    --target "$TARGET" --trusted-publishing --skip-duplicate
done
