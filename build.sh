#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

echo "==> 1/3 Building and testing Rust core (catcursor-core)..."
cargo test --release
cargo build --release

echo "==> 2/3 Building KWin 6 effect plugin (catcursor_effect.so)..."
cmake -B build-kwin -S kwin-effect -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build-kwin -j"$(nproc)"

echo "==> 3/3 Building Cat Cursor Studio & Companion App (cat-cursor)..."
cmake -B build-app -S app -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build-app -j"$(nproc)"

if [[ "${1:-}" == "--install" ]]; then
    echo "==> Stopping previous Cat Cursor instances and unloading active KWin effect..."
    pkill -x cat-cursor 2>/dev/null || true
    qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect catcursor 2>/dev/null || true
    qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect catcursor_effect 2>/dev/null || true
    kwriteconfig6 --file kwinrc --group Plugins --key catcursorEnabled --delete 2>/dev/null || true

    echo "==> Installing KWin plugin, cat-cursor binary, icons, and desktop entry..."
    sudo rm -f /usr/lib/qt6/plugins/kwin/effects/plugins/catcursor.so
    sudo cmake --install build-kwin
    sudo cmake --install build-app
    sudo install -Dm644 packaging/cat-cursor.desktop /usr/share/applications/cat-cursor.desktop
    sudo install -Dm644 packaging/cat-cursor.svg /usr/share/icons/hicolor/scalable/apps/cat-cursor.svg
    if command -v rsvg-convert >/dev/null 2>&1; then
        for sz in 32 48 64 128; do
            tmp_png="/tmp/cat-cursor-${sz}.png"
            rsvg-convert -w "$sz" -h "$sz" packaging/cat-cursor.svg -o "$tmp_png"
            sudo install -Dm644 "$tmp_png" "/usr/share/icons/hicolor/${sz}x${sz}/apps/cat-cursor.png"
            rm -f "$tmp_png"
        done
    fi
    sudo gtk-update-icon-cache -f /usr/share/icons/hicolor 2>/dev/null || true
    kbuildsycoca6 --noincremental 2>/dev/null || true
    echo ""
    echo "Installed successfully (the effect is not enabled by default on login)."
    echo "Run 'cat-cursor' to open the Studio and activate your companion; quitting from the tray restores your system cursor."
else
    echo ""
    echo "Build complete:"
    echo "  - KWin effect: build-kwin/bin/kwin/effects/plugins/catcursor_effect.so"
    echo "  - Studio App:  build-app/cat-cursor"
    echo "Run './build.sh --install' to install system-wide or './uninstall.sh' to remove."
fi
