# macOS Packaging & Liquid Glass Icon

Builds a Universal 2 (`arm64` + `x86_64`) **`Cat Cursor.app`** with the macOS 26 Tahoe Liquid Glass icon (**Option A — Obsidian Studio Glass**) compiled from `AppIcon.icon`, plus a personalized Retina **`.dmg`** installer matching the Windows Setup branding.

## Contents
- `AppIcon.icon/` — Apple Icon Composer layered SVG bundle (compiled by Xcode 26.5 `actool` → `Assets.car` + `AppIcon.icns` fallback).
- `Info.plist` — Bundle metadata (`com.catcursor.studio`, `CFBundleIconName = AppIcon`, `LSMinimumSystemVersion = 13.0`).
- `render_assets.swift` — Zero-dependency AppKit/CoreGraphics renderer for the Retina `@2x` DMG background and custom `.VolumeIcon.icns`.
- `build-macos.sh` — Compiles both `x86_64-apple-darwin` and `aarch64-apple-darwin`, merges via `lipo`, compiles the Liquid Glass icon, ad-hoc signs, and packages `dist/CatCursor-Universal-<version>.dmg` with `create-dmg`.
- `design-preview.html` — Offline interactive preview of the Liquid Glass icon options and `.dmg` window mockup.

## Build
```bash
chmod +x packaging/macos/build-macos.sh
./packaging/macos/build-macos.sh
```
