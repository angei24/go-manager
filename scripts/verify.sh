#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "== build =="
cargo build --release --locked
cp target/release/gom ./gom

echo "== unit tests =="
cargo test --locked

echo "== gom help =="
./gom --help >/dev/null

echo "== init smoke =="
TMP=$(mktemp -d)
./gom init "$TMP/demo" --module example.com/demo --no-git
test -f "$TMP/demo/go.mod"
test -f "$TMP/demo/main.go"
test -f "$TMP/demo/.go-version"
rm -rf "$TMP"

echo "OK"
