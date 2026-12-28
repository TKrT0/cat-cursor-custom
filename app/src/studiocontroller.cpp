#include "studiocontroller.h"
#include "catcursor_core.h"
#include "iconmaker.h"
#include "lang.h"

#include <QColorDialog>
#include <QDir>
#include <QFile>
#include <QFileDialog>
#include <QJsonArray>
#include <QJsonDocument>
#include <QStandardPaths>
#include <QUuid>
#include <algorithm>

namespace
{

QString cleanHex(const QColor &c)
{
    return QString::asprintf("%02X%02X%02X", c.red(), c.green(), c.blue());
}

} // namespace

StudioController::StudioController(KWinBridge *bridge, SoundEngine *sound, QObject *parent)
    : QObject(parent)
    , m_bridge(bridge)
    , m_sound(sound)
{
    loadBuiltins();
    loadSaved();
    Lang::instance().setLanguage(m_settings.language);
    if (m_sound) {
        m_sound->setEnabled(m_settings.sounds);
        m_sound->setVolume(m_settings.soundVolume);
    }
}

StudioController::~StudioController()
{
    saveAll();
}

QString StudioController::configDir() const
{
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::AppConfigLocation);
    QDir().mkpath(dir);
    return dir;
}

void StudioController::loadBuiltins()
{
    CatEngine *tmp = cat_engine_new();
    const uint32_t count = cat_engine_style_count(tmp);
    char buf[4096];
    for (uint32_t i = 0; i < count; ++i) {
        const size_t n = cat_engine_get_builtin_json(tmp, i, buf, sizeof(buf));
        const QJsonDocument doc = QJsonDocument::fromJson(QByteArray(buf, static_cast<int>(n)));
        if (doc.isObject()) {
            m_builtins.append(doc.object());
        }
    }
    cat_engine_free(tmp);
}

void StudioController::loadSaved()
{
    QFile cf(configDir() + QStringLiteral("/config.json"));
    if (cf.open(QIODevice::ReadOnly)) {
        const QJsonObject o = QJsonDocument::fromJson(cf.readAll()).object();
        if (o.contains("selectedId")) m_settings.selectedId = o.value("selectedId").toString(m_settings.selectedId);
        if (o.contains("enabled")) m_settings.enabled = o.value("enabled").toBool(true);
        if (o.contains("size")) m_settings.size = o.value("size").toDouble(72.0);
        if (o.contains("opacity")) m_settings.opacity = o.value("opacity").toDouble(1.0);
        if (o.contains("hidePointerMode")) m_settings.hidePointerMode = std::clamp(o.value("hidePointerMode").toInt(1), 0, 2);
        if (o.contains("showDot")) m_settings.showDot = o.value("showDot").toBool(true);
        if (o.contains("hideTyping")) m_settings.hideTyping = o.value("hideTyping").toBool(true);
        if (o.contains("allowSleep")) m_settings.allowSleep = o.value("allowSleep").toBool(true);
        if (o.contains("windowReactions")) m_settings.windowReactions = o.value("windowReactions").toBool(true);
        if (o.contains("sounds")) m_settings.sounds = o.value("sounds").toBool(true);
        if (o.contains("soundVolume")) m_settings.soundVolume = o.value("soundVolume").toDouble(0.5);
        if (o.contains("toy")) m_settings.toy = static_cast<uint>(o.value("toy").toInt(2));
        if (o.contains("language")) m_settings.language = o.value("language").toString();
        if (o.contains("redLook")) m_settings.redLook = o.value("redLook").toBool(true);
        if (o.contains("darkMode")) m_settings.darkMode = o.value("darkMode").toBool(true);
    }

    QFile sf(configDir() + QStringLiteral("/styles.json"));
    if (sf.open(QIODevice::ReadOnly)) {
        const QJsonArray arr = QJsonDocument::fromJson(sf.readAll()).array();
        for (const QJsonValue &v : arr) {
            if (v.isObject()) m_customs.append(v.toObject());
        }
    }
}

void StudioController::saveAll() const
{
    QJsonObject o;
    o["selectedId"] = m_settings.selectedId;
    o["enabled"] = m_settings.enabled;
    o["size"] = m_settings.size;
    o["opacity"] = m_settings.opacity;
    o["hidePointerMode"] = m_settings.hidePointerMode;
    o["showDot"] = m_settings.showDot;
    o["hideTyping"] = m_settings.hideTyping;
    o["allowSleep"] = m_settings.allowSleep;
    o["windowReactions"] = m_settings.windowReactions;
    o["sounds"] = m_settings.sounds;
    o["soundVolume"] = m_settings.soundVolume;
    o["toy"] = static_cast<int>(m_settings.toy);
    o["language"] = m_settings.language;
    o["redLook"] = m_settings.redLook;
    o["darkMode"] = m_settings.darkMode;

    QFile cf(configDir() + QStringLiteral("/config.json"));
    if (cf.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        cf.write(QJsonDocument(o).toJson(QJsonDocument::Indented));
    }

    QJsonArray arr;
    for (const QJsonObject &st : m_customs) arr.append(st);
    QFile sf(configDir() + QStringLiteral("/styles.json"));
    if (sf.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        sf.write(QJsonDocument(arr).toJson(QJsonDocument::Indented));
    }
}

bool StudioController::isBuiltinId(const QString &id) const
{
    for (const auto &b : m_builtins) {
        if (b.value("id").toString() == id) return true;
    }
    return false;
}

QJsonObject StudioController::styleById(const QString &id) const
{
    for (const auto &c : m_customs) {
        if (c.value("id").toString() == id) return c;
    }
    for (const auto &b : m_builtins) {
        if (b.value("id").toString() == id) return b;
    }
    return m_builtins.isEmpty() ? QJsonObject() : m_builtins.first();
}

QJsonObject StudioController::currentStyle() const
{
    return styleById(m_settings.selectedId);
}

QList<QJsonObject> StudioController::allStyles() const
{
    QList<QJsonObject> out = m_builtins;
    out.append(m_customs);
    return out;
}

QString StudioController::currentStyleDisplayName() const
{
    const QJsonObject st = currentStyle();
    const QString id = st.value("id").toString();
    const QString raw = st.value("name").toString(id);
    return isBuiltinId(id) ? Lang::instance().styleTitle(id, raw) : raw;
}

QIcon StudioController::currentTrayIcon() const
{
    return IconMaker::makeTrayIcon(currentStyle(), m_settings.enabled, !m_settings.sounds);
}

QIcon StudioController::currentWindowIcon() const
{
    return IconMaker::makeWindowIcon(currentStyle(), m_settings.redLook);
}

QVariantList StudioController::languageOptions() const
{
    QVariantList list;
    for (const QString &id : Lang::instance().availableIds()) {
        QVariantMap m;
        m["id"] = id;
        m["name"] = Lang::instance().languageDisplayName(id);
        list.append(m);
    }
    return list;
}

QVariantMap StudioController::currentStyleMap() const
{
    const QJsonObject st = currentStyle();
    QVariantMap m = st.toVariantMap();
    if (!m.contains("hero") || m["hero"].isNull() || m["hero"].toString().isEmpty()) {
        m["hero"] = QStringLiteral("none");
    }
    if (!m.contains("imageFile") || m["imageFile"].isNull()) {
        m["imageFile"] = QString();
    }
    return m;
}

QString StudioController::currentStyleJson() const
{
    return QString::fromUtf8(QJsonDocument(currentStyle()).toJson(QJsonDocument::Compact));
}

QString StudioController::currentSaysText() const
{
    const QJsonObject st = currentStyle();
    const QString rawWord = st.value("word").toString(QStringLiteral("MEOW!"));
    return isBuiltinId(st.value("id").toString())
        ? Lang::instance().saysWord(rawWord)
        : rawWord;
}

QVariantList StudioController::styleList() const
{
    QVariantList out;
    auto push = [&](const QJsonObject &st, bool custom) {
        const QString id = st.value("id").toString();
        const QString raw = st.value("name").toString(id);
        const QString hero = st.value("hero").toString();
        const bool isHero = !hero.isEmpty() && hero != QLatin1String("null") && hero != QLatin1String("none");
        QVariantMap item;
        item["id"] = id;
        item["name"] = custom ? raw : Lang::instance().styleTitle(id, raw);
        item["animal"] = st.value("animal").toString(QStringLiteral("cat"));
        item["isCustom"] = custom;
        item["isHero"] = isHero;
        item["accent"] = QStringLiteral("#") + st.value("accent").toString(QStringLiteral("E5B437"));
        item["fur"] = QStringLiteral("#") + st.value("fur").toString(QStringLiteral("141418"));
        out.append(item);
    };
    for (const auto &b : m_builtins) push(b, false);
    for (const auto &c : m_customs) push(c, true);
    return out;
}

QString StudioController::trText(const QString &key, const QString &fallback) const
{
    return Lang::instance().tr(key, fallback);
}

void StudioController::setEnabled(bool on)
{
    if (m_settings.enabled == on) return;
    m_settings.enabled = on;
    if (on) {
        applyAllToKWin();
    } else if (m_bridge) {
        m_bridge->setEnabled(false);
    }
    saveAll();
    Q_EMIT settingsChanged();
    Q_EMIT trayStateChanged();
    refreshKWinStatus();
}

void StudioController::toggleEnabled()
{
    setEnabled(!m_settings.enabled);
}

void StudioController::setDarkMode(bool dark)
{
    if (m_settings.darkMode == dark) return;
    m_settings.darkMode = dark;
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setRedLook(bool red)
{
    if (m_settings.redLook == red) return;
    m_settings.redLook = red;
    if (m_bridge) m_bridge->setLookRed(red);
    saveAll();
    Q_EMIT settingsChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::setLanguage(const QString &langId)
{
    if (m_settings.language == langId) return;
    m_settings.language = langId;
    Lang::instance().setLanguage(langId);
    m_langRevision++;
    pushStyleToKWin();
    saveAll();
    Q_EMIT languageChanged();
    Q_EMIT styleListChanged();
    Q_EMIT styleChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::setCursorSize(double percent)
{
    percent = std::clamp(percent, 25.0, 200.0);
    if (qFuzzyCompare(m_settings.size, percent)) return;
    m_settings.size = percent;
    if (m_bridge) m_bridge->setSize(percent);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setCursorOpacity(double opacity)
{
    opacity = std::clamp(opacity, 0.15, 1.0);
    if (qFuzzyCompare(m_settings.opacity, opacity)) return;
    m_settings.opacity = opacity;
    if (m_bridge) m_bridge->setOpacity(opacity);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setHidePointerMode(int mode)
{
    mode = std::clamp(mode, 0, 2);
    if (m_settings.hidePointerMode == mode) return;
    m_settings.hidePointerMode = mode;
    if (m_bridge) m_bridge->setHidePointerMode(mode);
    saveAll();
    Q_EMIT settingsChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::setShowDot(bool on)
{
    if (m_settings.showDot == on) return;
    m_settings.showDot = on;
    if (m_bridge) m_bridge->setShowDot(on);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setHideTyping(bool on)
{
    if (m_settings.hideTyping == on) return;
    m_settings.hideTyping = on;
    if (m_bridge) m_bridge->setHideTyping(on);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setAllowSleep(bool on)
{
    if (m_settings.allowSleep == on) return;
    m_settings.allowSleep = on;
    if (m_bridge) m_bridge->setAllowSleep(on);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setWindowReactions(bool on)
{
    if (m_settings.windowReactions == on) return;
    m_settings.windowReactions = on;
    if (m_bridge) m_bridge->setWindowReactions(on);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setToyId(int id)
{
    const uint u = static_cast<uint>(std::clamp(id, 0, 5));
    if (m_settings.toy == u) return;
    m_settings.toy = u;
    if (m_bridge) m_bridge->setToy(u);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::setSoundsEnabled(bool on)
{
    if (m_settings.sounds == on) return;
    m_settings.sounds = on;
    if (m_sound) m_sound->setEnabled(on);
    saveAll();
    Q_EMIT settingsChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::setSoundVolume(double vol)
{
    vol = std::clamp(vol, 0.0, 1.0);
    if (qFuzzyCompare(m_settings.soundVolume, vol)) return;
    m_settings.soundVolume = vol;
    if (m_sound) m_sound->setVolume(vol);
    saveAll();
    Q_EMIT settingsChanged();
}

void StudioController::selectStyle(const QString &id)
{
    if (id.isEmpty() || id == m_settings.selectedId) return;
    m_settings.selectedId = id;
    pushStyleToKWin();
    saveAll();
    Q_EMIT styleChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::editCurrentStyle(const std::function<void(QJsonObject &)> &fn)
{
    QJsonObject st = currentStyle();
    fn(st);
    const QString id = st.value("id").toString();
    if (isBuiltinId(id)) {
        const QString newId = QStringLiteral("custom-") + QUuid::createUuid().toString(QUuid::Id128).left(8);
        st["id"] = newId;
        const QString tpl = Lang::instance().tr(QStringLiteral("edit.copyName"), QStringLiteral("My {name}"));
        const QString base = Lang::instance().styleTitle(id, st.value("name").toString());
        st["name"] = QString(tpl).replace(QStringLiteral("{name}"), base);
        m_customs.append(st);
        m_settings.selectedId = newId;
    } else {
        for (auto &c : m_customs) {
            if (c.value("id").toString() == id) {
                c = st;
                break;
            }
        }
    }
    m_avatarRevision++;
    pushStyleToKWin();
    saveAll();
    Q_EMIT styleListChanged();
    Q_EMIT styleChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::setStyleField(const QString &field, const QVariant &value)
{
    if (field == QLatin1String("hero")) {
        const QString s = value.toString();
        editCurrentStyle([&](QJsonObject &o) {
            o["hero"] = (s.isEmpty() || s == QLatin1String("none")) ? QJsonValue::Null : QJsonValue(s);
        });
    } else if (field == QLatin1String("emoji")) {
        const QString s = value.toString();
        if (s.isEmpty()) return;
        editCurrentStyle([&](QJsonObject &o) {
            o["animal"] = QStringLiteral("picture");
            o["emoji"] = s;
            o["imageFile"] = QJsonValue::Null;
        });
    } else if (field == QLatin1String("pattern")) {
        editCurrentStyle([&](QJsonObject &o) { o["pattern"] = value.toInt(); });
    } else if (field == QLatin1String("nose")) {
        editCurrentStyle([&](QJsonObject &o) { o["nose"] = value.toBool(); });
    } else if (value.typeId() == QMetaType::Double || value.typeId() == QMetaType::Float) {
        editCurrentStyle([&](QJsonObject &o) { o[field] = value.toDouble(); });
    } else {
        editCurrentStyle([&](QJsonObject &o) { o[field] = value.toString(); });
    }
}

void StudioController::pickColor(const QString &field)
{
    const QString curHex = currentStyle().value(field).toString(QStringLiteral("FFFFFF"));
    const QColor chosen = QColorDialog::getColor(
        QColor(QStringLiteral("#") + curHex),
        nullptr,
        trText(QStringLiteral("edit.anyColour"), QStringLiteral("Choose colour")));
    if (!chosen.isValid()) return;
    const QString hex = cleanHex(chosen);
    editCurrentStyle([&](QJsonObject &o) { o[field] = hex; });
}

void StudioController::chooseCustomImage()
{
    const QString path = QFileDialog::getOpenFileName(
        nullptr,
        trText(QStringLiteral("picture.pick"), QStringLiteral("Pick a picture")),
        QStandardPaths::writableLocation(QStandardPaths::PicturesLocation),
        QStringLiteral("Images (*.png *.jpg *.jpeg *.webp *.gif)"));
    if (path.isEmpty()) return;
    editCurrentStyle([&](QJsonObject &o) {
        o["animal"] = QStringLiteral("picture");
        o["imageFile"] = path;
    });
}

void StudioController::clearCustomImage()
{
    editCurrentStyle([&](QJsonObject &o) { o["imageFile"] = QJsonValue::Null; });
}

void StudioController::surpriseMe()
{
    CatEngine *tmp = cat_engine_new();
    char buf[4096];
    const size_t n = cat_engine_random_style_json(tmp, buf, sizeof(buf));
    cat_engine_free(tmp);
    const QJsonDocument doc = QJsonDocument::fromJson(QByteArray(buf, static_cast<int>(n)));
    if (!doc.isObject()) return;
    const QJsonObject st = doc.object();
    m_customs.append(st);
    m_settings.selectedId = st.value("id").toString();
    m_avatarRevision++;
    pushStyleToKWin();
    saveAll();
    Q_EMIT styleListChanged();
    Q_EMIT styleChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::duplicateCurrent()
{
    QJsonObject st = currentStyle();
    const QString newId = QStringLiteral("custom-") + QUuid::createUuid().toString(QUuid::Id128).left(8);
    st["id"] = newId;
    st["name"] = currentStyleDisplayName() + QStringLiteral(" (Copy)");
    m_customs.append(st);
    m_settings.selectedId = newId;
    m_avatarRevision++;
    pushStyleToKWin();
    saveAll();
    Q_EMIT styleListChanged();
    Q_EMIT styleChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::deleteCurrent()
{
    if (isBuiltinId(m_settings.selectedId)) return;
    for (int i = 0; i < m_customs.size(); ++i) {
        if (m_customs[i].value("id").toString() == m_settings.selectedId) {
            m_customs.removeAt(i);
            break;
        }
    }
    m_settings.selectedId = QStringLiteral("midnight");
    m_avatarRevision++;
    pushStyleToKWin();
    saveAll();
    Q_EMIT styleListChanged();
    Q_EMIT styleChanged();
    Q_EMIT trayStateChanged();
}

void StudioController::toggleYarn()
{
    if (m_bridge) m_bridge->toggleYarn();
}

void StudioController::triggerMeow()
{
    if (m_bridge) m_bridge->triggerMeow(0.85);
}

void StudioController::playStageSound(int actId, int animalId)
{
    if (m_sound) m_sound->playCue(actId, animalId);
}

void StudioController::pushStyleToKWin()
{
    if (!m_bridge) return;
    m_bridge->setStyleJson(currentStyleJson());
    m_bridge->setSaysText(currentSaysText());
}

void StudioController::applyAllToKWin()
{
    if (m_bridge) {
        if (m_settings.enabled) {
            m_bridge->loadEffect();
        }
        m_bridge->setEnabled(m_settings.enabled);
        m_bridge->setSize(m_settings.size);
        m_bridge->setOpacity(m_settings.opacity);
        m_bridge->setHidePointerMode(m_settings.hidePointerMode);
        m_bridge->setShowDot(m_settings.showDot);
        m_bridge->setHideTyping(m_settings.hideTyping);
        m_bridge->setAllowSleep(m_settings.allowSleep);
        m_bridge->setWindowReactions(m_settings.windowReactions);
        m_bridge->setToy(m_settings.toy);
        m_bridge->setLookRed(m_settings.redLook);
        pushStyleToKWin();
    }
    refreshKWinStatus();
}

void StudioController::refreshKWinStatus()
{
    const bool loaded = m_bridge && m_bridge->isEffectLoaded();
    const QString dbg = loaded ? m_bridge->debugState() : QString();
    const bool outdated = loaded && !dbg.startsWith(QLatin1String("v5-fullmouse"));
    if (m_kwinLoaded != loaded || m_kwinOutdated != outdated || m_kwinDebug != dbg) {
        m_kwinLoaded = loaded;
        m_kwinOutdated = outdated;
        m_kwinDebug = dbg;
        Q_EMIT kwinStatusChanged();
    }
}

void StudioController::requestQuit()
{
    Q_EMIT quitRequested();
}
