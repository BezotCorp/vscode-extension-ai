#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

# Make the environment preparer available to integration tests.
cargo build --locked --package test-environment-preparer

TARGET_DIRECTORY="$(cargo metadata --locked --no-deps --format-version 1 | node -p 'JSON.parse(require("node:fs").readFileSync(0, "utf8")).target_directory')"




# Publication integration tests use the official Git repository preparer.
if [ "$(uname -s)" = "Linux" ]; then
  source "$ROOT/scripts/common/install-tool.sh"

  case "$(uname -m)" in
    x86_64|amd64|AMD64) ARCHITECTURE="X64" ;;
    aarch64|arm64|ARM64) ARCHITECTURE="ARM64" ;;
    *)
      printf 'Unsupported architecture.\n' >&2
      exit 1
      ;;
  esac

  TEST_TOOLS_DIRECTORY="$TARGET_DIRECTORY/test-tools/bin"

  tool_install \
    Linux \
    "$ARCHITECTURE" \
    "$TEST_TOOLS_DIRECTORY" \
    standardizer-prepare-test-repository \
    BezotCorp/standardizer-prepare-test-repository \
    2.0.0

fi
