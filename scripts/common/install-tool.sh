#!/usr/bin/env bash

tool_release() {
  local repository="$1"
  local reference="$2"
  local url="https://api.github.com/repos/$repository/releases/$reference"
  local -a arguments=(
    --fail
    --silent
    --show-error
    --location
    --retry 3
    --retry-all-errors
    --header "Accept: application/vnd.github+json"
  )

  if [ -n "${GH_TOKEN:-}" ]; then
    arguments+=(--header "Authorization: Bearer $GH_TOKEN")
  fi

  curl "${arguments[@]}" "$url"
}

tool_target() {
  case "$1/$2" in
    Linux/X64) printf '%s\n' "x86_64-unknown-linux-gnu" ;;
    Linux/ARM64) printf '%s\n' "aarch64-unknown-linux-gnu" ;;
    Windows/X64) printf '%s\n' "x86_64-pc-windows-msvc" ;;
    Windows/ARM64) printf '%s\n' "aarch64-pc-windows-msvc" ;;
    macOS/X64) printf '%s\n' "x86_64-apple-darwin" ;;
    macOS/ARM64) printf '%s\n' "aarch64-apple-darwin" ;;
    *)
      printf 'Unsupported platform: %s/%s\n' "$1" "$2" >&2
      return 1
      ;;
  esac
}

tool_asset() {
  local release="$1"
  local target="$2"
  local name="$3"

  jq -ce --arg name "$name-$target.tar.gz" '
    [.assets[] | select(.name == $name)]
    | if length <= 1 then . else error("Duplicate release assets") end
  ' <<< "$release"
}

tool_version_matches() {
  local executable="$1"
  local expected="$2"
  local name="$3"
  local output

  output=$("$executable" --version 2>/dev/null) || return 1

  [ "$output" = "$name ${expected#v}" ]
}

tool_install_asset() (
  set -euo pipefail

  local asset="$1"
  local destination="$2"
  local executable="$3"
  local version="$4"
  local name="$5"
  local repository="$6"

  local digest url directory checksum staged

  digest=$(jq -er '
    .[0].digest
    | select(type == "string")
    | select(test("^sha256:[0-9a-f]{64}$"))
  ' <<< "$asset")

  url=$(jq -er '.[0].browser_download_url' <<< "$asset")

  case "$url" in
    https://github.com/$repository/releases/download/*) ;;
    *)
      printf 'Unexpected release asset URL.\n' >&2
      exit 1
      ;;
  esac

  directory=$(mktemp -d)
  staged=""

  trap '
    rm -rf "$directory"
    if [ -n "$staged" ]; then
      rm -f "$staged"
    fi
  ' EXIT

  curl --fail --silent --show-error --location --retry 3 --retry-all-errors \
    "$url" \
    --output "$directory/$name.tar.gz"

  if command -v sha256sum >/dev/null 2>&1; then
    checksum=$(sha256sum "$directory/$name.tar.gz")
  elif command -v shasum >/dev/null 2>&1; then
    checksum=$(shasum -a 256 "$directory/$name.tar.gz")
  else
    printf 'No SHA-256 verification tool available.\n' >&2
    exit 1
  fi

  if [ "${checksum%% *}" != "${digest#sha256:}" ]; then
    printf '%s archive checksum mismatch.\n' "$name" >&2
    exit 1
  fi

  tar -xzf "$directory/$name.tar.gz" \
    -C "$directory" "./$executable"

  chmod +x "$directory/$executable"

  if ! tool_version_matches "$directory/$executable" "$version" "$name"; then
    printf 'Unexpected %s binary version.\n' "$name" >&2
    exit 1
  fi

  mkdir -p "$destination"

  staged=$(mktemp "$destination/.$name.XXXXXXXX")

  cp "$directory/$executable" "$staged"
  chmod +x "$staged"

  mv -f "$staged" "$destination/$executable"

  staged=""

  "$destination/$executable" --version
)

tool_install() (
  set -euo pipefail

  local system="$1"
  local architecture="$2"
  local destination="$3"
  local name="$4"
  local repository="$5"
  local version="${6:-}"
  local target release tag asset executable reference

  target=$(tool_target "$system" "$architecture")

  executable="$name"

  if [ "$system" = "Windows" ]; then
    executable="$name.exe"
  fi

  reference="latest"

  if [ -n "$version" ]; then
    if [ -x "$destination/$executable" ] &&
      tool_version_matches "$destination/$executable" "$version" "$name"; then
      exit 0
    fi

    reference="tags/$version"
  fi

  release=$(tool_release "$repository" "$reference")
  tag=$(jq -er '.tag_name' <<< "$release")

  if [ -n "$version" ] && [ "$tag" != "$version" ]; then
    printf 'Unexpected release version for %s.\n' "$name" >&2
    exit 1
  fi

  if [ -x "$destination/$executable" ] &&
    tool_version_matches "$destination/$executable" "$tag" "$name"; then
    exit 0
  fi

  asset=$(tool_asset "$release" "$target" "$name")

  if [ "$(jq -er 'length' <<< "$asset")" -eq 0 ]; then
    printf 'No published binary for %s; installing from crates.io.\n' "$target"

    cargo install "$name" \
      --version "=${tag#v}" \
      --locked \
      --root "$(dirname "$destination")"

    tool_version_matches "$destination/$executable" "$tag" "$name"
    exit $?
  fi

  tool_install_asset \
    "$asset" \
    "$destination" \
    "$executable" \
    "$tag" \
    "$name" \
    "$repository"
)
