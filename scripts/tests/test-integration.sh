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

cargo test --workspace --locked --no-fail-fast "$@"
pnpm --dir extension test
