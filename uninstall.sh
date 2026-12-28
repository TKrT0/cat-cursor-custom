#!/usr/bin/env bash
set -euo pipefail

echo "==> Stopping Cat Cursor app and unloading KWin effect..."
pkill -x cat-cursor 2>/dev/null || true
qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect catcursor_effect 2>/dev/null || true
qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect catcursor 2>/dev/null || true
kwriteconfig6 --file kwinrc --group Plugins --key catcursorEnabled --delete 2>/dev/null || true
kwriteconfig6 --file kwinrc --group Plugins --key catcursor_effectEnabled --delete 2>/dev/null || true

echo "==> Removing installed files..."
sudo rm -f /usr/lib/qt6/plugins/kwin/effects/plugins/catcursor.so
sudo rm -f /usr/lib/qt6/plugins/kwin/effects/plugins/catcursor_effect.so
sudo rm -f /usr/bin/cat-cursor
sudo rm -f /usr/share/applications/cat-cursor.desktop
sudo rm -f /usr/share/icons/hicolor/scalable/apps/cat-cursor.svg
sudo rm -f /usr/share/icons/hicolor/32x32/apps/cat-cursor.png
sudo rm -f /usr/share/icons/hicolor/48x48/apps/cat-cursor.png
sudo rm -f /usr/share/icons/hicolor/64x64/apps/cat-cursor.png
sudo rm -f /usr/share/icons/hicolor/128x128/apps/cat-cursor.png
sudo gtk-update-icon-cache -f /usr/share/icons/hicolor 2>/dev/null || true
kbuildsycoca6 --noincremental 2>/dev/null || true

echo "Cat Cursor uninstalled completely and system cursor restored."
