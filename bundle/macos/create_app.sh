#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
REPO_ROOT=$(cd "$SCRIPT_DIR/../.." && pwd)

BUNDLE_ROOT=${1:-"dist/mac"}
APP_NAME="WakFocus"
APP_DIR="$BUNDLE_ROOT/$APP_NAME.app"
CONTENT="$APP_DIR/Contents"
MACOS_DIR="$CONTENT/MacOS"
RES_DIR="$CONTENT/Resources"
BIN_PATH="$REPO_ROOT/target/release/wakfocus-desktop"

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR"
mkdir -p "$RES_DIR"

cp "$BIN_PATH" "$MACOS_DIR/$APP_NAME"
cp -R "$REPO_ROOT/assets" "$RES_DIR"
cat > "$CONTENT/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>WakFocus</string>
    <key>CFBundleIdentifier</key>
    <string>com.wakfocus.desktop</string>
    <key>CFBundleVersion</key>
    <string>1.0.0</string>
    <key>CFBundleExecutable</key>
    <string>WakFocus</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSCameraUsageDescription</key>
    <string>WakFocus needs screen access to detect turns.</string>
    <key>NSMicrophoneUsageDescription</key>
    <string>WakFocus uses audio output for notifications.</string>
    <key>NSRequiresAquaSystemAppearance</key>
    <false/>
</dict>
</plist>
PLIST

cat > "$CONTENT/Resources/entitlements.plist" <<'ENT'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>com.apple.security.device.audio-input</key>
    <true/>
    <key>com.apple.security.cs.disable-library-validation</key>
    <true/>
</dict>
</plist>
ENT

echo "Bundle created at $APP_DIR"
