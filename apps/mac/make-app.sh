#!/usr/bin/env bash
# Build "Elg.app" from the Swift package and the Rust core service.
# Run on a Mac with Xcode and Rust installed, from the repository root:
#   apps/mac/make-app.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
# The app needs macOS 14.6.  Saying so here also lets the checker link with
# the ONNX Runtime it bundles, which is built for 13.4 and later.
export MACOSX_DEPLOYMENT_TARGET=14.6
cargo build --release -p elg-service -p elg-engine -p elg-engine-demo -p elg-mcp -p elg-checker
scripts/build-writer.sh
swift build -c release --package-path apps/mac
APP="target/Elg.app/Contents"
rm -rf "target/Elg.app"; mkdir -p "$APP/MacOS" "$APP/Resources"
cp scripts/get-models.sh "$APP/Resources/"
# The icon, in the sizes macOS wants.
ICONS=target/Elg.iconset; rm -rf "$ICONS"; mkdir -p "$ICONS"
for s in 16 32 128 256 512; do
  sips -z $s $s packaging/icons/elg-1024.png --out "$ICONS/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) packaging/icons/elg-1024.png --out "$ICONS/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Resources/Elg.icns"
cp apps/mac/.build/release/Elg "$APP/MacOS/Elg"
cp target/release/elg-service target/release/elg-engine target/release/elg-engine-demo target/release/elg-writer target/release/elg-mcp target/release/elg-checker "$APP/MacOS/"
cp target/release/*.dylib "$APP/MacOS/"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Elg</string>
<key>CFBundleIdentifier</key><string>com.github.mmichelli.Elg</string>
<key>CFBundleExecutable</key><string>Elg</string>
<key>CFBundleIconFile</key><string>Elg</string>
<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAudioCaptureUsageDescription</key><string>Elg listens to what the other people in your meeting say, to write the transcript. Audio is never saved or sent anywhere.</string>
<key>NSCalendarsFullAccessUsageDescription</key><string>Elg reads today's meetings so a new meeting starts with its title and people. Nothing is changed in your calendar or sent anywhere.</string>
<key>NSMicrophoneUsageDescription</key><string>Elg listens to your meeting to write the transcript. Audio is never saved or sent anywhere.</string>
</dict></plist>
PLIST
codesign --force --deep -s - "target/Elg.app"
echo "Built target/Elg.app"
# A disk image to hand out: open it and drag the app to Applications.
DMG=target/dmg; rm -rf "$DMG" target/Elg.dmg; mkdir -p "$DMG"
cp -R "target/Elg.app" "$DMG/"; ln -s /Applications "$DMG/Applications"
hdiutil create -quiet -volname "Elg" -srcfolder "$DMG" -ov -format UDZO target/Elg.dmg
echo "Built target/Elg.dmg"
