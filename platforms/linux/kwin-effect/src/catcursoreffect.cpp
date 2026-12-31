#include "catcursoreffect.h"
#include "cat2d.h"

#include <core/inputdevice.h>
#include <core/output.h>
#include <core/renderviewport.h>
#include <cursor.h>
#include <cursorsource.h>
#include <input.h>
#include <input_event.h>
#include <opengl/eglcontext.h>
#include <opengl/glshadermanager.h>

#include <QDBusConnection>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLoggingCategory>
#include <QMatrix4x4>
#include <QPainter>
#include <array>
#include <cmath>

Q_LOGGING_CATEGORY(KWIN_CATCURSOR, "kwin_effect_catcursor", QtInfoMsg)

namespace KWin
{

namespace
{

constexpr int MAX_PRIMS = 96;
constexpr int MAX_SPARKS = 512;
constexpr qint64 STARTUP_TIMEOUT_NS = 10'000'000'000LL; // 10s safety cap for app launch spinner

bool isArrowShapeName(const QByteArray &shape)
{
    return shape.isEmpty()
        || shape == "default"
        || shape == "left_ptr"
        || shape == "arrow"
        || shape == "top_left_arrow"
        || shape == "right_ptr";
}

bool isBusyShapeName(const QByteArray &shape)
{
    return shape == "wait"
        || shape == "progress"
        || shape == "watch"
        || shape == "left_ptr_watch"
        || shape == "half-busy"
        || shape == "busy";
}

bool isModifierOnlyKey(Qt::Key key)
{
    switch (key) {
    case Qt::Key_Shift:
    case Qt::Key_Control:
    case Qt::Key_Meta:
    case Qt::Key_Alt:
    case Qt::Key_AltGr:
    case Qt::Key_CapsLock:
    case Qt::Key_NumLock:
    case Qt::Key_ScrollLock:
    case Qt::Key_Super_L:
    case Qt::Key_Super_R:
    case Qt::Key_Hyper_L:
    case Qt::Key_Hyper_R:
    case Qt::Key_Menu:
        return true;
    default:
        return false;
    }
}

} // namespace

// ---- Passive Global Input Spy ----

CatInputSpy::CatInputSpy(CatCursorEffect *owner)
    : m_owner(owner)
{
}

void CatInputSpy::pointerMotion(PointerMotionEvent *event)
{
    if (m_owner) m_owner->onSpyMotion(event);
}

void CatInputSpy::pointerButton(PointerButtonEvent *event)
{
    if (m_owner) m_owner->onSpyButton(event);
}

void CatInputSpy::pointerAxis(PointerAxisEvent *event)
{
    if (m_owner) m_owner->onSpyAxis(event);
}

void CatInputSpy::keyboardKey(KeyboardKeyEvent *event)
{
    if (event && event->state == KeyboardKeyState::Pressed && m_owner) {
        m_owner->onSpyKeyPressed(event);
    }
}

void CatInputSpy::touchDown(TouchDownEvent *event)
{
    if (event && m_owner) {
        m_owner->onSpyTouch(event->pos, true, false);
    }
}

void CatInputSpy::touchMotion(TouchMotionEvent *event)
{
    if (event && m_owner) {
        m_owner->onSpyTouch(event->pos, true, true);
    }
}

void CatInputSpy::touchUp(TouchUpEvent *event)
{
    if (event && m_owner) {
        m_owner->onSpyTouch(QPointF(), false, false);
    }
}

void CatInputSpy::pinchGestureUpdate(PointerPinchGestureUpdateEvent *event)
{
    if (event && m_owner) {
        const double d = (event->scale - 1.0) * 14.0;
        if (std::abs(d) > 0.05) {
            m_owner->onSpyGestureScroll(d);
        }
    }
}

void CatInputSpy::swipeGestureUpdate(PointerSwipeGestureUpdateEvent *event)
{
    if (event && m_owner) {
        const double d = (event->delta.y() + event->delta.x() * 0.5) * 0.15;
        if (std::abs(d) > 0.05) {
            m_owner->onSpyGestureScroll(d);
        }
    }
}

void CatInputSpy::tabletToolProximityEvent(TabletToolProximityEvent *event)
{
    if (event && m_owner && event->type == TabletToolProximityEvent::EnterProximity) {
        m_owner->onSpyTabletAxis(event->position);
    }
}

void CatInputSpy::tabletToolAxisEvent(TabletToolAxisEvent *event)
{
    if (event && m_owner) {
        m_owner->onSpyTabletAxis(event->position);
    }
}

void CatInputSpy::tabletToolTipEvent(TabletToolTipEvent *event)
{
    if (event && m_owner) {
        m_owner->onSpyTouch(event->position, event->type == TabletToolTipEvent::Press, false);
    }
}

void CatInputSpy::tabletToolButtonEvent(TabletToolButtonEvent *event)
{
    if (event && m_owner) {
        m_owner->onSpyTabletButton(event->pressed);
    }
}

// ---- CatCursorEffect ----

static_assert(sizeof(CatPrim) == 80, "CatPrim FFI layout mismatch");
static_assert(sizeof(CatUniforms) == 256, "CatUniforms FFI layout mismatch");
static_assert(sizeof(CatSpark) == 48, "CatSpark FFI layout mismatch");

CatCursorEffect::CatCursorEffect()
{
    m_sparkVerts.reserve(256 * 6);
    m_clock.start();
    m_lastStepNs = m_clock.nsecsElapsed();

    if (cat_engine_abi_version() != CATCURSOR_ABI_VERSION) {
        qWarning("CatCursorEffect: ABI mismatch between C++ plugin (%u) and libcatcursor_core (%u)",
                 CATCURSOR_ABI_VERSION, cat_engine_abi_version());
    }
    m_engine = cat_engine_new();
    m_config = CatConfig{
        .size_percent = 72.0,
        .opacity = 1.0,
        .hide_pointer = 1, // Default: Smart (hides normal arrow, reveals resize/text/hand/move cursors)
        .show_dot = 1,
        .hide_typing = 1,
        .allow_sleep = 1,
        .toy = 2, // Yarn
    };
    cat_engine_set_config(m_engine, m_config);
    syncStyleMetaFromJson(currentStyleJson());

    m_pointerPos = effects->cursorPos();
    cat_engine_jump(m_engine, m_pointerPos.x(), m_pointerPos.y());

    connect(effects, &EffectsHandler::cursorShapeChanged, this, &CatCursorEffect::checkCursorShape);
    if (Cursors::self()) {
        if (Cursor *c = Cursors::self()->currentCursor()) {
            connect(c, &Cursor::cursorChanged, this, &CatCursorEffect::checkCursorShape);
        }
        connect(Cursors::self(), &Cursors::currentCursorChanged, this, [this](Cursor *c) {
            if (c) {
                connect(c, &Cursor::cursorChanged, this, &CatCursorEffect::checkCursorShape, Qt::UniqueConnection);
            }
            checkCursorShape();
        });
    }

    // System & window lifecycle awareness
    m_colorPickerActive = effects->isColorPickerActive();
    connect(effects, &EffectsHandler::screenLockingChanged, this, [this](bool locked) {
        m_screenLocked = locked;
        if (locked) {
            m_leftDown = m_rightDown = m_otherDown = false;
            m_userMovingWindow = m_userResizingWindow = false;
        }
        updateCursorVisibility();
        if (!locked) {
            checkCursorShape();
            wakeAnimator();
        } else if (!m_prevDirtyRect.isEmpty()) {
            effects->addRepaint(m_prevDirtyRect);
            m_prevDirtyRect = RectF();
        }
    });
    connect(effects, &EffectsHandler::colorPickerActiveChanged, this, [this]() {
        m_colorPickerActive = effects->isColorPickerActive();
        updateCursorVisibility();
        if (!m_colorPickerActive) {
            wakeAnimator();
        } else if (!m_prevDirtyRect.isEmpty()) {
            effects->addRepaint(m_prevDirtyRect);
            m_prevDirtyRect = RectF();
        }
    });

    // App launching startup feedback ("An app opening: waits with you")
    connect(effects, &EffectsHandler::startupAdded, this, [this](const QString &id, const QIcon &) {
        m_pendingStartups.insert(id, m_clock.nsecsElapsed());
        wakeAnimator();
    });
    connect(effects, &EffectsHandler::startupRemoved, this, [this](const QString &id) {
        m_pendingStartups.remove(id);
        wakeAnimator();
    });

    // Track all existing and future windows for maximize/minimize/move/resize/fullscreen
    connect(effects, &EffectsHandler::windowAdded, this, &CatCursorEffect::trackWindow);
    connect(effects, &EffectsHandler::windowClosed, this, &CatCursorEffect::untrackWindow);
    connect(effects, &EffectsHandler::windowDeleted, this, &CatCursorEffect::untrackWindow);
    const auto existing = effects->stackingOrder();
    for (EffectWindow *w : existing) {
        trackWindow(w);
    }

    if (input()) {
        m_inputSpy = std::make_unique<CatInputSpy>(this);
        input()->installInputEventSpy(m_inputSpy.get());
    }

    m_repaintTimer.setSingleShot(false);
    m_repaintTimer.setInterval(16);
    connect(&m_repaintTimer, &QTimer::timeout, this, &CatCursorEffect::scheduleRepaint);
    m_repaintTimer.start();

    QDBusConnection::sessionBus().registerObject(
        QStringLiteral("/CatCursor"),
        this,
        QDBusConnection::ExportScriptableSlots | QDBusConnection::ExportScriptableSignals);

    checkCursorShape();
    updateCursorVisibility();
    scheduleRepaint();
}

CatCursorEffect::~CatCursorEffect()
{
    m_repaintTimer.stop();
    QDBusConnection::sessionBus().unregisterObject(QStringLiteral("/CatCursor"));
    m_inputSpy.reset(); // Automatically uninstalls from InputRedirection

    if (m_cursorHiddenByUs) {
        effects->showCursor();
        m_cursorHiddenByUs = false;
    }

    releaseGLResources();

    if (m_engine) {
        cat_engine_free(m_engine);
        m_engine = nullptr;
    }
}

bool CatCursorEffect::supported()
{
    return effects->isOpenGLCompositing();
}

bool CatCursorEffect::isActive() const
{
    return m_enabled && m_engine != nullptr;
}

int CatCursorEffect::requestedEffectChainPosition() const
{
    return 99;
}

bool CatCursorEffect::isSuppressed() const
{
    if (!m_enabled || m_screenLocked || m_colorPickerActive || m_isBlankCursor) {
        return true;
    }
    if (effects) {
        // Multi-monitor aware fullscreen check:
        // Only suppress when the pointer is actually over a fullscreen window's output,
        // so a fullscreen game or video on Monitor 2 never hides the companion on Monitor 1.
        const QPointF ptr = effects->cursorPos();
        const auto stack = effects->stackingOrder();
        for (auto it = stack.crbegin(); it != stack.crend(); ++it) {
            const EffectWindow *w = *it;
            if (!w || w->isDeleted() || !w->isVisible() || w->isMinimized()
                || w->isDesktop() || w->isDock() || w->isSpecialWindow() || w->isPopupWindow()) {
                continue;
            }
            if (w->frameGeometry().contains(ptr)) {
                return w->isFullScreen();
            }
        }
    }
    return false;
}

void CatCursorEffect::syncButtonStatesFromInput()
{
    if (!input()) return;
    const Qt::MouseButtons btns = input()->qtButtonStates();
    m_leftDown = btns.testFlag(Qt::LeftButton);
    m_rightDown = btns.testFlag(Qt::RightButton);
    m_otherDown = (btns & ~(Qt::LeftButton | Qt::RightButton)) != Qt::NoButton;
}

void CatCursorEffect::trackWindow(EffectWindow *w)
{
    if (!w || w->isDeleted() || w->isSpecialWindow() || w->isPopupWindow()) {
        return;
    }

    connect(w, &EffectWindow::windowStartUserMovedResized,
            this, &CatCursorEffect::onWindowStartUserMovedResized, Qt::UniqueConnection);
    connect(w, &EffectWindow::windowStepUserMovedResized,
            this, &CatCursorEffect::onWindowStepUserMovedResized, Qt::UniqueConnection);
    connect(w, &EffectWindow::windowFinishUserMovedResized,
            this, &CatCursorEffect::onWindowFinishUserMovedResized, Qt::UniqueConnection);
    connect(w, &EffectWindow::windowMaximizedStateChanged,
            this, &CatCursorEffect::onWindowMaximizedStateChanged, Qt::UniqueConnection);
    connect(w, &EffectWindow::minimizedChanged,
            this, &CatCursorEffect::onWindowMinimizedChanged, Qt::UniqueConnection);
    connect(w, &EffectWindow::windowFullScreenChanged,
            this, &CatCursorEffect::onWindowFullScreenChanged, Qt::UniqueConnection);
}

void CatCursorEffect::onWindowStartUserMovedResized(EffectWindow *win)
{
    if (!win) return;
    m_activeMoveResizeWin = win;
    m_userMovingWindow = win->isUserMove();
    m_userResizingWindow = win->isUserResize();
    m_dbgWinEvents++;
    updateCursorVisibility();
    wakeAnimator();
}

void CatCursorEffect::onWindowStepUserMovedResized(EffectWindow *, const RectF &)
{
    m_pointerPos = effects->cursorPos();
    wakeAnimator();
}

void CatCursorEffect::onWindowFinishUserMovedResized(EffectWindow *win)
{
    if (m_activeMoveResizeWin == win || !m_activeMoveResizeWin) {
        m_activeMoveResizeWin = nullptr;
        m_userMovingWindow = false;
        m_userResizingWindow = false;
    }
    syncButtonStatesFromInput();
    checkCursorShape();
    wakeAnimator();
}

void CatCursorEffect::onWindowMaximizedStateChanged(EffectWindow *win, bool horizontal, bool vertical)
{
    syncButtonStatesFromInput();
    checkCursorShape();
    if (!m_enabled || !m_windowReactions || !win || !win->isVisible() || win->isSpecialWindow()) {
        return;
    }
    m_dbgWinEvents++;
    m_pendingWindowEvent = (horizontal && vertical) ? 1 : 2;
    m_urgentStep = true;
    wakeAnimator();
    scheduleRepaint();
}

void CatCursorEffect::onWindowMinimizedChanged(EffectWindow *win)
{
    syncButtonStatesFromInput();
    checkCursorShape();
    if (!m_enabled || !m_windowReactions || !win || win->isSpecialWindow()) {
        return;
    }
    m_dbgWinEvents++;
    m_pendingWindowEvent = win->isMinimized() ? 3 : 4;
    m_urgentStep = true;
    wakeAnimator();
    scheduleRepaint();
}

void CatCursorEffect::onWindowFullScreenChanged(EffectWindow *)
{
    checkCursorShape();
    updateCursorVisibility();
    wakeAnimator();
}

void CatCursorEffect::untrackWindow(EffectWindow *w)
{
    if (!w) return;
    if (m_activeMoveResizeWin == w) {
        m_activeMoveResizeWin = nullptr;
        m_userMovingWindow = false;
        m_userResizingWindow = false;
        syncButtonStatesFromInput();
        checkCursorShape();
    }
}

bool CatCursorEffect::isPointerOverWindowChrome() const
{
    const auto stack = effects->stackingOrder();
    for (auto it = stack.crbegin(); it != stack.crend(); ++it) {
        EffectWindow *w = *it;
        if (!w || w->isDeleted() || !w->isVisible() || w->isMinimized()
            || w->isDesktop() || w->isDock() || w->isSpecialWindow() || w->isPopupWindow()) {
            continue;
        }
        if (w->frameGeometry().contains(m_pointerPos)) {
            return w->hasDecoration() && !w->clientGeometry().contains(m_pointerPos);
        }
    }
    return false;
}

bool CatCursorEffect::hasPendingAppLaunch(qint64 nowNs)
{
    if (m_pendingStartups.isEmpty()) return false;
    for (auto it = m_pendingStartups.begin(); it != m_pendingStartups.end();) {
        if (nowNs - it.value() > STARTUP_TIMEOUT_NS) {
            it = m_pendingStartups.erase(it);
        } else {
            ++it;
        }
    }
    return !m_pendingStartups.isEmpty();
}

void CatCursorEffect::wakeAnimator()
{
    if (!m_enabled) return;
    if (m_repaintTimer.interval() != 16) {
        m_repaintTimer.setInterval(16);
    }
    if (!m_repaintTimer.isActive()) {
        m_lastStepNs = m_clock.nsecsElapsed();
        m_repaintTimer.start();
        scheduleRepaint();
    }
}

void CatCursorEffect::onSpyMotion(PointerMotionEvent *event)
{
    if (!event || !m_enabled) return;
    m_dbgMotion++;
    m_pointerPos = event->position;
    // Keep held button states strictly synchronized with KWin so clicks/drags never stick
    // after window maximize, minimize, close, or popup dismissal.
    m_leftDown = event->buttons.testFlag(Qt::LeftButton);
    m_rightDown = event->buttons.testFlag(Qt::RightButton);
    m_otherDown = (event->buttons & ~(Qt::LeftButton | Qt::RightButton)) != Qt::NoButton;
    if (event->warp) {
        m_urgentStep = true;
    }
    wakeAnimator();
}

void CatCursorEffect::onSpyButton(PointerButtonEvent *event)
{
    if (!event || !m_enabled) return;
    m_dbgButtons++;
    m_pointerPos = event->position;
    const bool pressed = (event->state == PointerButtonState::Pressed);

    // Match both Qt::MouseButton and Linux evdev BTN_LEFT/RIGHT/MIDDLE/SIDE/EXTRA (0x110..0x117)
    const bool isLeft = (event->button == Qt::LeftButton) || (event->nativeButton == 0x110u);
    const bool isRight = (event->button == Qt::RightButton) || (event->nativeButton == 0x111u);
    const bool isOther = (event->button == Qt::MiddleButton)
        || (event->button == Qt::BackButton)
        || (event->button == Qt::ForwardButton)
        || (event->nativeButton >= 0x112u && event->nativeButton <= 0x117u)
        || (!isLeft && !isRight && (event->button != Qt::NoButton || event->nativeButton != 0));

    if (isLeft) {
        m_leftDown = pressed;
        if (pressed) m_leftClicks += 1;
    } else if (isRight) {
        m_rightDown = pressed;
        if (pressed) m_rightClicks += 1;
    } else if (isOther) {
        m_otherDown = pressed;
        if (pressed) m_otherClicks += 1;
    }

    if (pressed && m_engine && cat_engine_yarn_hit_test(m_engine, m_pointerPos.x(), m_pointerPos.y()) != 0) {
        if (isLeft) {
            cat_engine_yarn_grab(m_engine);
        } else if (isRight) {
            cat_engine_yarn_remove(m_engine);
        }
    }
    m_urgentStep = true;
    wakeAnimator();
    scheduleRepaint(); // Immediate 0ms visual feedback on click
}

void CatCursorEffect::onSpyTouch(const QPointF &pos, bool pressed, bool isMove)
{
    if (!m_enabled) return;
    if (!isMove) m_dbgButtons++;
    else m_dbgMotion++;
    if (!pos.isNull()) {
        m_pointerPos = pos;
    }
    m_leftDown = pressed;
    if (pressed && !isMove) {
        m_leftClicks += 1;
        if (m_engine && cat_engine_yarn_hit_test(m_engine, m_pointerPos.x(), m_pointerPos.y()) != 0) {
            cat_engine_yarn_grab(m_engine);
        }
    }
    m_urgentStep = true;
    wakeAnimator();
    scheduleRepaint();
}

void CatCursorEffect::onSpyAxis(PointerAxisEvent *event)
{
    if (!event || !m_enabled) return;
    m_dbgAxis++;
    m_pointerPos = event->position;
    double delta = (event->deltaV120 != 0)
        ? (static_cast<double>(event->deltaV120) / 120.0 * 6.0)
        : (event->delta * 0.4);
    if (event->inverted) {
        delta = -delta;
    }
    m_scrollAccum += delta;
    m_urgentStep = true;
    wakeAnimator();
    scheduleRepaint();
}

void CatCursorEffect::onSpyGestureScroll(double delta)
{
    if (!m_enabled) return;
    m_dbgAxis++;
    m_scrollAccum += delta;
    m_urgentStep = true;
    wakeAnimator();
}

void CatCursorEffect::onSpyTabletAxis(const QPointF &pos)
{
    if (!m_enabled) return;
    m_dbgMotion++;
    m_pointerPos = pos;
    wakeAnimator();
}

void CatCursorEffect::onSpyTabletButton(bool pressed)
{
    if (!m_enabled) return;
    m_dbgButtons++;
    m_rightDown = pressed;
    if (pressed) m_rightClicks += 1;
    m_urgentStep = true;
    wakeAnimator();
    scheduleRepaint();
}

void CatCursorEffect::onSpyKeyPressed(KeyboardKeyEvent *event)
{
    if (!m_enabled || !event) return;
    // Ignore pure modifier presses (Ctrl, Alt, Shift, Meta) so Ctrl+Click, Alt+Drag,
    // Meta+Maximize, etc. never trigger "hide while typing".
    if (isModifierOnlyKey(event->key)) {
        return;
    }
    m_dbgKeys++;
    m_typedSinceStep = true;
    if (m_hasFrame && m_frame.alpha > 0.005f) {
        wakeAnimator();
    }
}

void CatCursorEffect::checkCursorShape()
{
    m_isBusyCursor = false;
    m_isArrowCursor = true;
    m_isBlankCursor = false;

    Cursor *cur = Cursors::self() ? Cursors::self()->currentCursor() : nullptr;
    CursorSource *src = cur ? cur->source() : nullptr;

    if (m_trackedCursorSource != src) {
        if (m_trackedCursorSource) {
            disconnect(m_trackedCursorSource, &CursorSource::changed, this, &CatCursorEffect::checkCursorShape);
        }
        m_trackedCursorSource = src;
        if (src) {
            connect(src, &CursorSource::changed, this, &CatCursorEffect::checkCursorShape, Qt::UniqueConnection);
        }
    }

    if (!src || src->isBlank()) {
        m_isBlankCursor = true;
        m_isArrowCursor = false;
    } else if (auto *shapeSrc = qobject_cast<ShapeCursorSource *>(src)) {
        const QByteArray shape = shapeSrc->shape();
        m_isBusyCursor = isBusyShapeName(shape);
        m_isArrowCursor = isArrowShapeName(shape) || m_isBusyCursor;
    } else {
        // SurfaceCursorSource (Wayland client custom cursor surface):
        // Standard top-left arrows have hotspot in top-left quadrant (<= 25%);
        // resize arrows, text I-beams, crosshairs, grab hands have centered/offset hotspots.
        const QSizeF sz = src->size();
        const QPointF hs = src->hotspot();
        if (sz.width() > 4.0 && sz.height() > 4.0) {
            m_isArrowCursor = (hs.x() <= sz.width() * 0.25 && hs.y() <= sz.height() * 0.25);
        }
    }

    updateCursorVisibility();
    if (isSuppressed()) {
        if (!m_prevDirtyRect.isEmpty()) {
            effects->addRepaint(m_prevDirtyRect);
            m_prevDirtyRect = RectF();
        }
    } else {
        wakeAnimator();
    }
}

void CatCursorEffect::updateCursorVisibility()
{
    bool wantHidden = false;
    if (!isSuppressed()) {
        if (m_config.hide_pointer >= 2) {
            wantHidden = true;
        } else if (m_config.hide_pointer == 1) {
            // Smart mode: hide only the normal arrow (and busy spinner while cat shows Loading);
            // always show native system cursors for resize, text I-beam, hand, move, grab, crosshair, etc.
            wantHidden = m_isArrowCursor && !m_userResizingWindow;
        }
    }

    if (wantHidden && !m_cursorHiddenByUs) {
        effects->hideCursor();
        m_cursorHiddenByUs = true;
    } else if (!wantHidden && m_cursorHiddenByUs) {
        effects->showCursor();
        m_cursorHiddenByUs = false;
    }
}

void CatCursorEffect::scheduleRepaint()
{
    if (!m_enabled) return;

    if (isSuppressed()) {
        if (!m_prevDirtyRect.isEmpty()) {
            effects->addRepaint(m_prevDirtyRect);
            m_prevDirtyRect = RectF();
        }
        return;
    }

    if (!m_hasFrame) {
        const QPointF p = effects->cursorPos();
        effects->addRepaint(RectF(p.x() - 200.0, p.y() - 200.0, 400.0, 400.0));
        return;
    }

    // Tight dirty bounding box — never repaints the full screen
    RectF current;
    if (m_frame.dirty_rect[2] > m_frame.dirty_rect[0] && m_frame.dirty_rect[3] > m_frame.dirty_rect[1]) {
        current = RectF(m_frame.dirty_rect[0],
                        m_frame.dirty_rect[1],
                        m_frame.dirty_rect[2] - m_frame.dirty_rect[0],
                        m_frame.dirty_rect[3] - m_frame.dirty_rect[1]);
    }
    if (m_frame.alpha > 0.005f && m_frame.show_dot != 0 && m_cursorHiddenByUs) {
        const RectF dotR(m_pointerPos.x() - 16.0, m_pointerPos.y() - 16.0, 32.0, 32.0);
        current = current.isEmpty() ? dotR : current.united(dotR);
    }
    if (m_yarn.present != 0) {
        const RectF yr(m_yarn.x - 36.0, m_yarn.y - 36.0, 72.0, 72.0);
        current = current.isEmpty() ? yr : current.united(yr);
    }

    RectF dirty = current;
    if (!m_prevDirtyRect.isEmpty()) {
        dirty = dirty.isEmpty() ? m_prevDirtyRect : dirty.united(m_prevDirtyRect);
    }
    m_prevDirtyRect = current;

    if (!dirty.isEmpty()) {
        effects->addRepaint(dirty);
    }
}

void CatCursorEffect::prePaintScreen(ScreenPrePaintData &data)
{
    if (m_enabled && m_engine && !isSuppressed()) {
        const qint64 nowNs = m_clock.nsecsElapsed();
        // Advance simulation at most once per compositor tick across multi-monitor outputs,
        // unless an urgent click/scroll/window event just arrived.
        if (m_urgentStep || (nowNs - m_lastStepNs >= 4'000'000)) {
            const double dt = std::clamp(static_cast<double>(nowNs - m_lastStepNs) * 1e-9, 0.001, 0.05);
            m_lastStepNs = nowNs;
            m_urgentStep = false;

            m_pointerPos = effects->cursorPos();
            m_overWindowChrome = isPointerOverWindowChrome();

            if (m_yarn.present != 0 || (m_stepCounter % 60) == 0) {
                const auto screens = effects->screens();
                if (!screens.isEmpty()) {
                    CatMonitorRect mons[32];
                    size_t monCount = 0;
                    uint32_t maxHz = 60;
                    for (LogicalOutput *out : screens) {
                        if (!out || monCount >= 32) continue;
                        const Rect g = out->geometry();
                        if (g.width() > 64 && g.height() > 64) {
                            mons[monCount++] = CatMonitorRect{
                                static_cast<double>(g.left()),
                                static_cast<double>(g.top()),
                                static_cast<double>(g.width()),
                                static_cast<double>(g.height()),
                                static_cast<float>(out->scale()),
                                0u,
                            };
                        }
                        const uint32_t hz = static_cast<uint32_t>(out->refreshRate() / 1000);
                        if (hz > maxHz) maxHz = hz;
                    }
                    if (monCount > 0) {
                        cat_engine_set_monitors(m_engine, mons, monCount);
                    }
                    cat_engine_set_max_fps(m_engine, std::clamp(maxHz, 60u, 240u));
                } else if (m_yarn.present != 0) {
                    const Rect vg = effects->virtualScreenGeometry();
                    if (vg.width() > 64 && vg.height() > 64) {
                        cat_engine_yarn_set_bounds(m_engine, vg.left(), vg.top(), vg.right(), vg.bottom());
                    }
                }
            }

            const bool appLaunching = m_windowReactions && hasPendingAppLaunch(nowNs);
            const bool wantSmall = (!m_isArrowCursor && !m_isBusyCursor)
                || m_userResizingWindow
                || m_overWindowChrome;

            CatMouseInput in{};
            in.screen_x = m_pointerPos.x();
            in.screen_y = m_pointerPos.y();
            in.left = m_leftDown ? 1 : 0;
            in.right = m_rightDown ? 1 : 0;
            in.other = m_otherDown ? 1 : 0;
            in.busy = (m_isBusyCursor || appLaunching) ? 1 : 0;
            in.small = wantSmall ? 1 : 0;
            in.typed = m_typedSinceStep ? 1 : 0;
            in.dragging_window = (m_windowReactions && m_userMovingWindow) ? 1 : 0;
            in.window_event = m_windowReactions ? m_pendingWindowEvent : 0;
            in.left_clicks = m_leftClicks;
            in.right_clicks = m_rightClicks;
            in.other_clicks = m_otherClicks;
            in.scroll = m_scrollAccum;
            in.has_volume = m_pendingVolume ? 1 : 0;
            in.volume = m_pendingVolumeVal;

            m_leftClicks = 0;
            m_rightClicks = 0;
            m_otherClicks = 0;
            m_scrollAccum = 0.0;
            m_typedSinceStep = false;
            m_pendingVolume = false;
            m_pendingWindowEvent = 0;

            m_frame = cat_engine_step(m_engine, dt, in);
            m_toySpot = cat_engine_toy_spot(m_engine);
            m_yarn = cat_engine_yarn_state(m_engine);
            m_sticker = cat_engine_sticker(m_engine);
            m_hasFrame = true;
            m_stepCounter++;

            if (m_frame.cue >= 0) {
                Q_EMIT soundCue(m_frame.cue, static_cast<int>(m_frame.animal));
            }

            // Aggressive power saving: stop timer completely when hidden while typing!
            const bool completelySleepingHidden = (m_frame.alpha <= 0.005f)
                && (m_frame.spark_count == 0)
                && (m_yarn.moving == 0)
                && m_prevDirtyRect.isEmpty();
            if (completelySleepingHidden) {
                m_repaintTimer.stop();
            } else {
                const int wantMs = (m_frame.want_fps <= 15) ? 66 : (m_frame.want_fps <= 30 ? 33 : 16);
                if (m_repaintTimer.interval() != wantMs) {
                    m_repaintTimer.setInterval(wantMs);
                }
            }
        }
    }
    effects->prePaintScreen(data);
}

QByteArray CatCursorEffect::loadShaderSource(const QString &resPath, bool gles) const
{
    QFile f(resPath);
    if (!f.open(QIODevice::ReadOnly)) {
        qCWarning(KWIN_CATCURSOR) << "Failed to open shader resource:" << resPath;
        return {};
    }
    QByteArray header = gles
        ? QByteArrayLiteral("#version 300 es\nprecision highp float;\n")
        : QByteArrayLiteral("#version 330 core\n");
    return header + f.readAll();
}

void CatCursorEffect::ensureGLResources()
{
    if (m_glInitialized || m_glFailed) return;

    EglContext *ctx = EglContext::currentContext();
    const bool gles = ctx && ctx->openglVersionString().contains("OpenGL ES");

    auto *sm = ShaderManager::instance();
    m_catShader = sm->loadShaderFromCode(
        loadShaderSource(QStringLiteral(":/catcursor/shaders/cat.vert"), gles),
        loadShaderSource(QStringLiteral(":/catcursor/shaders/cat.frag"), gles));
    m_dotShader = sm->loadShaderFromCode(
        loadShaderSource(QStringLiteral(":/catcursor/shaders/cat.vert"), gles),
        loadShaderSource(QStringLiteral(":/catcursor/shaders/dot.frag"), gles));
    m_texShader = sm->loadShaderFromCode(
        loadShaderSource(QStringLiteral(":/catcursor/shaders/cat.vert"), gles),
        loadShaderSource(QStringLiteral(":/catcursor/shaders/tex.frag"), gles));
    m_sparkShader = sm->loadShaderFromCode(
        loadShaderSource(QStringLiteral(":/catcursor/shaders/spark.vert"), gles),
        loadShaderSource(QStringLiteral(":/catcursor/shaders/spark.frag"), gles));

    if (!m_catShader || !m_dotShader || !m_texShader || !m_sparkShader) {
        qCWarning(KWIN_CATCURSOR) << "Failed to compile Cat Cursor GLSL shaders";
        m_glFailed = true;
        return;
    }

    m_catMvpLoc = m_catShader->uniformLocation("modelViewProjectionMatrix");
    m_catUniformsLoc = m_catShader->uniformLocation("u");
    m_catBoundsLoc = m_catShader->uniformLocation("uBounds");
    m_catPrimsTexLoc = m_catShader->uniformLocation("uPrimsTex");
    m_catAlphaLoc = m_catShader->uniformLocation("uAlpha");

    m_dotMvpLoc = m_dotShader->uniformLocation("modelViewProjectionMatrix");
    m_dotRadiusLoc = m_dotShader->uniformLocation("uRadius");
    m_dotAlphaLoc = m_dotShader->uniformLocation("uAlpha");

    m_texMvpLoc = m_texShader->uniformLocation("modelViewProjectionMatrix");
    m_texSamplerLoc = m_texShader->uniformLocation("uTex");
    m_texAlphaLoc = m_texShader->uniformLocation("uAlpha");

    m_sparkMvpLoc = m_sparkShader->uniformLocation("modelViewProjectionMatrix");
    m_sparkTexLoc = m_sparkShader->uniformLocation("uSparksTex");
    m_sparkAlphaLoc = m_sparkShader->uniformLocation("uAlpha");

    auto makeFloatTex = [](GLuint &id, int w, int h) {
        glGenTextures(1, &id);
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA32F, w, h, 0, GL_RGBA, GL_FLOAT, nullptr);
    };
    makeFloatTex(m_primsTex, 5, MAX_PRIMS);
    makeFloatTex(m_sparksTex, 3, MAX_SPARKS);

    auto makeLinearTex = [](GLuint &id) {
        glGenTextures(1, &id);
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    };
    makeLinearTex(m_fxTex);
    makeLinearTex(m_toyBehindTex);
    makeLinearTex(m_yarnTex);
    glBindTexture(GL_TEXTURE_2D, 0);

    m_glInitialized = true;
}

void CatCursorEffect::releaseGLResources()
{
    m_catShader.reset();
    m_dotShader.reset();
    m_texShader.reset();
    m_sparkShader.reset();
    auto delTex = [](GLuint &id) {
        if (id != 0) {
            glDeleteTextures(1, &id);
            id = 0;
        }
    };
    delTex(m_primsTex);
    delTex(m_sparksTex);
    delTex(m_fxTex);
    delTex(m_toyBehindTex);
    delTex(m_yarnTex);
    m_fxTexW = m_fxTexH = 0;
    m_toyBehindTexW = m_toyBehindTexH = 0;
    m_yarnTexW = m_yarnTexH = 0;
    m_glInitialized = false;
}

void CatCursorEffect::uploadTex2D(GLuint tex, int &curW, int &curH, const QImage &img)
{
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, tex);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
    if (curW != img.width() || curH != img.height()) {
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, img.width(), img.height(), 0, GL_RGBA, GL_UNSIGNED_BYTE, img.constBits());
        curW = img.width();
        curH = img.height();
    } else {
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, img.width(), img.height(), GL_RGBA, GL_UNSIGNED_BYTE, img.constBits());
    }
}

void CatCursorEffect::drawBoundTextureQuad(GLuint tex, const RectF &r, const QMatrix4x4 &mvp, float alpha)
{
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, tex);

    ShaderBinder binder(m_texShader.get());
    m_texShader->setUniform(m_texMvpLoc, mvp);
    m_texShader->setUniform(m_texSamplerLoc, 0);
    m_texShader->setUniform(m_texAlphaLoc, alpha);

    const float l = static_cast<float>(r.left());
    const float t = static_cast<float>(r.top());
    const float rg = static_cast<float>(r.right());
    const float b = static_cast<float>(r.bottom());

    const std::array<GLVertex2D, 6> verts = {
        GLVertex2D{QVector2D(l,  t), QVector2D(0.0f, 0.0f)},
        GLVertex2D{QVector2D(rg, t), QVector2D(1.0f, 0.0f)},
        GLVertex2D{QVector2D(rg, b), QVector2D(1.0f, 1.0f)},
        GLVertex2D{QVector2D(l,  t), QVector2D(0.0f, 0.0f)},
        GLVertex2D{QVector2D(rg, b), QVector2D(1.0f, 1.0f)},
        GLVertex2D{QVector2D(l,  b), QVector2D(0.0f, 1.0f)},
    };
    GLVertexBuffer *vbo = GLVertexBuffer::streamingBuffer();
    vbo->reset();
    vbo->setVertices(verts);
    vbo->render(GL_TRIANGLES);
    glBindTexture(GL_TEXTURE_2D, 0);
}

bool CatCursorEffect::paintScreen(const RenderTarget &renderTarget,
                                  const RenderViewport &viewport,
                                  int mask,
                                  const Region &deviceRegion,
                                  LogicalOutput *screen)
{
    if (!effects->paintScreen(renderTarget, viewport, mask, deviceRegion, screen)) {
        return false;
    }
    if (isSuppressed() || !m_hasFrame || !m_engine) {
        return true;
    }
    if (m_frame.alpha <= 0.005f && m_yarn.present == 0) {
        return true;
    }

    ensureGLResources();
    if (!m_glInitialized) {
        return true;
    }

    const double vScale = viewport.scale();
    QMatrix4x4 mvp = viewport.projectionMatrix();
    mvp.scale(static_cast<float>(vScale), static_cast<float>(vScale), 1.0f);

    glEnable(GL_BLEND);
    glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
    GLVertexBuffer *vbo = GLVertexBuffer::streamingBuffer();

    // 0. Throwable desktop yarn ball (cached texture — only repainted when spin/theme/dpi changes)
    if (m_yarn.present != 0) {
        const RectF yarnRect(m_yarn.x - 32.0, m_yarn.y - 32.0, 64.0, 64.0);
        if (viewport.renderRect().intersects(yarnRect)) {
            const int px = std::clamp(static_cast<int>(std::round(64.0 * vScale)), 32, 256);
            if (px != m_lastYarnPx || m_redLook != m_lastYarnRed || std::abs(m_yarn.spin - m_lastYarnSpin) > 0.005) {
                if (m_yarnBuf.width() != px || m_yarnBuf.height() != px) {
                    m_yarnBuf = QImage(px, px, QImage::Format_RGBA8888_Premultiplied);
                }
                m_yarnBuf.fill(Qt::transparent);
                QPainter yp(&m_yarnBuf);
                Cat2D::paintYarnBall(yp, px, m_yarn.spin, m_redLook);
                yp.end();
                uploadTex2D(m_yarnTex, m_yarnTexW, m_yarnTexH, m_yarnBuf);
                m_lastYarnPx = px;
                m_lastYarnRed = m_redLook;
                m_lastYarnSpin = m_yarn.spin;
            }
            drawBoundTextureQuad(m_yarnTex, yarnRect, mvp, 1.0f);
        }
    }

    if (m_frame.alpha > 0.005f) {
        // 1. Batched superhero sparks — 1 SINGLE draw call for all particles!
        if (m_frame.spark_count > 0) {
            const RectF sb(m_frame.spark_bounds[0], m_frame.spark_bounds[1],
                           m_frame.spark_bounds[2] - m_frame.spark_bounds[0],
                           m_frame.spark_bounds[3] - m_frame.spark_bounds[1]);
            if (viewport.renderRect().intersects(sb)) {
                const CatSpark *sparks = cat_engine_sparks(m_engine);
                const int count = std::min<int>(static_cast<int>(m_frame.spark_count), MAX_SPARKS);
                if (sparks && count > 0) {
                    glActiveTexture(GL_TEXTURE0);
                    glBindTexture(GL_TEXTURE_2D, m_sparksTex);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 3, count, GL_RGBA, GL_FLOAT, sparks);

                    m_sparkVerts.clear();
                    m_sparkVerts.reserve(static_cast<size_t>(count) * 6);
                    for (int i = 0; i < count; ++i) {
                        const CatSpark &sp = sparks[i];
                        const float ax = sp.ab[0], ay = sp.ab[1], bx = sp.ab[2], by = sp.ab[3];
                        float dx = bx - ax, dy = by - ay;
                        const float l = std::hypot(dx, dy);
                        if (l > 0.001f) { dx /= l; dy /= l; } else { dx = 1.0f; dy = 0.0f; }
                        const float r = std::max(sp.shape[0], sp.shape[1]);
                        const float pad = (sp.shape[2] < 0.5f) ? (r * 4.0f + 3.0f) : (r * 1.5f + 2.0f);
                        const float nx = -dy, ny = dx;
                        const QVector2D tc(static_cast<float>(i), 0.0f);

                        auto c = [&](float cx, float cy) -> QVector2D {
                            const float baseX = (cx > 0.0f) ? bx : ax;
                            const float baseY = (cx > 0.0f) ? by : ay;
                            return QVector2D(baseX + dx * cx * pad + nx * cy * pad,
                                             baseY + dy * cx * pad + ny * cy * pad);
                        };
                        const QVector2D p0 = c(-1.0f, -1.0f);
                        const QVector2D p1 = c( 1.0f, -1.0f);
                        const QVector2D p2 = c( 1.0f,  1.0f);
                        const QVector2D p3 = c(-1.0f,  1.0f);
                        m_sparkVerts.push_back(GLVertex2D{p0, tc});
                        m_sparkVerts.push_back(GLVertex2D{p1, tc});
                        m_sparkVerts.push_back(GLVertex2D{p2, tc});
                        m_sparkVerts.push_back(GLVertex2D{p0, tc});
                        m_sparkVerts.push_back(GLVertex2D{p2, tc});
                        m_sparkVerts.push_back(GLVertex2D{p3, tc});
                    }

                    ShaderBinder binder(m_sparkShader.get());
                    m_sparkShader->setUniform(m_sparkMvpLoc, mvp);
                    m_sparkShader->setUniform(m_sparkTexLoc, 0);
                    m_sparkShader->setUniform(m_sparkAlphaLoc, m_frame.alpha);

                    vbo->reset();
                    vbo->setVertices(m_sparkVerts);
                    vbo->render(GL_TRIANGLES);
                    glBindTexture(GL_TEXTURE_2D, 0);
                }
            }
        }

        const RectF catRect(m_frame.quad_left, m_frame.quad_top, m_frame.quad_width, m_frame.quad_height);
        if (viewport.renderRect().intersects(catRect)) {
            const int quadPxW = std::clamp(static_cast<int>(std::round(m_frame.quad_width * vScale)), 16, 768);
            const int quadPxH = std::clamp(static_cast<int>(std::round(m_frame.quad_height * vScale)), 16, 768);

            // 2a. Toy behind the cat (reused buffer, rendered once per step)
            if (m_toySpot.show > 0.02f && m_toySpot.behind_cat != 0) {
                if (m_toyBehindRenderedStep != m_stepCounter || m_toyBehindBuf.width() != quadPxW || m_toyBehindBuf.height() != quadPxH) {
                    if (m_toyBehindBuf.width() != quadPxW || m_toyBehindBuf.height() != quadPxH) {
                        m_toyBehindBuf = QImage(quadPxW, quadPxH, QImage::Format_RGBA8888_Premultiplied);
                    }
                    m_toyBehindBuf.fill(Qt::transparent);
                    QPainter fp(&m_toyBehindBuf);
                    Cat2D::paintEffects(fp, quadPxW, quadPxH, m_frame, m_toySpot, m_saysText, m_redLook, true, false);
                    fp.end();
                    uploadTex2D(m_toyBehindTex, m_toyBehindTexW, m_toyBehindTexH, m_toyBehindBuf);
                    m_toyBehindRenderedStep = m_stepCounter;
                }
                drawBoundTextureQuad(m_toyBehindTex, catRect, mvp, m_frame.alpha);
            }

            // 2b. Character body (Sticker mode OR GPU SDF shader with AABB early discard)
            if (m_frame.is_picture != 0) {
                if (m_fxRenderedStep != m_stepCounter || m_fxBuf.width() != quadPxW || m_fxBuf.height() != quadPxH) {
                    if (m_fxBuf.width() != quadPxW || m_fxBuf.height() != quadPxH) {
                        m_fxBuf = QImage(quadPxW, quadPxH, QImage::Format_RGBA8888_Premultiplied);
                    }
                    m_fxBuf.fill(Qt::transparent);
                    QPainter sp(&m_fxBuf);
                    Cat2D::paintSticker(sp, quadPxW, quadPxH, m_sticker, m_customImage, m_emoji);
                    const bool needFrontToy = (m_toySpot.show > 0.02f && m_toySpot.behind_cat == 0);
                    if (m_frame.fx_active != 0 || needFrontToy) {
                        Cat2D::paintEffects(sp, quadPxW, quadPxH, m_frame, m_toySpot, m_saysText, m_redLook, needFrontToy, m_frame.fx_active != 0);
                    }
                    sp.end();
                    uploadTex2D(m_fxTex, m_fxTexW, m_fxTexH, m_fxBuf);
                    m_fxRenderedStep = m_stepCounter;
                }
                drawBoundTextureQuad(m_fxTex, catRect, mvp, m_frame.alpha);
            } else {
                if (m_frame.prim_count > 0) {
                    const CatUniforms *uPtr = cat_engine_uniforms(m_engine);
                    const CatPrim *pPtr = cat_engine_prims(m_engine);
                    if (uPtr && pPtr) {
                        CatUniforms u = *uPtr;
                        const float pxPerUnit = m_frame.scale * static_cast<float>(vScale);
                        const float fW = static_cast<float>(m_frame.quad_width * vScale);
                        const float fH = static_cast<float>(m_frame.quad_height * vScale);
                        u.view[0] = pxPerUnit;
                        u.view[1] = fH;

                        glActiveTexture(GL_TEXTURE0);
                        glBindTexture(GL_TEXTURE_2D, m_primsTex);
                        const int count = std::min<int>(static_cast<int>(m_frame.prim_count), MAX_PRIMS);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 5, count, GL_RGBA, GL_FLOAT, pPtr);

                        ShaderBinder binder(m_catShader.get());
                        m_catShader->setUniform(m_catMvpLoc, mvp);
                        glUniform4fv(m_catUniformsLoc, 16, &u.view[0]);
                        m_catShader->setUniform(m_catBoundsLoc, QVector4D(
                            m_frame.canvas_bounds[0], m_frame.canvas_bounds[1],
                            m_frame.canvas_bounds[2], m_frame.canvas_bounds[3]));
                        m_catShader->setUniform(m_catPrimsTexLoc, 0);
                        m_catShader->setUniform(m_catAlphaLoc, m_frame.alpha);

                        const float l = static_cast<float>(m_frame.quad_left);
                        const float t = static_cast<float>(m_frame.quad_top);
                        const float r = static_cast<float>(m_frame.quad_left + m_frame.quad_width);
                        const float b = static_cast<float>(m_frame.quad_top + m_frame.quad_height);

                        const std::array<GLVertex2D, 6> verts = {
                            GLVertex2D{QVector2D(l, t), QVector2D(0.0f, 0.0f)},
                            GLVertex2D{QVector2D(r, t), QVector2D(fW,   0.0f)},
                            GLVertex2D{QVector2D(r, b), QVector2D(fW,   fH)},
                            GLVertex2D{QVector2D(l, t), QVector2D(0.0f, 0.0f)},
                            GLVertex2D{QVector2D(r, b), QVector2D(fW,   fH)},
                            GLVertex2D{QVector2D(l, b), QVector2D(0.0f, fH)},
                        };

                        vbo->reset();
                        vbo->setVertices(verts);
                        vbo->render(GL_TRIANGLES);
                        glBindTexture(GL_TEXTURE_2D, 0);
                    }
                }

                // 2c. 2D FX + front toy (only painted when actually active, reused buffer)
                const bool needFrontToy = (m_toySpot.show > 0.02f && m_toySpot.behind_cat == 0);
                if (m_frame.fx_active != 0 || needFrontToy) {
                    if (m_fxRenderedStep != m_stepCounter || m_fxBuf.width() != quadPxW || m_fxBuf.height() != quadPxH) {
                        if (m_fxBuf.width() != quadPxW || m_fxBuf.height() != quadPxH) {
                            m_fxBuf = QImage(quadPxW, quadPxH, QImage::Format_RGBA8888_Premultiplied);
                        }
                        m_fxBuf.fill(Qt::transparent);
                        QPainter fp(&m_fxBuf);
                        Cat2D::paintEffects(fp, quadPxW, quadPxH, m_frame, m_toySpot, m_saysText, m_redLook, needFrontToy, m_frame.fx_active != 0);
                        fp.end();
                        uploadTex2D(m_fxTex, m_fxTexW, m_fxTexH, m_fxBuf);
                        m_fxRenderedStep = m_stepCounter;
                    }
                    drawBoundTextureQuad(m_fxTex, catRect, mvp, m_frame.alpha);
                }
            }
        }
    }

    // 3. Pointer dot (when system cursor is hidden)
    if (m_frame.show_dot != 0 && m_cursorHiddenByUs) {
        const float half = 10.0f;
        const float px = static_cast<float>(m_pointerPos.x());
        const float py = static_cast<float>(m_pointerPos.y());
        const RectF dotRect(px - half, py - half, half * 2.0f, half * 2.0f);
        if (viewport.renderRect().intersects(dotRect)) {
            ShaderBinder binder(m_dotShader.get());
            m_dotShader->setUniform(m_dotMvpLoc, mvp);
            m_dotShader->setUniform(m_dotRadiusLoc, 4.5f);
            m_dotShader->setUniform(m_dotAlphaLoc, 1.0f);

            const std::array<GLVertex2D, 6> verts = {
                GLVertex2D{QVector2D(px - half, py - half), QVector2D(-half, -half)},
                GLVertex2D{QVector2D(px + half, py - half), QVector2D( half, -half)},
                GLVertex2D{QVector2D(px + half, py + half), QVector2D( half,  half)},
                GLVertex2D{QVector2D(px - half, py - half), QVector2D(-half, -half)},
                GLVertex2D{QVector2D(px + half, py + half), QVector2D( half,  half)},
                GLVertex2D{QVector2D(px - half, py + half), QVector2D(-half,  half)},
            };

            vbo->reset();
            vbo->setVertices(verts);
            vbo->render(GL_TRIANGLES);
        }
    }

    glDisable(GL_BLEND);
    return true;
}

void CatCursorEffect::postPaintScreen()
{
    effects->postPaintScreen();
}

void CatCursorEffect::syncStyleMetaFromJson(const QString &json)
{
    const QJsonDocument doc = QJsonDocument::fromJson(json.toUtf8());
    if (!doc.isObject()) return;
    const QJsonObject o = doc.object();
    if (o.contains(QStringLiteral("word"))) {
        m_saysText = o.value(QStringLiteral("word")).toString(QStringLiteral("MEOW!"));
    }
    if (o.contains(QStringLiteral("emoji"))) {
        m_emoji = o.value(QStringLiteral("emoji")).toString(QStringLiteral("🐸"));
    }
    const QString imgPath = o.value(QStringLiteral("imageFile")).toString();
    if (imgPath != m_imageFile) {
        m_imageFile = imgPath;
        if (!imgPath.isEmpty() && QFile::exists(imgPath)) {
            m_customImage = QImage(imgPath).convertToFormat(QImage::Format_RGBA8888_Premultiplied);
        } else {
            m_customImage = QImage();
        }
    }
}

// ---- D-Bus controls ----

void CatCursorEffect::setEnabled(bool enabled)
{
    if (m_enabled == enabled) return;
    m_enabled = enabled;
    updateCursorVisibility();
    if (m_enabled) {
        checkCursorShape();
        wakeAnimator();
    } else {
        m_repaintTimer.stop();
        if (!m_prevDirtyRect.isEmpty()) {
            effects->addRepaint(m_prevDirtyRect);
            m_prevDirtyRect = RectF();
        }
    }
}

bool CatCursorEffect::isEnabled() const { return m_enabled; }

void CatCursorEffect::toggle() { setEnabled(!m_enabled); }

bool CatCursorEffect::setStyle(const QString &styleId)
{
    if (!m_engine) return false;
    const QByteArray utf8 = styleId.toUtf8();
    if (cat_engine_set_style_by_id(m_engine, utf8.constData()) != 0) {
        syncStyleMetaFromJson(currentStyleJson());
        wakeAnimator();
        return true;
    }
    return false;
}

bool CatCursorEffect::setStyleJson(const QString &json)
{
    if (!m_engine) return false;
    const QByteArray utf8 = json.toUtf8();
    if (cat_engine_set_style_json(m_engine, utf8.constData()) != 0) {
        syncStyleMetaFromJson(json);
        wakeAnimator();
        return true;
    }
    return false;
}

QString CatCursorEffect::currentStyleJson() const
{
    if (!m_engine) return {};
    char buf[4096];
    const size_t n = cat_engine_get_style_json(m_engine, buf, sizeof(buf));
    return QString::fromUtf8(buf, static_cast<int>(n));
}

void CatCursorEffect::nextStyle()
{
    if (!m_engine) return;
    const uint32_t count = cat_engine_style_count(m_engine);
    if (count > 0) {
        m_styleIndex = (m_styleIndex + 1) % count;
        cat_engine_set_style_index(m_engine, m_styleIndex);
        syncStyleMetaFromJson(currentStyleJson());
        wakeAnimator();
    }
}

void CatCursorEffect::setSize(double percent)
{
    m_config.size_percent = std::clamp(percent, 25.0, 250.0);
    if (m_engine) cat_engine_set_config(m_engine, m_config);
    wakeAnimator();
}

void CatCursorEffect::setOpacity(double opacity)
{
    m_config.opacity = std::clamp(opacity, 0.1, 1.0);
    if (m_engine) cat_engine_set_config(m_engine, m_config);
    wakeAnimator();
}

void CatCursorEffect::setHidePointerMode(int mode)
{
    m_config.hide_pointer = static_cast<uint8_t>(std::clamp(mode, 0, 2));
    if (m_engine) cat_engine_set_config(m_engine, m_config);
    updateCursorVisibility();
    wakeAnimator();
}

void CatCursorEffect::setHidePointer(bool hide) { setHidePointerMode(hide ? 2 : 0); }

void CatCursorEffect::setShowDot(bool show)
{
    m_config.show_dot = show ? 1 : 0;
    if (m_engine) cat_engine_set_config(m_engine, m_config);
    wakeAnimator();
}

void CatCursorEffect::setHideTyping(bool hide)
{
    m_config.hide_typing = hide ? 1 : 0;
    if (m_engine) cat_engine_set_config(m_engine, m_config);
}

void CatCursorEffect::setAllowSleep(bool allow)
{
    m_config.allow_sleep = allow ? 1 : 0;
    if (m_engine) cat_engine_set_config(m_engine, m_config);
}

void CatCursorEffect::setWindowReactions(bool enabled)
{
    m_windowReactions = enabled;
}

void CatCursorEffect::setToy(uint toyId)
{
    m_config.toy = toyId;
    if (m_engine) cat_engine_set_config(m_engine, m_config);
}

void CatCursorEffect::setLookRed(bool red)
{
    m_redLook = red;
    wakeAnimator();
}

void CatCursorEffect::setSaysText(const QString &says)
{
    if (!says.isEmpty()) m_saysText = says;
}

void CatCursorEffect::toggleYarn()
{
    if (!m_engine) return;
    const CatYarnState st = cat_engine_yarn_state(m_engine);
    if (st.present != 0) {
        cat_engine_yarn_remove(m_engine);
    } else {
        const QPointF p = effects->cursorPos();
        Rect g = effects->virtualScreenGeometry();
        if (g.width() <= 64 || g.height() <= 64) {
            g = Rect(0, 0, 1920, 1080);
            if (LogicalOutput *out = effects->screenAt(p.toPoint())) {
                g = out->geometry();
            }
        }
        cat_engine_yarn_toss(m_engine, p.x(), p.y(), g.left(), g.top(), g.right(), g.bottom());
    }
    wakeAnimator();
}

bool CatCursorEffect::hasYarn() const
{
    return m_engine && cat_engine_yarn_state(m_engine).present != 0;
}

void CatCursorEffect::triggerMeow(double loudness)
{
    m_pendingVolume = true;
    m_pendingVolumeVal = static_cast<float>(std::clamp(loudness, 0.0, 1.0));
    wakeAnimator();
}

QString CatCursorEffect::debugState() const
{
    return QStringLiteral("v5-fullmouse spy=%1 enabled=%2 hidden=%3 arrow=%4 small=%5 act=%6 btn=%7 axis=%8 mot=%9 keys=%10 win=%11")
        .arg(m_inputSpy ? 1 : 0)
        .arg(m_enabled ? 1 : 0)
        .arg(m_cursorHiddenByUs ? 1 : 0)
        .arg(m_isArrowCursor ? 1 : 0)
        .arg(((!m_isArrowCursor && !m_isBusyCursor) || m_userResizingWindow || m_overWindowChrome) ? 1 : 0)
        .arg(m_frame.act)
        .arg(m_dbgButtons)
        .arg(m_dbgAxis)
        .arg(m_dbgMotion)
        .arg(m_dbgKeys)
        .arg(m_dbgWinEvents);
}

} // namespace KWin
