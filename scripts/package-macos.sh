#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-debug} != universal ]]; then
case "${1:-debug}" in
    debug) profile=debug; cargo build --locked --bin micron ;;
    release) profile=release; cargo build --release --locked --bin micron ;;
    *) echo "Usage: $0 [debug|release]" >&2; exit 2 ;;
esac
out="${CARGO_TARGET_DIR:-target}/$profile"
binary="$out/micron"
app="$out/Micron.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp -f NOTICE.txt "$app/Contents/Resources/"
cp -f "$binary" "$app/Contents/MacOS/Micron"
cp -f apps/desktop/icons/Micron.icns "$app/Contents/Resources/Micron.icns"
version=$(plutil -extract version raw apps/desktop/app.json)
identifier=$(plutil -extract id raw apps/desktop/app.json)
build=$(plutil -extract build raw apps/desktop/app.json)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>Micron</string>
    <key>CFBundleDisplayName</key><string>Micron</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleExecutable</key><string>Micron</string>
    <key>CFBundleIdentifier</key><string>$identifier</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$build</string>
    <key>CFBundleIconFile</key><string>Micron.icns</string>
    <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
if [ -n "${MICRON_SIGN_IDENTITY:-}" ]; then
    codesign --force --options runtime --timestamp --sign "$MICRON_SIGN_IDENTITY" "$app"
else
    codesign --force --sign - --timestamp=none "$app"
fi
codesign --verify --strict "$app"
# Bare Mach-O executables have no bundle metadata. Set their Finder icon too.
swift - "$binary" <<'SWIFT'
import AppKit
let path = URL(fileURLWithPath: CommandLine.arguments[1]).path
guard let icon = NSImage(contentsOfFile: "apps/desktop/icons/Micron.icns"),
      NSWorkspace.shared.setIcon(icon, forFile: path, options: []) else {
    fatalError("Cannot set executable icon")
}
SWIFT
echo "$app"
exit 0
fi
version=$(python3 -c 'import json;print(json.load(open("apps/desktop/nsh.json"))["version"])')
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo +stable build --locked --release -p micron --target aarch64-apple-darwin --target x86_64-apple-darwin
bundle=target/Micron.app/Contents
mkdir -p "$bundle/MacOS" "$bundle/Resources"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/micron -output "$bundle/MacOS/micron"
for arch in arm64 x86_64; do
    lipo "$bundle/MacOS/micron" -verify_arch "$arch"
done
cp NOTICE.txt apps/desktop/icons/Micron.icns "$bundle/Resources/"
python3 - "$version" <<'PY'
import plistlib,sys
with open('target/Micron.app/Contents/Info.plist','wb') as f:
    plistlib.dump(dict(CFBundleName='Micron',CFBundleExecutable='micron',CFBundleIdentifier='app.micron.editor',CFBundleIconFile='Micron.icns',CFBundlePackageType='APPL',CFBundleVersion=sys.argv[1],CFBundleShortVersionString=sys.argv[1],LSMinimumSystemVersion='13.0',NSHighResolutionCapable=True),f)
PY
codesign --force --sign - target/Micron.app
codesign --verify --strict target/Micron.app
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | "$bundle/MacOS/micron" --mcp | grep 'editor_comment' >/dev/null
ditto -c -k --keepParent target/Micron.app "target/Micron-$version-macOS-Universal.zip"
shasum -a 256 "target/Micron-$version-macOS-Universal.zip"
