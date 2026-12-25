#!/usr/bin/env bash
set -euo pipefail

TOOL="${1:-}"

case "$TOOL" in
  standardizer|standardizer-prepare-test-repository) ;;
  *)
    printf 'Unsupported tool: %s\n' "$TOOL" >&2
    exit 1
    ;;
esac

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

source "$ROOT/scripts/common/install-tool.sh"

TARGET=$(tool_target "$RUNNER_OS" "$RUNNER_ARCH")
RELEASE=$(tool_release)
TAG=$(jq -er '.tag_name' <<< "$RELEASE")
ASSET=$(tool_asset "$RELEASE" "$TARGET")

if [ "$(jq -er 'length' <<< "$ASSET")" -eq 0 ]; then
  echo "::notice::No published binary for $TARGET; installing from crates.io."
  cargo install "$TOOL" --version "=${TAG#v}" --locked
  "$TOOL" --version
  exit 0
fi

DIRECTORY="$RUNNER_TEMP/$TOOL-bin"
EXECUTABLE="$TOOL"

if [ "$RUNNER_OS" = "Windows" ]; then
  EXECUTABLE="$TOOL.exe"
fi

tool_install_asset "$ASSET" "$DIRECTORY" "$EXECUTABLE" "$TAG"

if [ "$RUNNER_OS" = "Windows" ]; then
  cygpath -w "$DIRECTORY" >> "$GITHUB_PATH"
else
  printf '%s\n' "$DIRECTORY" >> "$GITHUB_PATH"
fi
