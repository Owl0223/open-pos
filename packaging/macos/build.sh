#!/usr/bin/env bash
# Build the macOS app and disk image:
#   dist/RunicDevs-Open-POS-<version>-macos-universal.dmg
#
# The .dmg holds "RunicDevs Open POS.app" and an Applications shortcut: drag to
# install, drag to the Bin to uninstall. The app is a small native menu-bar
# wrapper that runs the bundled server while it's open. No installer, no admin
# password, nothing outside the app except the user's data and log:
#   ~/Library/Application Support/RunicDevs Open POS/
#   ~/Library/Logs/RunicDevs Open POS.log
# Also produces a portable .tar.gz of the universal server binary.
#
# Usage: packaging/macos/build.sh            (from the repo root)
# Needs: Xcode command line tools, rustup targets aarch64-apple-darwin and
#        x86_64-apple-darwin.
# Optional: MACOS_SIGN_IDENTITY="Developer ID Application: …" to sign for
#           distribution (otherwise the app is ad-hoc signed).
set -euo pipefail

cd "$(dirname "$0")/../.."
ROOT="$PWD"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APP="RunicDevs Open POS"
ID="com.runicdevs.openpos"
OUT="$ROOT/dist"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"

echo "==> Server (universal)"
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
lipo -create -output "$WORK/open-pos" \
  target/aarch64-apple-darwin/release/open-pos \
  target/x86_64-apple-darwin/release/open-pos

echo "==> Menu-bar app (universal)"
for arch in arm64 x86_64; do
  swiftc -O -swift-version 5 -target "$arch-apple-macos13" \
    -framework AppKit -framework ServiceManagement \
    packaging/macos/app/main.swift -o "$WORK/launcher-$arch"
done
lipo -create -output "$WORK/launcher" "$WORK/launcher-arm64" "$WORK/launcher-x86_64"

echo "==> App bundle"
BUNDLE="$WORK/dmg/$APP.app"
install -d "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources"
install -m 0755 "$WORK/launcher" "$BUNDLE/Contents/MacOS/$APP"
install -m 0755 "$WORK/open-pos" "$BUNDLE/Contents/MacOS/open-pos"
cp packaging/icons/AppIcon.icns "$BUNDLE/Contents/Resources/AppIcon.icns"
cat > "$BUNDLE/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$APP</string>
  <key>CFBundleDisplayName</key><string>$APP</string>
  <key>CFBundleIdentifier</key><string>$ID</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleExecutable</key><string>$APP</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.business</string>
  <!-- The app checks its own server over plain http on localhost. -->
  <key>NSAppTransportSecurity</key>
  <dict><key>NSAllowsLocalNetworking</key><true/></dict>
  <key>NSHumanReadableCopyright</key><string>© RunicDevs. MIT licensed.</string>
</dict>
</plist>
PLIST

if [[ -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  codesign --force --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY" "$BUNDLE/Contents/MacOS/open-pos"
  codesign --force --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY" "$BUNDLE"
else
  codesign --force --sign - "$BUNDLE/Contents/MacOS/open-pos"
  codesign --force --sign - "$BUNDLE"
fi
codesign --verify --strict "$BUNDLE"

echo "==> Disk image"
ln -s /Applications "$WORK/dmg/Applications"
DMG="$OUT/RunicDevs-Open-POS-$VERSION-macos-universal.dmg"
rm -f "$DMG"
hdiutil create -quiet -volname "$APP" -srcfolder "$WORK/dmg" -fs HFS+ -format UDZO -ov "$DMG"

echo "==> Portable archive"
TARDIR="$WORK/open-pos-$VERSION-macos-universal"
mkdir -p "$TARDIR"
cp "$WORK/open-pos" README.md LICENSE "$TARDIR/"
tar -C "$WORK" -czf "$OUT/open-pos-$VERSION-macos-universal.tar.gz" "$(basename "$TARDIR")"

rm -f "$OUT"/RunicDevs-Open-POS-*-macos-universal.pkg
echo
ls -lh "$OUT"/*"$VERSION"*macos*
