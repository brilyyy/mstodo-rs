#!/bin/sh
# Builds dist/mstodo-VERSION-macos-ARCH.dmg: an unsigned mstodo.app on this Mac's architecture.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
out=dist/mstodo-$version-macos-$arch.dmg
app=dist/stage-mac/mstodo.app

cargo build --release --locked -p mstodo-ui -p mstodo-mcp
rm -rf dist/stage-mac && mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/mstodo "$app/Contents/MacOS/mstodo"
cp target/release/mstodo-mcp "$app/Contents/MacOS/mstodo-mcp"

# The icon has a transparent margin already (Apple's icon grid), so it only needs the sizes.
set=dist/stage-mac/mstodo.iconset
mkdir -p "$set"
for s in 16 32 128 256 512; do
  sips -z $s $s crates/mstodo-ui/assets/mstodo-dock.png --out "$set/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) crates/mstodo-ui/assets/mstodo-dock.png --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/mstodo.icns"
rm -rf "$set"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>mstodo</string>
  <key>CFBundleDisplayName</key><string>mstodo</string>
  <key>CFBundleIdentifier</key><string>dev.v0idbr.mstodo-rs</string>
  <key>CFBundleExecutable</key><string>mstodo</string>
  <key>CFBundleIconFile</key><string>mstodo</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST

# Ad-hoc signature: without any, Apple Silicon refuses to run the binary after a download.
codesign --force --deep --sign - "$app"
ln -s /Applications dist/stage-mac/Applications
rm -f "$out"
hdiutil create -quiet -volname mstodo -srcfolder dist/stage-mac -ov -format UDZO "$out"
rm -rf dist/stage-mac
echo "$out"
