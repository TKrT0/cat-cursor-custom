#pragma once

#include "kwinbridge.h"
#include "soundengine.h"

#include <QIcon>
#include <QJsonObject>
#include <QObject>
#include <QVariantList>
#include <QVariantMap>

struct AppSettings {
    QString selectedId = QStringLiteral("midnight");
    bool enabled = true;
    double size = 72.0;
    double opacity = 1.0;
    int hidePointerMode = 1; // 0=show, 1=smart (arrow only, default), 2=always
    bool showDot = true;
    bool hideTyping = true;
    bool allowSleep = true;
    bool windowReactions = true;
    bool sounds = true;
    double soundVolume = 0.5;
    uint toy = 2; // Yarn
    QString language; // "" = auto
    bool redLook = true;
    bool darkMode = true;
};

class StudioController : public QObject
{
    Q_OBJECT

    // Master & theme state
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY settingsChanged)
    Q_PROPERTY(bool darkMode READ darkMode WRITE setDarkMode NOTIFY settingsChanged)
    Q_PROPERTY(bool redLook READ redLook WRITE setRedLook NOTIFY settingsChanged)
    Q_PROPERTY(QString language READ language WRITE setLanguage NOTIFY languageChanged)
    Q_PROPERTY(int langRevision READ langRevision NOTIFY languageChanged)
    Q_PROPERTY(QVariantList languageOptions READ languageOptions NOTIFY languageChanged)

    // Cursor & behavior settings
    Q_PROPERTY(double cursorSize READ cursorSize WRITE setCursorSize NOTIFY settingsChanged)
    Q_PROPERTY(double cursorOpacity READ cursorOpacity WRITE setCursorOpacity NOTIFY settingsChanged)
    Q_PROPERTY(int hidePointerMode READ hidePointerMode WRITE setHidePointerMode NOTIFY settingsChanged)
    Q_PROPERTY(bool showDot READ showDot WRITE setShowDot NOTIFY settingsChanged)
    Q_PROPERTY(bool hideTyping READ hideTyping WRITE setHideTyping NOTIFY settingsChanged)
    Q_PROPERTY(bool allowSleep READ allowSleep WRITE setAllowSleep NOTIFY settingsChanged)
    Q_PROPERTY(bool windowReactions READ windowReactions WRITE setWindowReactions NOTIFY settingsChanged)
    Q_PROPERTY(int toyId READ toyId WRITE setToyId NOTIFY settingsChanged)
    Q_PROPERTY(bool soundsEnabled READ soundsEnabled WRITE setSoundsEnabled NOTIFY settingsChanged)
    Q_PROPERTY(double soundVolume READ soundVolume WRITE setSoundVolume NOTIFY settingsChanged)

    // Selected style & gallery
    Q_PROPERTY(QString selectedId READ selectedId NOTIFY styleChanged)
    Q_PROPERTY(bool isCurrentBuiltin READ isCurrentBuiltin NOTIFY styleChanged)
    Q_PROPERTY(QVariantMap currentStyleMap READ currentStyleMap NOTIFY styleChanged)
    Q_PROPERTY(QString currentStyleJson READ currentStyleJson NOTIFY styleChanged)
    Q_PROPERTY(QString currentSaysText READ currentSaysText NOTIFY styleChanged)
    Q_PROPERTY(QString currentDisplayName READ currentStyleDisplayName NOTIFY styleChanged)
    Q_PROPERTY(QVariantList styleList READ styleList NOTIFY styleListChanged)
    Q_PROPERTY(int avatarRevision READ avatarRevision NOTIFY styleChanged)

    // KWin runtime status
    Q_PROPERTY(bool kwinLoaded READ kwinLoaded NOTIFY kwinStatusChanged)
    Q_PROPERTY(bool kwinOutdated READ kwinOutdated NOTIFY kwinStatusChanged)
    Q_PROPERTY(QString kwinDebug READ kwinDebug NOTIFY kwinStatusChanged)

public:
    StudioController(KWinBridge *bridge, SoundEngine *sound, QObject *parent = nullptr);
    ~StudioController() override;

    const AppSettings &settings() const { return m_settings; }
    QJsonObject styleById(const QString &id) const;
    QJsonObject currentStyle() const;
    QList<QJsonObject> allStyles() const;
    QString currentStyleDisplayName() const;
    QIcon currentTrayIcon() const;
    QIcon currentWindowIcon() const;

    // Property getters
    bool enabled() const { return m_settings.enabled; }
    bool darkMode() const { return m_settings.darkMode; }
    bool redLook() const { return m_settings.redLook; }
    QString language() const { return m_settings.language; }
    int langRevision() const { return m_langRevision; }
    QVariantList languageOptions() const;

    double cursorSize() const { return m_settings.size; }
    double cursorOpacity() const { return m_settings.opacity; }
    int hidePointerMode() const { return m_settings.hidePointerMode; }
    bool showDot() const { return m_settings.showDot; }
    bool hideTyping() const { return m_settings.hideTyping; }
    bool allowSleep() const { return m_settings.allowSleep; }
    bool windowReactions() const { return m_settings.windowReactions; }
    int toyId() const { return static_cast<int>(m_settings.toy); }
    bool soundsEnabled() const { return m_settings.sounds; }
    double soundVolume() const { return m_settings.soundVolume; }

    QString selectedId() const { return m_settings.selectedId; }
    bool isCurrentBuiltin() const { return isBuiltinId(m_settings.selectedId); }
    QVariantMap currentStyleMap() const;
    QString currentStyleJson() const;
    QString currentSaysText() const;
    QVariantList styleList() const;
    int avatarRevision() const { return m_avatarRevision; }

    bool kwinLoaded() const { return m_kwinLoaded; }
    bool kwinOutdated() const { return m_kwinOutdated; }
    QString kwinDebug() const { return m_kwinDebug; }

    // Property setters
    void setEnabled(bool on);
    void setDarkMode(bool dark);
    void setRedLook(bool red);
    void setLanguage(const QString &langId);
    void setCursorSize(double percent);
    void setCursorOpacity(double opacity);
    void setHidePointerMode(int mode);
    void setShowDot(bool on);
    void setHideTyping(bool on);
    void setAllowSleep(bool on);
    void setWindowReactions(bool on);
    void setToyId(int id);
    void setSoundsEnabled(bool on);
    void setSoundVolume(double vol);

    // Invokable actions from QML & tray
    Q_INVOKABLE QString trText(const QString &key, const QString &fallback) const;
    Q_INVOKABLE void toggleEnabled();
    Q_INVOKABLE void selectStyle(const QString &id);
    Q_INVOKABLE void setStyleField(const QString &field, const QVariant &value);
    Q_INVOKABLE void pickColor(const QString &field);
    Q_INVOKABLE void chooseCustomImage();
    Q_INVOKABLE void clearCustomImage();
    Q_INVOKABLE void surpriseMe();
    Q_INVOKABLE void duplicateCurrent();
    Q_INVOKABLE void deleteCurrent();
    Q_INVOKABLE void toggleYarn();
    Q_INVOKABLE void triggerMeow();
    Q_INVOKABLE void playStageSound(int actId, int animalId);
    Q_INVOKABLE void applyAllToKWin();
    Q_INVOKABLE void refreshKWinStatus();
    Q_INVOKABLE void saveAll() const;
    Q_INVOKABLE void requestQuit();

Q_SIGNALS:
    void settingsChanged();
    void languageChanged();
    void styleChanged();
    void styleListChanged();
    void kwinStatusChanged();
    void trayStateChanged();
    void quitRequested();

private:
    QString configDir() const;
    void loadBuiltins();
    void loadSaved();
    bool isBuiltinId(const QString &id) const;
    void editCurrentStyle(const std::function<void(QJsonObject &)> &fn);
    void pushStyleToKWin();

    KWinBridge *m_bridge = nullptr;
    SoundEngine *m_sound = nullptr;
    AppSettings m_settings;

    QList<QJsonObject> m_builtins;
    QList<QJsonObject> m_customs;
    int m_langRevision = 0;
    int m_avatarRevision = 1;

    bool m_kwinLoaded = false;
    bool m_kwinOutdated = false;
    QString m_kwinDebug;
};
