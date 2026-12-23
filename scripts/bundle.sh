#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/prepare.sh
version=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)
test -n "$version"
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo build --release --locked
app="out/OP Forge.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" out/Forge.iconset
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/forge.png --out "out/Forge.iconset/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" assets/forge.png --out "out/Forge.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns out/Forge.iconset -o "$app/Contents/Resources/Forge.icns"
cp target/release/op-forge "$app/Contents/MacOS/op-forge.tmp"
mv "$app/Contents/MacOS/op-forge.tmp" "$app/Contents/MacOS/op-forge"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>op-forge</string>
<key>CFBundleIconFile</key><string>Forge.icns</string>
<key>CFBundleName</key><string>OP Forge</string>
<key>CFBundleIdentifier</key><string>studio.opforge.editor</string>
<key>CFBundleVersion</key><string>2</string>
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
zig="${FORGE_ZIG:-$(command -v zig || true)}"
if [[ -n "$zig" ]]; then
    /bin/bash native/windows.sh "$zig" native/windows.c "$app/Contents/Resources/ForgePlayer.exe"
else
    echo "Windows export will need Zig on the destination Mac." >&2
fi
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --norsrc --noextattr --keepParent "$app" out/OP-Forge-macOS-arm64.zip
