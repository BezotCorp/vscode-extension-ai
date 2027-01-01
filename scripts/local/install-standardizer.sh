#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

source "$ROOT/scripts/common/install-tool.sh"

DIRECTORY="${CARGO_HOME:-$HOME/.cargo}/bin"

export PATH="$DIRECTORY:$PATH"

install_latest_standardizer() (
  set -euo pipefail

  local system architecture

  case "$(uname -s)" in
    Linux) system="Linux" ;;
    Darwin) system="macOS" ;;
    MINGW*|MSYS*|CYGWIN*) system="Windows" ;;
    *)
      printf 'Unsupported operating system.\n' >&2
      exit 1
      ;;
  esac

  case "$(uname -m)" in
    x86_64|amd64|AMD64) architecture="X64" ;;
    aarch64|arm64|ARM64) architecture="ARM64" ;;
    *)
      printf 'Unsupported architecture.\n' >&2
      exit 1
      ;;
  esac

  tool_install "$system" "$architecture" "$DIRECTORY" standardizer BezotCorp/standardizer
)

set +e
install_latest_standardizer
STATUS=$?
set -e

if [ "$STATUS" -ne 0 ]; then
  if command -v standardizer >/dev/null 2>&1 &&
    standardizer --version >/dev/null 2>&1; then
    printf 'Attention : mise à jour impossible, utilisation de la version installée.\n' >&2
  else
    printf 'Erreur : impossible d’installer Standardizer.\n' >&2
    exit 1
  fi
fi

standardizer --version >/dev/null
