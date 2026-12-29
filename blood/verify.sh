#!/bin/sh
set -eu
cd "$(dirname "$0")"
blood --version
blood pkg fetch
blood check
blood lint
BLOOD_NO_VERDICT_CACHE=1 blood test --engine native
mkdir -p out
blood build app.main -o out/sip
blood build host.main -o out/sip-host
blood build asset_host.main -o out/sip-assets
python3 tests/contracts.py
