#pragma once

#include <QQuickFramebufferObject>
#include <QString>
#include <QTimer>
#include <atomic>

class CatStageItem : public QQuickFramebufferObject
{
    Q_OBJECT
    Q_PROPERTY(QString styleJson READ styleJson WRITE setStyleJson NOTIFY styleJsonChanged)
    Q_PROPERTY(QString saysText READ saysText WRITE setSaysText NOTIFY saysTextChanged)
    Q_PROPERTY(uint toyId READ toyId WRITE setToyId NOTIFY toyIdChanged)
    Q_PROPERTY(bool redLook READ redLook WRITE setRedLook NOTIFY redLookChanged)
    Q_PROPERTY(bool darkMode READ darkMode WRITE setDarkMode NOTIFY darkModeChanged)

public:
    explicit CatStageItem(QQuickItem *parent = nullptr);
    ~CatStageItem() override;

    Renderer *createRenderer() const override;

    QString styleJson() const { return m_styleJson; }
    void setStyleJson(const QString &json);

    QString saysText() const { return m_saysText; }
    void setSaysText(const QString &says);

    uint toyId() const { return m_toyId; }
    void setToyId(uint id);

    bool redLook() const { return m_redLook; }
    void setRedLook(bool red);

    bool darkMode() const { return m_darkMode; }
    void setDarkMode(bool dark);

    Q_INVOKABLE void playAct(int actId);

    // Consumed by Renderer::synchronize on the render thread
    QString currentStyleJson() const { return m_styleJson; }
    QString takeSaysText() const { return m_saysText; }
    uint takeToyId() const { return m_toyId; }
    bool takeRedLook() const { return m_redLook; }
    bool takeDarkMode() const { return m_darkMode; }
    int takePendingAct();
    float takePendingTurnDelta();
    int lastAnimalId() const { return m_lastAnimalId.load(); }
    void setLastAnimalId(int id) { m_lastAnimalId.store(id); }

Q_SIGNALS:
    void styleJsonChanged();
    void saysTextChanged();
    void toyIdChanged();
    void redLookChanged();
    void darkModeChanged();
    void stageInteracted(int actId, int animalId);

protected:
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void wheelEvent(QWheelEvent *event) override;
    void itemChange(ItemChange change, const ItemChangeData &value) override;

private:
    void syncTimerState();

    QTimer m_timer;
    QString m_styleJson;
    QString m_saysText = QStringLiteral("MEOW!");
    uint m_toyId = 2;
    bool m_redLook = true;
    bool m_darkMode = true;
    int m_pendingAct = -1;
    float m_pendingTurnDelta = 0.0f;
    std::atomic<int> m_lastAnimalId{0};

    bool m_dragging = false;
    bool m_dragMoved = false;
    QPointF m_pressPos;
    QPointF m_lastPos;
};
