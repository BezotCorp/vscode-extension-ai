#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

cargo check --workspace --locked --all-targets

./scripts/common/generate-internationalization.sh
pnpm run check:typescript-libraries
./scripts/common/compile-extension.sh
