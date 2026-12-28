#pragma once

#include <QDBusInterface>
#include <QObject>
#include <QString>
#include <memory>

class KWinBridge : public QObject
{
    Q_OBJECT
public:
    explicit KWinBridge(QObject *parent = nullptr);
    ~KWinBridge() override;

    bool loadEffect();
    void unloadEffect();
    bool isEffectLoaded() const;
    QString debugState() const;

    void setEnabled(bool enabled);
    void setStyleJson(const QString &json);
    void setSaysText(const QString &says);
    void setSize(double percent);
    void setOpacity(double opacity);
    void setHidePointerMode(int mode);
    void setShowDot(bool show);
    void setHideTyping(bool hide);
    void setAllowSleep(bool allow);
    void setWindowReactions(bool enabled);
    void setToy(uint toyId);
    void setLookRed(bool red);
    void toggleYarn();
    bool hasYarn() const;
    void triggerMeow(double loudness);

Q_SIGNALS:
    void soundCueReceived(int actId, int animalId);

private Q_SLOTS:
    void onSoundCue(int actId, int animalId);

private:
    void callCat(const QString &method, const QList<QVariant> &args = {});
    bool m_loadedByUs = false;
};
