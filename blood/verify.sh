#!/bin/sh
set -eu
cd "$(dirname "$0")"

pin=$(sed -n 's/.*toolchain: "\([^"]*\)".*/\1/p' workspace.blood)
[ -n "$pin" ] || { echo "workspace.blood has no toolchain pin" >&2; exit 1; }
version=$(blood --version | head -n 1)
actual=$(printf '%s\n' "$version" | awk '{print $2}')
[ "$actual" = "$pin" ] || {
  echo "Blood toolchain mismatch: workspace pins $pin but PATH resolves $version" >&2
  exit 1
}
echo "toolchain: $version (pinned $pin)"

lock_hash() {
  python3 -c 'import hashlib, pathlib, sys; print(hashlib.sha256(pathlib.Path(sys.argv[1]).read_bytes()).hexdigest())' "$1"
}
lock_before=$(lock_hash package.lock)
blood pkg fetch
update_json=$(blood pkg update --dry-run --json)
printf '%s' "$update_json" | python3 -c 'import json, sys; d = json.load(sys.stdin); assert d.get("ok") and not d.get("changed") and not d.get("lock_changed") and not d.get("manifest_changed"), d'

blood check
blood --frozen lint
BLOOD_NO_VERDICT_CACHE=1 blood --frozen test --engine native
mkdir -p out
blood --frozen build app.main -o out/sip
blood --frozen build host.main -o out/sip-host
blood --frozen build asset_host.main -o out/sip-assets

lock_after=$(lock_hash package.lock)
[ "$lock_before" = "$lock_after" ] || {
  echo "package.lock changed during verification" >&2
  exit 1
}
echo "lockfile: verified unchanged ($lock_after)"

python3 tests/contracts.py
python3 tests/build_checks.py manifests
python3 tests/build_checks.py negative-manifest
python3 tests/build_checks.py negative-permission
python3 tests/build_checks.py build-identity --output out/build-identity.json
python3 tests/build_checks.py verify-artifact --identity out/build-identity.json
python3 scripts/recovery_rehearsal.py --binary out/sip
