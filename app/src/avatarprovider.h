#pragma once

#include <QJsonObject>
#include <QQuickImageProvider>
#include <functional>

class AvatarProvider final : public QQuickImageProvider
{
public:
    using LookupFn = std::function<QJsonObject(const QString &)>;
    explicit AvatarProvider(LookupFn lookup);

    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override;

private:
    LookupFn m_lookup;
};
