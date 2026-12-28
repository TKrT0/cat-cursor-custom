#pragma once

#include <QIcon>
#include <QJsonObject>

namespace IconMaker
{

/// Transparent, high-contrast character avatar for the KDE System Tray & menu items.
/// Shows open eyes + subtle green active dot when enabled, sleepy eyes + dim look when paused.
QIcon makeTrayIcon(const QJsonObject &style, bool enabled, bool muted, int size = 64);

/// Compact avatar for character picker menu items (no status dot).
QIcon makeMiniAvatar(const QJsonObject &style, int size = 28);
QImage makeMiniAvatarImage(const QJsonObject &style, int size = 64);

/// Polished rounded-squircle taskbar/window icon matching the chosen character & Studio theme.
QIcon makeWindowIcon(const QJsonObject &style, bool redLook, int size = 128);

} // namespace IconMaker
