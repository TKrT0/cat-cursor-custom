#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."

echo "==> 1/2 Building and testing Rust workspace (catcursor-core + GPUI cat-cursor Studio)..."
cargo test --release --workspace
cargo build --release --workspace

BUILD_KWIN=0
if [[ "${1:-}" != "--wlroots" ]] && command -v cmake >/dev/null 2>&1 && pkg-config --exists kwin 2>/dev/null; then
    echo "==> 2/2 Building KWin 6 effect plugin (catcursor_effect.so)..."
    cmake -B build-kwin -S platforms/linux/kwin-effect -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
    cmake --build build-kwin -j"$(nproc)"
    BUILD_KWIN=1
else
    echo "==> 2/2 Skipping KWin 6 plugin (wlroots / wlr-layer-shell mode)."
fi

if [[ "${1:-}" == "--install" ]]; then
    echo "==> Stopping previous Cat Cursor instances and unloading active KWin effect..."
    pkill -x cat-cursor 2>/dev/null || true
    qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect catcursor 2>/dev/null || true
    qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect catcursor_effect 2>/dev/null || true
    kwriteconfig6 --file kwinrc --group Plugins --key catcursorEnabled --delete 2>/dev/null || true

    echo "==> Installing KWin plugin, GPUI cat-cursor binary, icons, and desktop entry..."
    if [[ "$BUILD_KWIN" == "1" ]]; then
        sudo rm -f /usr/lib/qt6/plugins/kwin/effects/plugins/catcursor.so
        sudo cmake --install build-kwin
    fi
    sudo install -Dm755 target/release/cat-cursor /usr/bin/cat-cursor
    sudo install -Dm644 packaging/linux/cat-cursor.desktop /usr/share/applications/cat-cursor.desktop
    sudo install -Dm644 packaging/linux/cat-cursor.svg /usr/share/icons/hicolor/scalable/apps/cat-cursor.svg
    if command -v rsvg-convert >/dev/null 2>&1; then
        for sz in 32 48 64 128; do
            tmp_png="/tmp/cat-cursor-${sz}.png"
            rsvg-convert -w "$sz" -h "$sz" packaging/linux/cat-cursor.svg -o "$tmp_png"
            sudo install -Dm644 "$tmp_png" "/usr/share/icons/hicolor/${sz}x${sz}/apps/cat-cursor.png"
            rm -f "$tmp_png"
        done
    fi
    sudo gtk-update-icon-cache -f /usr/share/icons/hicolor 2>/dev/null || true
    kbuildsycoca6 --noincremental 2>/dev/null || true
    echo ""
    echo "Installed successfully (GPUI Studio + KWin 6 effect)."
    echo "Run 'cat-cursor' to open the Studio; quitting from the tray restores your system cursor."
else
    echo ""
    echo "Build complete:"
    echo "  - KWin effect: build-kwin/bin/kwin/effects/plugins/catcursor_effect.so"
    echo "  - GPUI Studio: target/release/cat-cursor"
    echo "Run './build.sh --install' to install system-wide or './scripts/linux/uninstall.sh' to remove."
fi
