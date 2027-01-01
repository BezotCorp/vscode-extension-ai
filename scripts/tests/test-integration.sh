#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

cargo clippy --workspace --locked --all-targets -- -D warnings

./scripts/tests/check-compilation.sh

# Make the environment preparer available to integration tests.
cargo build --locked --package test-environment-preparer

TARGET_DIRECTORY="$(cargo metadata --locked --no-deps --format-version 1 | node -p 'JSON.parse(require("node:fs").readFileSync(0, "utf8")).target_directory')"

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        PREPARER_FILENAME="test-environment-preparer.exe"
        ;;
    *)
        PREPARER_FILENAME="test-environment-preparer"
        ;;
esac

export TEST_ENVIRONMENT_PREPARER="$TARGET_DIRECTORY/debug/$PREPARER_FILENAME"
export PATH="$ROOT/extension/node_modules/.bin:$ROOT/node_modules/.bin:$PATH"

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

  export STANDARDIZER_PREPARE_TEST_REPOSITORY="$TEST_TOOLS_DIRECTORY/standardizer-prepare-test-repository"
fi

cargo test --workspace --locked --no-fail-fast "$@"
pnpm --dir extension test
