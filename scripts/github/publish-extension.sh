#!/usr/bin/env bash
set -euo pipefail

REPO="${GITHUB_REPOSITORY:?}"
VERSION="${RELEASE_VERSION:?}"
SOURCE_SHA="${RELEASE_SOURCE_SHA:?}"
TAG="v$VERSION"
PACKAGE_NAME=$(jq -er .name extension/package.json)

[ "$(git rev-parse HEAD)" = "$SOURCE_SHA" ]
[ "$(node -p "require('./extension/package.json').version")" = "$VERSION" ]

git fetch origin --tags

TAG_SHA=$(git rev-parse --verify "refs/tags/$TAG^{commit}" 2>/dev/null || true)

if [ "$TAG_SHA" != "$SOURCE_SHA" ]; then
  echo "::error::Release tag points to an unexpected commit."
  exit 1
fi

shopt -s nullglob
PACKAGES=(extension/*.vsix)

TARGETS=$(jq -ce '
  .include | map(.target) |
  select(length > 0) |
  select(all(.[]; type == "string" and test("^[a-z0-9]+(-[a-z0-9]+)+$"))) |
  select(length == (unique | length))
' .github/release-platforms.json)

EXPECTED_COUNT=$(jq length <<< "$TARGETS")

if [ "${#PACKAGES[@]}" -ne "$EXPECTED_COUNT" ]; then
  echo "::error::Unexpected number of VSIX packages."
  exit 1
fi

FOUND_TARGETS=()

for FILE in "${PACKAGES[@]}"; do
  NAME=$(basename "$FILE")

  if [[ "$NAME" != "$PACKAGE_NAME-"*-"$VERSION.vsix" ]]; then
    echo "::error::Unexpected VSIX filename: $FILE"
    exit 1
  fi

  target="${NAME#"$PACKAGE_NAME-"}"
  target="${target%"-$VERSION.vsix"}"

  if ! jq -e --arg target "$target" 'index($target) != null' \
    <<< "$TARGETS" >/dev/null; then
    echo "::error::Unexpected VSIX target: $FILE"
    exit 1
  fi

  FOUND_TARGETS+=("$target")
done

ACTUAL_TARGETS=$(printf '%s\n' "${FOUND_TARGETS[@]}" |
  jq -Rsc 'split("\n") | map(select(length > 0)) | sort')

if ! jq -e --argjson actual "$ACTUAL_TARGETS" \
  'sort == $actual' <<< "$TARGETS" >/dev/null; then
  echo "::error::Missing or duplicated VSIX targets."
  exit 1
fi

NOTES_FILE=$(mktemp)
ERROR_FILE=$(mktemp)
trap 'rm -f "$NOTES_FILE" "$ERROR_FILE"' EXIT

awk '
  /^# / {
    if (started) exit
    started=1
  }
  started { print }
' extension/CHANGELOG.md > "$NOTES_FILE"

[ -s "$NOTES_FILE" ]

if RELEASE=$(gh release view "$TAG" --repo "$REPO" \
    --json databaseId,isDraft 2>"$ERROR_FILE"); then
  :
elif grep -Eiq 'release not found|HTTP 404' "$ERROR_FILE"; then
  gh release create "$TAG" \
    --repo "$REPO" \
    --verify-tag \
    --draft \
    --title "$TAG" \
    --notes-file "$NOTES_FILE"

  RELEASE=$(gh release view "$TAG" --repo "$REPO" \
    --json databaseId,isDraft)
else
  cat "$ERROR_FILE" >&2
  exit 1
fi

RELEASE_ID=$(jq -er .databaseId <<< "$RELEASE")
IS_DRAFT=$(jq -r .isDraft <<< "$RELEASE")

release_assets() {
  gh api --paginate \
    "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
    --jq '.[] | @json'
}

# No external registry receives a package before GitHub delivery.
# An incomplete draft can therefore be rebuilt from verified packages.
if [ "$IS_DRAFT" = true ]; then
  ASSETS=$(release_assets)

  while IFS= read -r asset; do
    [ -n "$asset" ] || continue

    NAME=$(jq -er .name <<< "$asset")
    ID=$(jq -er .id <<< "$asset")

    if [ -f "extension/$NAME" ] &&
      [ "$(jq -r .state <<< "$asset")" = uploaded ] &&
      [ "$(jq -r .digest <<< "$asset")" = \
        "sha256:$(sha256sum "extension/$NAME" | cut -d' ' -f1)" ]; then
      continue
    fi

    gh api --method DELETE \
      "repos/$REPO/releases/assets/$ID"
  done <<< "$ASSETS"

  for FILE in "${PACKAGES[@]}"; do
    NAME=$(basename "$FILE")
    ASSETS=$(release_assets)

    if ! jq -se --arg name "$NAME" \
      'any(.[]; .name == $name)' <<< "$ASSETS" >/dev/null; then
      gh release upload "$TAG" "$FILE" --repo "$REPO"
    fi
  done
fi

EXPECTED_NAMES=$(printf '%s\n' "${PACKAGES[@]##*/}" |
  jq -Rsc 'split("\n") | map(select(length > 0)) | sort')

ASSETS=$(release_assets)

jq -se --argjson names "$EXPECTED_NAMES" '
  (map(.name) | sort) == $names
  and all(.[]; .state == "uploaded")
' <<< "$ASSETS" >/dev/null

for FILE in "${PACKAGES[@]}"; do
  NAME=$(basename "$FILE")
  EXPECTED_DIGEST="sha256:$(sha256sum "$FILE" | cut -d' ' -f1)"

  jq -se --arg name "$NAME" --arg digest "$EXPECTED_DIGEST" '
    any(.[]; .name == $name and .digest == $digest)
  ' <<< "$ASSETS" >/dev/null
done

if [ "$IS_DRAFT" = true ]; then
  gh release edit "$TAG" --repo "$REPO" --draft=false
fi
