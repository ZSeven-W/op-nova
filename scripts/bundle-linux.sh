#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/prepare.sh
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
cargo build --locked --release
app=out/linux/op-nova
mkdir -p "$app/Resources"
install -m755 target/release/op-nova "$app/op-nova"
cp out/players/NovaPlayer{.exe,-linux-x64} "$app/Resources/"
cp LICENSE THIRD_PARTY_NOTICES.txt assets/nova.png "$app/Resources/"
cp .deps/op/LICENSE "$app/Resources/LICENSE-OP"
cp .deps/op/vendor/jian/LICENSE "$app/Resources/LICENSE-Jian"
tar -C out/linux -czf "out/linux/OP-Nova-v$version-Linux-x64.tar.gz" op-nova
