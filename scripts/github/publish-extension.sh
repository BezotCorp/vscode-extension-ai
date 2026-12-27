#!/usr/bin/env bash
set -euo pipefail

REPO="${GITHUB_REPOSITORY:?}"
VERSION="${RELEASE_VERSION:?}"
SOURCE_SHA="${RELEASE_SOURCE_SHA:?}"
TAG="v$VERSION"

[ "$(git rev-parse HEAD)" = "$SOURCE_SHA" ]
[ "$(node -p "require('./extension/package.json').version")" = "$VERSION" ]

git fetch origin --tags

TAG_SHA=$(git rev-parse --verify "refs/tags/$TAG^{commit}" 2>/dev/null || true)

if [ -n "$TAG_SHA" ] && [ "$TAG_SHA" != "$SOURCE_SHA" ]; then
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

  if [[ "$NAME" != *@*.vsix ]]; then
    echo "::error::Missing VSIX target: $FILE"
    exit 1
  fi

  target="${NAME##*@}"
  target="${target%.vsix}"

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

if [ -z "$TAG_SHA" ]; then
  for FILE in "${PACKAGES[@]}"; do
    target="${FILE##*@}"
    target="${target%.vsix}"

    PACKAGE=$(realpath "$FILE")

    pnpm --dir extension exec vsce publish \
      --oidc --skip-duplicate --packagePath "$PACKAGE"

    pnpm --dir extension exec ovsx publish "$PACKAGE" \
      --target "$target" --trusted-publishing --skip-duplicate
  done

  # The tag is created only after both registries succeeded.
  git tag "$TAG" "$SOURCE_SHA"
  git push origin "refs/tags/$TAG"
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

if RELEASE=$(gh api "repos/$REPO/releases/tags/$TAG" 2>"$ERROR_FILE"); then
  RELEASE_ID=$(jq -er .id <<< "$RELEASE")
elif grep -Eq 'HTTP 404|Not Found' "$ERROR_FILE"; then
  gh release create "$TAG" \
    --repo "$REPO" \
    --verify-tag \
    --draft \
    --title "$TAG" \
    --notes-file "$NOTES_FILE"

  RELEASE_ID=$(gh release view "$TAG" --repo "$REPO" \
    --json databaseId --jq .databaseId)
else
  cat "$ERROR_FILE" >&2
  exit 1
fi

# Recover missing assets without overwriting existing ones.
for FILE in "${PACKAGES[@]}"; do
  NAME=$(basename "$FILE")
  ASSETS=$(gh api --paginate \
    "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
    --jq '.[] | @json')

  EXISTING=$(jq -s --arg name "$NAME" \
    '[.[] | select(.name == $name)]' <<< "$ASSETS")

  if [ "$(jq length <<< "$EXISTING")" = 0 ]; then
    gh release upload "$TAG" "$FILE" --repo "$REPO"
  else
    jq -e 'length == 1 and .[0].state == "uploaded"' \
      <<< "$EXISTING" >/dev/null

    EXPECTED_DIGEST="sha256:$(sha256sum "$FILE" | cut -d' ' -f1)"
    ACTUAL_DIGEST=$(jq -r '.[0].digest // empty' <<< "$EXISTING")

    if [ "$ACTUAL_DIGEST" != "$EXPECTED_DIGEST" ]; then
      echo "::error::Existing asset differs from verified package: $NAME"
      exit 1
    fi
  fi
done

ASSETS=$(gh api --paginate \
  "repos/$REPO/releases/$RELEASE_ID/assets?per_page=100" \
  --jq '.[] | @json')

jq -se --argjson count "$EXPECTED_COUNT" \
  'length == $count and all(.[]; .state == "uploaded")' \
  <<< "$ASSETS" >/dev/null

gh release edit "$TAG" --repo "$REPO" --draft=false
