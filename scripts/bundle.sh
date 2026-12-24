#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/prepare.sh
version=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)
test -n "$version"
export MACOSX_DEPLOYMENT_TARGET=14.0
test "$(uname -m)" = arm64 || { echo "Apple silicon is required." >&2; exit 1; }
cargo build --release --locked
binary=target/release/op-nova
app="out/OP Nova.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" out/Nova.iconset
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/nova.png --out "out/Nova.iconset/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" assets/nova.png --out "out/Nova.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns out/Nova.iconset -o "$app/Contents/Resources/Nova.icns"
cp "$binary" "$app/Contents/MacOS/op-nova.tmp"
mv "$app/Contents/MacOS/op-nova.tmp" "$app/Contents/MacOS/op-nova"
ln -sfn op-nova "$app/Contents/MacOS/op-forge"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>op-nova</string>
<key>CFBundleIconFile</key><string>Nova.icns</string>
<key>CFBundleName</key><string>OP Nova</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleLocalizations</key><array><string>en</string><string>zh-Hans</string></array>
<key>CFBundleIdentifier</key><string>studio.opforge.editor</string>
<key>CFBundleVersion</key><string>4</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
cp LICENSE THIRD_PARTY_NOTICES.txt "$app/Contents/Resources/"
cp .deps/op/LICENSE "$app/Contents/Resources/LICENSE-OP"
cp .deps/op/vendor/jian/LICENSE "$app/Contents/Resources/LICENSE-Jian"
# Bundle a generic native player. Source builds can also compile it at export time.
zig="${OP_NOVA_ZIG:-${FORGE_ZIG:-$(command -v zig || true)}}"
if [[ -s out/players/NovaPlayer-linux-x64 ]]; then
    cp out/players/NovaPlayer-linux-x64 "$app/Contents/Resources/"
fi
if [[ -s out/players/NovaPlayer.exe ]]; then
    cp out/players/NovaPlayer.exe "$app/Contents/Resources/"
elif [[ -n "$zig" ]]; then
    /bin/bash native/windows.sh "$zig" native/windows.c "$app/Contents/Resources/NovaPlayer.exe"
else
    echo "Windows export will need Zig on the destination Mac." >&2
fi
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --norsrc --noextattr --keepParent "$app" out/OP-Nova-macOS-arm64.zip
