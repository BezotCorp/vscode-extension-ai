#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

cargo check --workspace --locked --all-targets

./scripts/common/generate-internationalization.sh
pnpm run check:typescript-libraries

# The versioned libraries must match their Rust sources. The comparison covers
# their compiled output, which is therefore built first.
pnpm run build:typescript-libraries
cargo run --quiet --locked --package language-transpiler -- check
./scripts/common/compile-extension.sh
