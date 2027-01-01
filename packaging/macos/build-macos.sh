#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

VERSION="$(grep -m1 '^version = ' crates/catcursor-studio/Cargo.toml | sed 's/version = "\(.*\)"/\1/')"
APP_NAME="Cat Cursor"
APP_BUNDLE="$ROOT/dist/$APP_NAME.app"
BUILD_TMP="$ROOT/dist/macos-assets"
DMG_OUT="$ROOT/dist/CatCursor-Universal-${VERSION}.dmg"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

if [[ -z "${TOOLCHAINS:-}" ]]; then
  METAL_TC="$(xcodebuild -showComponent MetalToolchain 2>/dev/null | awk '/Toolchain Identifier:/ {print $3; exit}')"
  if [[ -n "$METAL_TC" ]]; then
    export TOOLCHAINS="$METAL_TC"
    echo "==> Using MetalToolchain: $TOOLCHAINS"
  fi
fi

echo "==> Building Cat Cursor v${VERSION} Universal (x86_64 + arm64)..."
cargo build --release --target x86_64-apple-darwin -p catcursor-studio
cargo build --release --target aarch64-apple-darwin -p catcursor-studio

echo "==> Assembling $APP_BUNDLE..."
rm -rf "$APP_BUNDLE" "$BUILD_TMP" "$DMG_OUT"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources" "$BUILD_TMP"

lipo -create \
  "$ROOT/target/x86_64-apple-darwin/release/cat-cursor" \
  "$ROOT/target/aarch64-apple-darwin/release/cat-cursor" \
  -output "$APP_BUNDLE/Contents/MacOS/cat-cursor"
chmod +x "$APP_BUNDLE/Contents/MacOS/cat-cursor"

echo "==> Verifying Universal binary architectures..."
lipo -info "$APP_BUNDLE/Contents/MacOS/cat-cursor"

echo "==> Compiling macOS 26 Liquid Glass AppIcon.icon..."
xcrun actool "$ROOT/packaging/macos/AppIcon.icon" \
  --compile "$APP_BUNDLE/Contents/Resources" \
  --output-format human-readable-text \
  --notices --warnings --errors \
  --output-partial-info-plist "$BUILD_TMP/partial.plist" \
  --app-icon AppIcon \
  --include-all-app-icons \
  --enable-on-demand-resources NO \
  --development-region en \
  --target-device mac \
  --minimum-deployment-target 13.0 \
  --platform macosx

# Generate full multi-res AppIcon.icns via ictool + iconutil for macOS 13-15 fallback
ICTOOL="/Applications/Xcode.app/Contents/Applications/Icon Composer.app/Contents/Executables/ictool"
if [[ -x "$ICTOOL" ]]; then
  echo "==> Exporting full multi-resolution AppIcon.icns fallback via ictool..."
  ICONSET="$BUILD_TMP/AppIcon.iconset"
  mkdir -p "$ICONSET"
  "$ICTOOL" "$ROOT/packaging/macos/AppIcon.icon" \
    --export-image --output-file "$BUILD_TMP/icon_1024.png" \
    --platform macOS --rendition Default --width 1024 --height 1024 --scale 1 >/dev/null
  for spec in "icon_16x16.png:16" "icon_16x16@2x.png:32" "icon_32x32.png:32" "icon_32x32@2x.png:64" \
              "icon_128x128.png:128" "icon_128x128@2x.png:256" "icon_256x256.png:256" "icon_256x256@2x.png:512" \
              "icon_512x512.png:512"; do
    fname="${spec%%:*}"
    sz="${spec##*:}"
    sips -z "$sz" "$sz" "$BUILD_TMP/icon_1024.png" --out "$ICONSET/$fname" >/dev/null
  done
  cp "$BUILD_TMP/icon_1024.png" "$ICONSET/icon_512x512@2x.png"
  iconutil -c icns "$ICONSET" -o "$APP_BUNDLE/Contents/Resources/AppIcon.icns"
fi

cp "$ROOT/packaging/macos/Info.plist" "$APP_BUNDLE/Contents/Info.plist"
cp "$ROOT/LICENSE" "$APP_BUNDLE/Contents/Resources/LICENSE"

echo "==> Ad-hoc code signing..."
xattr -cr "$APP_BUNDLE"
codesign --force --deep --sign - "$APP_BUNDLE"
codesign --verify --deep --strict "$APP_BUNDLE"

echo "==> Rendering Retina DMG background & custom volume icon..."
swift "$ROOT/packaging/macos/render_assets.swift" \
  "$ROOT/packaging/windows/cat-cursor-logo.png" \
  "$BUILD_TMP" \
  "$VERSION" \
  "$ROOT/packaging/macos/dmg-banner.jpg"
iconutil -c icns "$BUILD_TMP/VolumeIcon.iconset" -o "$BUILD_TMP/VolumeIcon.icns"

echo "==> Packaging personalized Universal DMG with hdiutil + Finder layout..."
VOL_NAME="Cat Cursor ${VERSION}"
MOUNT_DIR="/Volumes/${VOL_NAME}"
STAGE_DIR="$BUILD_TMP/dmg-stage"
RW_DMG="$BUILD_TMP/rw.dmg"

hdiutil detach "$MOUNT_DIR" -force >/dev/null 2>&1 || true
rm -rf "$STAGE_DIR" "$RW_DMG"
mkdir -p "$STAGE_DIR/.background"
cp -R "$APP_BUNDLE" "$STAGE_DIR/Cat Cursor.app"
ln -s /Applications "$STAGE_DIR/Applications"
cp "$BUILD_TMP/dmg-background@2x.png" "$STAGE_DIR/.background/background.png"
cp "$BUILD_TMP/VolumeIcon.icns" "$STAGE_DIR/.VolumeIcon.icns"

hdiutil create \
  -volname "$VOL_NAME" \
  -srcfolder "$STAGE_DIR" \
  -fs HFS+ \
  -fsargs "-c c=64,a=16,e=16" \
  -format UDRW \
  -ov "$RW_DMG" >/dev/null

hdiutil attach -readwrite -noverify -noautoopen "$RW_DMG" >/dev/null
sleep 1

# Copy custom volume icon directly onto mounted volume root (hdiutil create -srcfolder drops it)
cp "$BUILD_TMP/VolumeIcon.icns" "$MOUNT_DIR/.VolumeIcon.icns"
# Mark custom volume icon & hide .background folder (never SetFile the .app — breaks strict codesign)
xcrun SetFile -a C "$MOUNT_DIR" || true
xcrun SetFile -a V "$MOUNT_DIR/.background" || true

osascript <<EOF
tell application "Finder"
  set bgFile to POSIX file "${MOUNT_DIR}/.background/background.png" as alias
  tell disk "${VOL_NAME}"
    open
    delay 0.5
    set w to container window
    set current view of w to icon view
    set toolbar visible of w to false
    set statusbar visible of w to false
    set the bounds of w to {200, 140, 880, 570}
    set opts to the icon view options of w
    set arrangement of opts to not arranged
    set icon size of opts to 96
    set text size of opts to 10
    set background color of opts to {0, 0, 0}
    set background picture of opts to bgFile
    set position of item "Cat Cursor.app" of w to {185, 132}
    set position of item "Applications" of w to {495, 132}
    close w
    open
    delay 0.8
    update without registering applications
    delay 1.5
    close container window
  end tell
end tell
EOF

sync
sleep 2
hdiutil detach "$MOUNT_DIR" -force >/dev/null
hdiutil convert "$RW_DMG" -format UDZO -imagekey zlib-level=9 -ov -o "$DMG_OUT" >/dev/null

rm -rf "$BUILD_TMP"
echo "==> Done! Built:"
echo "    App: $APP_BUNDLE"
echo "    DMG: $DMG_OUT"
ls -lh "$DMG_OUT"
