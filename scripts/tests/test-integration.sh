#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked --no-fail-fast "$@"

./scripts/common/generate-internationalization.sh
pnpm run check:typescript-libraries
./scripts/common/compile-extension.sh

pnpm --dir extension test
