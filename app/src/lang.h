#pragma once

#include <QHash>
#include <QString>
#include <QStringList>

class Lang
{
public:
    static Lang &instance();

    void setLanguage(const QString &id); // "" = follow system locale
    QString currentId() const { return m_id; }
    QStringList availableIds() const;
    QString languageDisplayName(const QString &id) const;

    QString tr(const QString &key, const QString &fallback = {}) const;
    QString styleTitle(const QString &id, const QString &rawName) const;
    QString saysWord(const QString &rawWord) const;

private:
    Lang();
    void loadAll();
    QString detectSystem() const;

    struct Pack {
        QString id;
        QString name;
        QHash<QString, QString> texts;
    };

    QHash<QString, Pack> m_packs;
    QString m_id = QStringLiteral("en");
};

inline QString L(const QString &key, const QString &fallback = {})
{
    return Lang::instance().tr(key, fallback);
}
