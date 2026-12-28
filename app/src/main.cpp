#include "avatarprovider.h"
#include "catstageitem.h"
#include "iconmaker.h"
#include "kwinbridge.h"
#include "lang.h"
#include "soundengine.h"
#include "studiocontroller.h"

#include <KGlobalAccel>
#include <KStatusNotifierItem>
#include <QAction>
#include <QActionGroup>
#include <QApplication>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QKeySequence>
#include <QMenu>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QThread>
#include <QTimer>

namespace
{
const QString kAppBusService = QStringLiteral("org.kde.CatCursorApp");
const QString kAppBusPath = QStringLiteral("/App");
const QString kAppBusIface = QStringLiteral("org.kde.CatCursorApp");
} // namespace

class AppInstanceController final : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.CatCursorApp")

public:
    AppInstanceController(QQuickWindow *win, StudioController *studio, KWinBridge *bridge, QObject *parent = nullptr)
        : QObject(parent)
        , m_window(win)
        , m_studio(studio)
        , m_bridge(bridge)
    {
    }

public Q_SLOTS:
    Q_SCRIPTABLE void activate()
    {
        if (!m_window) return;
        m_window->show();
        m_window->raise();
        m_window->requestActivate();
    }

    Q_SCRIPTABLE void quitApp()
    {
        if (m_studio) m_studio->saveAll();
        if (m_bridge) m_bridge->unloadEffect();
        QCoreApplication::quit();
    }

private:
    QQuickWindow *m_window;
    StudioController *m_studio;
    KWinBridge *m_bridge;
};

int main(int argc, char **argv)
{
    // Force OpenGL scene graph so CatStageItem can render our GLSL SDF shader natively inside Qt Quick
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("cat-cursor"));
    app.setApplicationDisplayName(QStringLiteral("Cat Cursor"));
    app.setDesktopFileName(QStringLiteral("cat-cursor"));
    app.setQuitOnLastWindowClosed(false);

    const bool backgroundMode = app.arguments().contains(QStringLiteral("--background"));
    const bool replaceExisting = app.arguments().contains(QStringLiteral("--replace"));

    QDBusConnection bus = QDBusConnection::sessionBus();
    if (bus.isConnected()) {
        if (replaceExisting && bus.interface() && bus.interface()->isServiceRegistered(kAppBusService)) {
            QDBusMessage quitMsg = QDBusMessage::createMethodCall(kAppBusService, kAppBusPath, kAppBusIface, QStringLiteral("quitApp"));
            bus.call(quitMsg);
            for (int i = 0; i < 20 && bus.interface()->isServiceRegistered(kAppBusService); ++i) {
                QThread::msleep(50);
            }
        }
        if (!bus.registerService(kAppBusService)) {
            if (!backgroundMode) {
                QDBusMessage actMsg = QDBusMessage::createMethodCall(kAppBusService, kAppBusPath, kAppBusIface, QStringLiteral("activate"));
                bus.call(actMsg);
            }
            return 0;
        }
    }

    KWinBridge bridge;
    SoundEngine sound;
    StudioController studio(&bridge, &sound);
    app.setWindowIcon(studio.currentWindowIcon());

    qmlRegisterType<CatStageItem>("CatCursor.Stage", 1, 0, "CatStageItem");

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("avatar"), new AvatarProvider([&studio](const QString &id) {
        return studio.styleById(id);
    }));
    engine.rootContext()->setContextProperty(QStringLiteral("studio"), &studio);
    engine.load(QUrl(QStringLiteral("qrc:/qml/Main.qml")));
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }

    auto *mainWindow = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    if (mainWindow) {
        mainWindow->setIcon(studio.currentWindowIcon());
    }

    AppInstanceController controller(mainWindow, &studio, &bridge, &app);
    if (bus.isConnected()) {
        bus.registerObject(kAppBusPath, &controller, QDBusConnection::ExportScriptableSlots);
    }

    QObject::connect(&bridge, &KWinBridge::soundCueReceived, &sound, &SoundEngine::playCue);
    QObject::connect(&sound, &SoundEngine::systemVolumeChanged, &bridge, [&bridge, &studio](double vol) {
        if (studio.settings().enabled) {
            bridge.triggerMeow(vol);
        }
    });
    QObject::connect(&studio, &StudioController::quitRequested, &app, [&]() {
        studio.saveAll();
        bridge.unloadEffect();
        app.quit();
    });

    // Global Wayland hotkey via KGlobalAccel: Ctrl+Alt+Shift+C
    auto *toggleAction = new QAction(QStringLiteral("Toggle Cat Cursor"), &app);
    toggleAction->setObjectName(QStringLiteral("toggle_cat_cursor"));
    KGlobalAccel::setGlobalShortcut(toggleAction, QKeySequence(Qt::CTRL | Qt::ALT | Qt::SHIFT | Qt::Key_C));
    QObject::connect(toggleAction, &QAction::triggered, &studio, &StudioController::toggleEnabled);

    // Native KDE Plasma 6 System Tray (KStatusNotifierItem)
    auto *tray = new KStatusNotifierItem(QStringLiteral("cat-cursor"), &app);
    tray->setCategory(KStatusNotifierItem::ApplicationStatus);
    tray->setStatus(KStatusNotifierItem::Active);
    tray->setStandardActionsEnabled(false);
    tray->setTitle(QStringLiteral("Cat Cursor"));

    auto *menu = new QMenu();
    QAction *actHeader = menu->addAction(QString());
    actHeader->setEnabled(false);
    QFont boldFont = actHeader->font();
    boldFont.setBold(true);
    actHeader->setFont(boldFont);
    menu->addSeparator();

    QAction *actToggle = menu->addAction(QString());
    QMenu *charMenu = menu->addMenu(QIcon::fromTheme(QStringLiteral("face-smile")), QStringLiteral("Style"));
    QMenu *ptrMenu = menu->addMenu(QIcon::fromTheme(QStringLiteral("input-mouse")), QStringLiteral("System Pointer"));
    QAction *actYarn = menu->addAction(QIcon::fromTheme(QStringLiteral("games-highscores")), QString());
    QAction *actSounds = menu->addAction(QString());
    actSounds->setCheckable(true);
    menu->addSeparator();
    QAction *actStudio = menu->addAction(QIcon::fromTheme(QStringLiteral("configure")), QString());
    QAction *actQuit = menu->addAction(QIcon::fromTheme(QStringLiteral("application-exit")), QString());

    auto *ptrGroup = new QActionGroup(menu);
    QAction *ptrSmart = ptrMenu->addAction(QStringLiteral("Smart (arrow only)"));
    QAction *ptrAlways = ptrMenu->addAction(QStringLiteral("Always replace"));
    QAction *ptrShow = ptrMenu->addAction(QStringLiteral("Keep system cursor"));
    ptrSmart->setCheckable(true);
    ptrAlways->setCheckable(true);
    ptrShow->setCheckable(true);
    ptrGroup->addAction(ptrSmart);
    ptrGroup->addAction(ptrAlways);
    ptrGroup->addAction(ptrShow);

    QObject::connect(ptrSmart, &QAction::triggered, &studio, [&]() { studio.setHidePointerMode(1); });
    QObject::connect(ptrAlways, &QAction::triggered, &studio, [&]() { studio.setHidePointerMode(2); });
    QObject::connect(ptrShow, &QAction::triggered, &studio, [&]() { studio.setHidePointerMode(0); });

    auto rebuildCharMenu = [&]() {
        charMenu->clear();
        const QString selected = studio.settings().selectedId;
        for (const QJsonObject &st : studio.allStyles()) {
            const QString id = st.value("id").toString();
            const QString raw = st.value("name").toString(id);
            QString label = Lang::instance().styleTitle(id, raw);
            QAction *a = charMenu->addAction(IconMaker::makeMiniAvatar(st, 22), label);
            a->setCheckable(true);
            a->setChecked(id == selected);
            QObject::connect(a, &QAction::triggered, &studio, [&studio, id]() {
                studio.selectStyle(id);
            });
        }
        charMenu->addSeparator();
        QAction *surprise = charMenu->addAction(QIcon::fromTheme(QStringLiteral("roll")), L("gallery.surprise", "Surprise me"));
        QObject::connect(surprise, &QAction::triggered, &studio, &StudioController::surpriseMe);
    };

    auto syncTray = [&]() {
        const auto &cfg = studio.settings();
        const QString name = studio.currentStyleDisplayName();
        const QString stateTxt = cfg.enabled ? L("state.on", "On") : L("state.off", "Off");
        const QIcon trayIc = studio.currentTrayIcon();
        const QIcon winIc = studio.currentWindowIcon();

        actHeader->setIcon(IconMaker::makeMiniAvatar(studio.currentStyle(), 22));
        actHeader->setText(QStringLiteral("%1 · %2").arg(name, stateTxt));

        actToggle->setIcon(QIcon::fromTheme(cfg.enabled
            ? QStringLiteral("media-playback-pause")
            : QStringLiteral("media-playback-start")));
        actToggle->setText((cfg.enabled ? L("menu.off", "Turn off") : L("menu.on", "Turn on"))
            + QStringLiteral("  (Ctrl+Alt+Shift+C)"));

        charMenu->setTitle(L("menu.style", "Style"));
        actYarn->setText(L("menu.yarnThrow", "Throw a ball of yarn"));
        actSounds->setIcon(QIcon::fromTheme(cfg.sounds
            ? QStringLiteral("audio-volume-high")
            : QStringLiteral("audio-volume-muted")));
        actSounds->setText(L("menu.sounds", "Sound effects"));
        actSounds->setChecked(cfg.sounds);

        ptrSmart->setChecked(cfg.hidePointerMode == 1);
        ptrAlways->setChecked(cfg.hidePointerMode == 2);
        ptrShow->setChecked(cfg.hidePointerMode == 0);

        actStudio->setText(L("menu.customize", "Customize…"));
        actQuit->setText(L("menu.quit", "Quit Cat Cursor"));

        tray->setIconByPixmap(trayIc);
        tray->setToolTip(
            trayIc,
            QStringLiteral("Cat Cursor — %1 (%2)").arg(name, stateTxt),
            QStringLiteral("Left click: Studio · Middle click: Toggle · Right click: Menu"));
        app.setWindowIcon(winIc);
        if (mainWindow) mainWindow->setIcon(winIc);
        rebuildCharMenu();
    };
    syncTray();

    QObject::connect(actToggle, &QAction::triggered, &studio, &StudioController::toggleEnabled);
    QObject::connect(actYarn, &QAction::triggered, &studio, &StudioController::toggleYarn);
    QObject::connect(actSounds, &QAction::triggered, &studio, &StudioController::setSoundsEnabled);
    QObject::connect(actStudio, &QAction::triggered, &app, [&]() {
        if (!mainWindow) return;
        mainWindow->show();
        mainWindow->raise();
        mainWindow->requestActivate();
    });
    QObject::connect(actQuit, &QAction::triggered, &studio, &StudioController::requestQuit);

    QObject::connect(&studio, &StudioController::trayStateChanged, &app, syncTray);
    QObject::connect(tray, &KStatusNotifierItem::activateRequested, &app, [&](bool, const QPoint &) {
        if (!mainWindow) return;
        if (mainWindow->isVisible()) {
            mainWindow->hide();
        } else {
            mainWindow->show();
            mainWindow->raise();
            mainWindow->requestActivate();
        }
    });
    QObject::connect(tray, &KStatusNotifierItem::secondaryActivateRequested, &studio, [&](const QPoint &) {
        studio.toggleEnabled();
    });

    tray->setContextMenu(menu);

    QTimer::singleShot(100, &studio, &StudioController::applyAllToKWin);

    if (!backgroundMode && mainWindow) {
        mainWindow->show();
    }

    const int rc = app.exec();
    bridge.unloadEffect();
    return rc;
}

#include "main.moc"
