#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$PWD=/src"
export OP_NOVA_HOME="$(mktemp -d)"
test "$(uname -m)" = arm64
mkdir -p out/ci
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
scripts/prepare.sh
cargo fmt --check
scripts/bundle.sh
app="out/OP Nova.app"
bin="$app/Contents/MacOS/op-nova"
test -s "$app/Contents/Resources/NovaPlayer.exe"
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
lipo "$bin" -verify_arch arm64
test -s "$app/Contents/Resources/NovaPlayer-linux-x64"
python3 scripts/integration.py "$bin"
python3 scripts/check-publish.py "$bin"
python3 scripts/check-dispatch.py "$bin"
python3 scripts/check-drafts.py "$bin"
node scripts/check-runtime.cjs "$bin"
codesign --verify --strict --deep "$app"
cp out/OP-Nova-macOS-arm64.zip "out/ci/OP-Nova-v$version-macOS-arm64.zip"
git archive --format=tar.gz --prefix="op-nova-$version/" -o "out/ci/OP-Nova-v$version-source.tar.gz" HEAD
git rev-parse HEAD >out/ci/COMMIT
