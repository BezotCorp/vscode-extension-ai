#!/usr/bin/env bash
set -euo pipefail

exec "$(dirname "${BASH_SOURCE[0]}")/install-tool.sh" standardizer-prepare-test-repository
