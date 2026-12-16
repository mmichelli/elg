#!/usr/bin/env bash
# Build "Note Taker.app" from the Swift package and the Rust core service.
# Run on a Mac with Xcode and Rust installed, from the repository root:
#   apps/mac/make-app.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --release -p notetaker-service -p notetaker-engine -p notetaker-engine-demo -p notetaker-mcp
scripts/build-writer.sh
swift build -c release --package-path apps/mac
APP="target/Note Taker.app/Contents"
rm -rf "target/Note Taker.app"; mkdir -p "$APP/MacOS" "$APP/Resources"
cp scripts/get-models.sh "$APP/Resources/"
# The icon, in the sizes macOS wants.
ICONS=target/NoteTaker.iconset; rm -rf "$ICONS"; mkdir -p "$ICONS"
for s in 16 32 128 256 512; do
  sips -z $s $s packaging/icons/notetaker-1024.png --out "$ICONS/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) packaging/icons/notetaker-1024.png --out "$ICONS/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Resources/NoteTaker.icns"
cp apps/mac/.build/release/NoteTaker "$APP/MacOS/NoteTaker"
cp target/release/notetaker-service target/release/notetaker-engine target/release/notetaker-engine-demo target/release/notetaker-writer target/release/notetaker-mcp "$APP/MacOS/"
cp target/release/*.dylib "$APP/MacOS/"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Note Taker</string>
<key>CFBundleIdentifier</key><string>com.github.mmichelli.NoteTaker</string>
<key>CFBundleExecutable</key><string>NoteTaker</string>
<key>CFBundleIconFile</key><string>NoteTaker</string>
<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSAudioCaptureUsageDescription</key><string>Note Taker listens to what the other people in your meeting say, to write the transcript. Audio is never saved or sent anywhere.</string>
<key>NSCalendarsFullAccessUsageDescription</key><string>Note Taker reads today's meetings so a new meeting starts with its title and people. Nothing is changed in your calendar or sent anywhere.</string>
<key>NSMicrophoneUsageDescription</key><string>Note Taker listens to your meeting to write the transcript. Audio is never saved or sent anywhere.</string>
</dict></plist>
PLIST
codesign --force --deep -s - "target/Note Taker.app"
echo "Built target/Note Taker.app"
# A disk image to hand out: open it and drag the app to Applications.
DMG=target/dmg; rm -rf "$DMG" target/NoteTaker.dmg; mkdir -p "$DMG"
cp -R "target/Note Taker.app" "$DMG/"; ln -s /Applications "$DMG/Applications"
hdiutil create -quiet -volname "Note Taker" -srcfolder "$DMG" -ov -format UDZO target/NoteTaker.dmg
echo "Built target/NoteTaker.dmg"
