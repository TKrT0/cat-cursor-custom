#include "avatarprovider.h"
#include "iconmaker.h"

#include <algorithm>

AvatarProvider::AvatarProvider(LookupFn lookup)
    : QQuickImageProvider(QQuickImageProvider::Image)
    , m_lookup(std::move(lookup))
{
}

QImage AvatarProvider::requestImage(const QString &id, QSize *size, const QSize &requestedSize)
{
    // Strip optional "?v=..." cache-buster query string
    const int qIdx = id.indexOf(QLatin1Char('?'));
    const QString styleId = (qIdx >= 0) ? id.left(qIdx) : id;
    const int px = std::clamp(requestedSize.width() > 0 ? requestedSize.width() : 64, 24, 256);

    const QJsonObject st = m_lookup ? m_lookup(styleId) : QJsonObject();
    const QImage img = IconMaker::makeMiniAvatarImage(st, px);
    if (size) {
        *size = img.size();
    }
    return img;
}
