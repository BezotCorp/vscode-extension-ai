#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

source "$ROOT/scripts/common/install-tool.sh"

DIRECTORY="$RUNNER_TEMP/standardizer/bin"

tool_install "$RUNNER_OS" "$RUNNER_ARCH" "$DIRECTORY" standardizer BezotCorp/standardizer

if [ "$RUNNER_OS" = "Windows" ]; then
  cygpath -w "$DIRECTORY" >> "$GITHUB_PATH"
else
  printf '%s\n' "$DIRECTORY" >> "$GITHUB_PATH"
fi
