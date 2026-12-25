#!/usr/bin/env bash
set -euo pipefail

TOOL="${1:-}"

case "$TOOL" in
  standardizer|standardizer-prepare-test-repository) ;;
  *)
    printf 'Unsupported tool: %s\n' "$TOOL" >&2
    exit 1
    ;;
esac

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

source "$ROOT/scripts/common/install-tool.sh"

DIRECTORY="${CARGO_HOME:-$HOME/.cargo}/bin"

export PATH="$DIRECTORY:$PATH"

install_latest_tool() (
  set -euo pipefail

  local system architecture target release tag asset executable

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

  target=$(tool_target "$system" "$architecture")
  release=$(tool_release)
  tag=$(jq -er '.tag_name' <<< "$release")

  executable="$TOOL"

  if [ "$system" = "Windows" ]; then
    executable="$TOOL.exe"
  fi

  if command -v "$TOOL" >/dev/null 2>&1 &&
    tool_version_matches "$TOOL" "$tag"; then
    exit 0
  fi

  asset=$(tool_asset "$release" "$target")

  if [ "$(jq -er 'length' <<< "$asset")" -eq 0 ]; then
    printf 'No published binary for %s; installing from crates.io.\n' "$target"
    cargo install "$TOOL" --version "=${tag#v}" --locked
    exit 0
  fi

  tool_install_asset "$asset" "$DIRECTORY" "$executable" "$tag"
)

# Execute independently so errexit remains active during installation,
# while allowing an existing working installation to be retained.
set +e
install_latest_tool
STATUS=$?
set -e

if [ "$STATUS" -ne 0 ]; then
  if command -v "$TOOL" >/dev/null 2>&1 &&
    "$TOOL" --version >/dev/null 2>&1; then
    printf 'Attention : mise à jour impossible, utilisation de la version installée.\n' >&2
  else
    printf 'Erreur : impossible d’installer l’outil.\n' >&2
    exit 1
  fi
fi

"$TOOL" --version >/dev/null
