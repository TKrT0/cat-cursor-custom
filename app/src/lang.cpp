#include "lang.h"

#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>

Lang &Lang::instance()
{
    static Lang inst;
    return inst;
}

Lang::Lang()
{
    loadAll();
    setLanguage(QString());
}

void Lang::loadAll()
{
    const QStringList ids = {
        QStringLiteral("en"),
        QStringLiteral("es"),
        QStringLiteral("fr"),
        QStringLiteral("ja"),
        QStringLiteral("zh-Hans"),
    };
    for (const QString &id : ids) {
        QFile f(QStringLiteral(":/languages/") + id + QStringLiteral(".json"));
        if (!f.open(QIODevice::ReadOnly)) continue;
        const QJsonDocument doc = QJsonDocument::fromJson(f.readAll());
        if (!doc.isObject()) continue;
        const QJsonObject obj = doc.object();
        Pack pack;
        pack.id = id;
        pack.name = obj.value(QStringLiteral("language")).toString(id);
        const QJsonObject texts = obj.value(QStringLiteral("texts")).toObject();
        for (auto it = texts.begin(); it != texts.end(); ++it) {
            if (it.value().isString()) {
                pack.texts.insert(it.key(), it.value().toString());
            }
        }
        m_packs.insert(id, pack);
    }
}

QString Lang::detectSystem() const
{
    const QString loc = QLocale::system().name(); // e.g. "es_MX", "en_US", "zh_CN"
    if (loc.startsWith(QLatin1String("es"))) return QStringLiteral("es");
    if (loc.startsWith(QLatin1String("fr"))) return QStringLiteral("fr");
    if (loc.startsWith(QLatin1String("ja"))) return QStringLiteral("ja");
    if (loc.startsWith(QLatin1String("zh_CN")) || loc.startsWith(QLatin1String("zh_SG"))) return QStringLiteral("zh-Hans");
    return QStringLiteral("en");
}

void Lang::setLanguage(const QString &id)
{
    if (id.isEmpty()) {
        m_id = detectSystem();
    } else if (m_packs.contains(id)) {
        m_id = id;
    } else {
        m_id = QStringLiteral("en");
    }
}

QStringList Lang::availableIds() const
{
    return {
        QStringLiteral(""),
        QStringLiteral("es"),
        QStringLiteral("en"),
        QStringLiteral("fr"),
        QStringLiteral("ja"),
        QStringLiteral("zh-Hans"),
    };
}

QString Lang::languageDisplayName(const QString &id) const
{
    if (id.isEmpty()) return tr(QStringLiteral("language.auto"), QStringLiteral("Auto"));
    if (m_packs.contains(id)) return m_packs.value(id).name;
    return id;
}

QString Lang::tr(const QString &key, const QString &fallback) const
{
    const auto it = m_packs.constFind(m_id);
    if (it != m_packs.constEnd()) {
        const auto t = it->texts.constFind(key);
        if (t != it->texts.constEnd()) return t.value();
    }
    const auto en = m_packs.constFind(QStringLiteral("en"));
    if (en != m_packs.constEnd()) {
        const auto t = en->texts.constFind(key);
        if (t != en->texts.constEnd()) return t.value();
    }
    return fallback.isEmpty() ? key : fallback;
}

QString Lang::styleTitle(const QString &id, const QString &rawName) const
{
    const QString key = QStringLiteral("style.") + id;
    const QString t = tr(key, QString());
    return (t == key || t.isEmpty()) ? rawName : t;
}

QString Lang::saysWord(const QString &rawWord) const
{
    static const QHash<QString, QString> wordKeys = {
        {QStringLiteral("MEOW!"), QStringLiteral("word.meow")},
        {QStringLiteral("YIP!"), QStringLiteral("word.yip")},
        {QStringLiteral("SQUEAK!"), QStringLiteral("word.squeak")},
        {QStringLiteral("ROAR!"), QStringLiteral("word.roar")},
        {QStringLiteral("WOOF!"), QStringLiteral("word.woof")},
        {QStringLiteral("HEY!"), QStringLiteral("word.hey")},
        {QStringLiteral("RIBBIT!"), QStringLiteral("word.ribbit")},
        {QStringLiteral("ZAP!"), QStringLiteral("word.zap")},
        {QStringLiteral("FWOOSH!"), QStringLiteral("word.fwoosh")},
        {QStringLiteral("BRRR!"), QStringLiteral("word.brrr")},
        {QStringLiteral("BOOM!"), QStringLiteral("word.boom")},
        {QStringLiteral("POOF!"), QStringLiteral("word.poof")},
        {QStringLiteral("TA-DA!"), QStringLiteral("word.tada")},
    };
    const auto it = wordKeys.constFind(rawWord);
    if (it != wordKeys.constEnd()) {
        return tr(it.value(), rawWord);
    }
    return rawWord;
}
