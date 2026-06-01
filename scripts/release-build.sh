#!/usr/bin/env bash
# Build local release archives (same layout as GitHub Actions).
# Usage: ./scripts/release-build.sh v0.1.0

set -euo pipefail

TAG="${1:-}"
if [[ -z "$TAG" ]]; then
	echo "usage: $0 <tag>   e.g. v0.1.0" >&2
	exit 1
fi

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
mkdir -p dist

build_one() {
	local goos="$1" goarch="$2"
	local out="gm"
	if [[ "$goos" == windows ]]; then
		out="gm.exe"
	fi
	echo "==> ${goos}/${goarch}"
	GOOS="$goos" GOARCH="$goarch" CGO_ENABLED=0 \
		go build -trimpath -ldflags="-s -w" -o "dist/${out}" ./cmd/gm
	if [[ "$goos" == windows ]]; then
		( cd dist && zip -q "gm_${TAG}_${goos}_${goarch}.zip" "$out" )
		rm -f "dist/${out}"
	else
		tar -C dist -czf "dist/gm_${TAG}_${goos}_${goarch}.tar.gz" "$out"
		rm -f "dist/${out}"
	fi
}

build_one linux amd64
build_one linux arm64
build_one darwin amd64
build_one darwin arm64
build_one windows amd64

echo "Built:"
ls -la dist/
