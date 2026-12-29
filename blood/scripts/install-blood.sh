#!/bin/sh
# Install the exact Blood release pinned by blood/workspace.blood.
#
# The download URL and per-platform SHA-256 digests are hard-coded so a clean
# runner cannot silently pick up a newer compiler. The archive is checked
# fail-closed before extraction and smoke-tested with `blood --version`.
#
# Usage:
#   ./blood/scripts/install-blood.sh [DEST]
#
# DEST defaults to $BLOOD_TOOLCHAIN_ROOT, then $RUNNER_TEMP/blood-toolchain,
# then /tmp/blood-toolchain. The toolchain is extracted to DEST/v0.0.23. When
# GITHUB_PATH is set (GitHub Actions), DEST/v0.0.23 is appended to it.
set -eu

PIN_VERSION="0.0.23"
SHA256_X86_64="22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a"
SHA256_ARM64="d91624e00ac7560d213b17b6e0e44bd147710971a15a4fbd6985bf6efb506d7e"

say() { printf '%s\n' "$*"; }
die() { printf 'install-blood: %s\n' "$*" >&2; exit 1; }

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$script_dir/../.." && pwd)

# Refuse to drift from the workspace pin. Updating Blood is a deliberate
# change to workspace.blood, this script's digest table and package.lock.
workspace_pin=$(sed -n 's/.*toolchain: "\([^"]*\)".*/\1/p' "$repo_root/blood/workspace.blood")
[ -n "$workspace_pin" ] || die "workspace.blood has no toolchain pin"
if [ "$workspace_pin" != "$PIN_VERSION" ]; then
  die "workspace.blood pins $workspace_pin but this installer pins $PIN_VERSION; update digests deliberately"
fi

case "$(uname -sm)" in
  "Linux x86_64")
    host="linux-x86_64"
    expected_sha="$SHA256_X86_64"
    ;;
  "Linux aarch64")
    host="linux-arm64"
    expected_sha="$SHA256_ARM64"
    ;;
  *)
    die "supported platforms are Linux x86_64 and Linux arm64"
    ;;
esac

dest="${1:-${BLOOD_TOOLCHAIN_ROOT:-${RUNNER_TEMP:-/tmp}/blood-toolchain}}"
target="$dest/v$PIN_VERSION"
archive_name="blood-$PIN_VERSION-$host.tar.gz"
url="https://github.com/anomalyco/blood/releases/download/v$PIN_VERSION/$archive_name"

export PATH="$target:$PATH"
add_to_path() {
  if [ -n "${GITHUB_PATH:-}" ]; then
    printf '%s\n' "$target" >> "$GITHUB_PATH"
  else
    say "Add $target to PATH to use this toolchain."
  fi
}

if [ -x "$target/blood" ] && [ -f "$target/std-store/sysroot.k2" ] &&
   "$target/blood" --version 2>/dev/null | head -n 1 | grep -q "^blood $PIN_VERSION "; then
  say "blood $PIN_VERSION is already installed at $target"
  add_to_path
  exit 0
fi

command -v curl >/dev/null 2>&1 || die "curl is required"
command -v tar >/dev/null 2>&1 || die "tar is required"
command -v sha256sum >/dev/null 2>&1 || die "sha256sum is required"

umask 077
mkdir -p "$dest"
work=$(mktemp -d "$dest/.download.XXXXXX")
stage=""
cleanup() {
  rc=$?
  [ -z "$work" ] || rm -rf -- "$work"
  [ -z "$stage" ] || rm -rf -- "$stage"
  exit "$rc"
}
trap cleanup EXIT INT TERM

archive="$work/$archive_name"
if [ -n "${BLOOD_ARCHIVE:-}" ]; then
  [ -f "$BLOOD_ARCHIVE" ] || die "BLOOD_ARCHIVE is not a regular file: $BLOOD_ARCHIVE"
  cp -- "$BLOOD_ARCHIVE" "$archive"
else
  say "Downloading Blood $PIN_VERSION ($host) from fixed release..."
  curl -q --proto '=https' --tlsv1.2 -fsSL \
    --connect-timeout 30 --max-time 600 --retry 3 --retry-delay 2 \
    -o "$archive" "$url"
fi

actual_sha=$(sha256sum "$archive" | awk '{print tolower($1)}')
if [ "$actual_sha" != "$expected_sha" ]; then
  die "SHA-256 mismatch for $archive_name: got $actual_sha, expected $expected_sha"
fi

# Inspect names and types before extracting any bytes.
list="$work/members.txt"
verbose="$work/verbose.txt"
tar -tzf "$archive" > "$list" || die "failed to list archive"
while IFS= read -r member; do
  [ -n "$member" ] || continue
  case "$member" in
    /*) die "archive contains absolute path: $member" ;;
    *..*) die "archive contains parent traversal: $member" ;;
  esac
done < "$list"
tar -tvzf "$archive" > "$verbose" || die "failed to inspect archive entries"
while IFS= read -r line; do
  case "$line" in
    ""|-*|d*) ;;
    *) die "archive contains non-regular entry: $line" ;;
  esac
done < "$verbose"

stage=$(mktemp -d "$dest/.stage.XXXXXX")
tar -xzf "$archive" -C "$stage" || die "failed to extract archive"
[ -f "$stage/blood" ] && [ ! -L "$stage/blood" ] || die "archive did not unpack a regular blood binary"
[ -d "$stage/std-store" ] && [ -f "$stage/std-store/sysroot.k2" ] || die "archive did not unpack std-store/sysroot.k2"
chmod +x "$stage/blood"
smoke=$(env -i PATH=/usr/bin:/bin HOME="$stage" "$stage/blood" --version | head -n 1)
case "$smoke" in
  "blood $PIN_VERSION"|"blood $PIN_VERSION "*) ;;
  *) die "unexpected staged blood --version output: $smoke" ;;
esac
printf '%s\n' "$actual_sha" > "$stage/.archive-sha256"

rm -rf -- "$target"
mv -- "$stage" "$target"
stage=""
say "Installed blood $PIN_VERSION to $target ($smoke)"
add_to_path
