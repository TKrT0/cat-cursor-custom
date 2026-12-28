#include "kwinbridge.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusReply>

namespace
{
const QString kService = QStringLiteral("org.kde.KWin");
const QString kEffectsPath = QStringLiteral("/Effects");
const QString kEffectsIface = QStringLiteral("org.kde.kwin.Effects");
const QString kEffectId = QStringLiteral("catcursor_effect");
const QString kLegacyEffectId = QStringLiteral("catcursor");
const QString kCatPath = QStringLiteral("/CatCursor");
const QString kCatIface = QStringLiteral("org.kde.kwin.CatCursor");
} // namespace

KWinBridge::KWinBridge(QObject *parent)
    : QObject(parent)
{
    QDBusConnection::sessionBus().connect(
        kService,
        kCatPath,
        kCatIface,
        QStringLiteral("soundCue"),
        this,
        SLOT(onSoundCue(int,int)));
}

KWinBridge::~KWinBridge()
{
    if (m_loadedByUs) {
        unloadEffect();
    }
}

bool KWinBridge::isEffectLoaded() const
{
    QDBusMessage msg = QDBusMessage::createMethodCall(kService, kEffectsPath, kEffectsIface, QStringLiteral("isEffectLoaded"));
    msg << kEffectId;
    QDBusReply<bool> reply = QDBusConnection::sessionBus().call(msg);
    return reply.isValid() && reply.value();
}

QString KWinBridge::debugState() const
{
    QDBusMessage msg = QDBusMessage::createMethodCall(kService, kCatPath, kCatIface, QStringLiteral("debugState"));
    QDBusReply<QString> reply = QDBusConnection::sessionBus().call(msg);
    return reply.isValid() ? reply.value() : QString();
}

bool KWinBridge::loadEffect()
{
    // Unload any legacy cached catcursor plugin from an earlier install before loading the new one
    {
        QDBusMessage chk = QDBusMessage::createMethodCall(kService, kEffectsPath, kEffectsIface, QStringLiteral("isEffectLoaded"));
        chk << kLegacyEffectId;
        QDBusReply<bool> legacyLoaded = QDBusConnection::sessionBus().call(chk);
        if (legacyLoaded.isValid() && legacyLoaded.value()) {
            QDBusMessage un = QDBusMessage::createMethodCall(kService, kEffectsPath, kEffectsIface, QStringLiteral("unloadEffect"));
            un << kLegacyEffectId;
            QDBusConnection::sessionBus().call(un);
        }
    }

    QDBusMessage msg = QDBusMessage::createMethodCall(kService, kEffectsPath, kEffectsIface, QStringLiteral("loadEffect"));
    msg << kEffectId;
    QDBusReply<bool> reply = QDBusConnection::sessionBus().call(msg);
    const bool ok = (reply.isValid() && reply.value()) || isEffectLoaded();
    if (ok) {
        m_loadedByUs = true;
    }
    return ok;
}

void KWinBridge::unloadEffect()
{
    for (const QString &id : {kEffectId, kLegacyEffectId}) {
        QDBusMessage msg = QDBusMessage::createMethodCall(kService, kEffectsPath, kEffectsIface, QStringLiteral("unloadEffect"));
        msg << id;
        QDBusConnection::sessionBus().call(msg);
    }
    m_loadedByUs = false;
}

void KWinBridge::callCat(const QString &method, const QList<QVariant> &args)
{
    QDBusMessage msg = QDBusMessage::createMethodCall(kService, kCatPath, kCatIface, method);
    if (!args.isEmpty()) {
        msg.setArguments(args);
    }
    QDBusConnection::sessionBus().asyncCall(msg);
}

void KWinBridge::setEnabled(bool enabled)
{
    if (enabled && !isEffectLoaded()) {
        loadEffect();
    }
    callCat(QStringLiteral("setEnabled"), {enabled});
}

void KWinBridge::setStyleJson(const QString &json)
{
    callCat(QStringLiteral("setStyleJson"), {json});
}

void KWinBridge::setSaysText(const QString &says)
{
    callCat(QStringLiteral("setSaysText"), {says});
}

void KWinBridge::setSize(double percent)
{
    callCat(QStringLiteral("setSize"), {percent});
}

void KWinBridge::setOpacity(double opacity)
{
    callCat(QStringLiteral("setOpacity"), {opacity});
}

void KWinBridge::setHidePointerMode(int mode)
{
    callCat(QStringLiteral("setHidePointerMode"), {mode});
}

void KWinBridge::setShowDot(bool show)
{
    callCat(QStringLiteral("setShowDot"), {show});
}

void KWinBridge::setHideTyping(bool hide)
{
    callCat(QStringLiteral("setHideTyping"), {hide});
}

void KWinBridge::setAllowSleep(bool allow)
{
    callCat(QStringLiteral("setAllowSleep"), {allow});
}

void KWinBridge::setWindowReactions(bool enabled)
{
    callCat(QStringLiteral("setWindowReactions"), {enabled});
}

void KWinBridge::setToy(uint toyId)
{
    callCat(QStringLiteral("setToy"), {toyId});
}

void KWinBridge::setLookRed(bool red)
{
    callCat(QStringLiteral("setLookRed"), {red});
}

void KWinBridge::toggleYarn()
{
    callCat(QStringLiteral("toggleYarn"));
}

bool KWinBridge::hasYarn() const
{
    QDBusMessage msg = QDBusMessage::createMethodCall(kService, kCatPath, kCatIface, QStringLiteral("hasYarn"));
    QDBusReply<bool> reply = QDBusConnection::sessionBus().call(msg);
    return reply.isValid() && reply.value();
}

void KWinBridge::triggerMeow(double loudness)
{
    callCat(QStringLiteral("triggerMeow"), {loudness});
}

void KWinBridge::onSoundCue(int actId, int animalId)
{
    Q_EMIT soundCueReceived(actId, animalId);
}
