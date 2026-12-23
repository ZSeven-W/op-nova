#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export FORGE_HOME="$(mktemp -d)"
export MACOSX_DEPLOYMENT_TARGET=14.0
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$PWD=/src"
mkdir -p out/ci
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
scripts/prepare.sh
cargo fmt --check
cargo test --release --locked --no-run
# GitHub's virtual Mac runners do not necessarily expose a Metal adapter.
cargo test --release --locked -- --skip interactive_workspace --skip focus_and_project_menu --skip design_first_layout_and_harnesses
scripts/bundle.sh
app="out/OP Forge.app"
bin="$app/Contents/MacOS/op-forge"
test -s "$app/Contents/Resources/ForgePlayer.exe"
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
codesign --verify --strict --deep "$app"
python3 scripts/integration.py "$bin"
python3 scripts/check-dispatch.py "$bin"
node scripts/check-runtime.cjs "$bin"
python3 scripts/build-samples.py --binary "$bin" --output out/ci --gallery
cp out/OP-Forge-macOS-arm64.zip "out/ci/OP-Forge-v$version-macOS-arm64.zip"
git archive --format=tar.gz --prefix="op-forge-$version/" -o "out/ci/OP-Forge-v$version-source.tar.gz" HEAD
clang -std=c11 -O2 -DTEST_PLAYER native/windows.c -o out/replay
for exe in out/ci/*.exe;do out/replay "$exe";done
for archive in out/ci/Orbital*.zip;do unzip -tq "$archive"; done
git rev-parse HEAD >out/ci/COMMIT
