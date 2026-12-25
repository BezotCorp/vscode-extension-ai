#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

./scripts/local/install-standardizer-prepare-test-repository.sh

if [ "${1:-}" = "--prepare" ]; then
  exit 0
fi

cargo test --locked "$@" || exit $?

cargo run --release --quiet --locked --package internationalization -- . || exit $?
pnpm --dir extension compile || exit $?
pnpm --dir extension test || exit $?