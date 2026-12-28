#pragma once

#include "catcursor_core.h"

#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <input_event_spy.h>
#include <opengl/glshader.h>
#include <opengl/glvertexbuffer.h>

#include <QElapsedTimer>
#include <QHash>
#include <QImage>
#include <QPointF>
#include <QPointer>
#include <QString>
#include <QTimer>
#include <epoxy/gl.h>
#include <memory>
#include <vector>

namespace KWin
{

class CatCursorEffect;
class CursorSource;

/// Passive global input spy: sees every pointer motion, click, scroll, gesture,
/// touch, stylus, and keypress across all Wayland/XWayland clients without
/// grabbing or blocking input.
class CatInputSpy final : public InputEventSpy
{
public:
    explicit CatInputSpy(CatCursorEffect *owner);
    void pointerMotion(PointerMotionEvent *event) override;
    void pointerButton(PointerButtonEvent *event) override;
    void pointerAxis(PointerAxisEvent *event) override;
    void keyboardKey(KeyboardKeyEvent *event) override;
    void touchDown(TouchDownEvent *event) override;
    void touchMotion(TouchMotionEvent *event) override;
    void touchUp(TouchUpEvent *event) override;
    void pinchGestureUpdate(PointerPinchGestureUpdateEvent *event) override;
    void swipeGestureUpdate(PointerSwipeGestureUpdateEvent *event) override;
    void tabletToolProximityEvent(TabletToolProximityEvent *event) override;
    void tabletToolAxisEvent(TabletToolAxisEvent *event) override;
    void tabletToolTipEvent(TabletToolTipEvent *event) override;
    void tabletToolButtonEvent(TabletToolButtonEvent *event) override;

private:
    CatCursorEffect *m_owner;
};

class CatCursorEffect final : public Effect
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.kwin.CatCursor")

public:
    CatCursorEffect();
    ~CatCursorEffect() override;

    static bool supported();

    bool isActive() const override;
    int requestedEffectChainPosition() const override;

    void prePaintScreen(ScreenPrePaintData &data) override;
    bool paintScreen(const RenderTarget &renderTarget,
                     const RenderViewport &viewport,
                     int mask,
                     const Region &deviceRegion,
                     LogicalOutput *screen) override;
    void postPaintScreen() override;

    // Called from CatInputSpy
    void onSpyMotion(PointerMotionEvent *event);
    void onSpyButton(PointerButtonEvent *event);
    void onSpyAxis(PointerAxisEvent *event);
    void onSpyKeyPressed(KeyboardKeyEvent *event);
    void onSpyTouch(const QPointF &pos, bool pressed, bool isMove);
    void onSpyGestureScroll(double delta);
    void onSpyTabletAxis(const QPointF &pos);
    void onSpyTabletButton(bool pressed);

public Q_SLOTS:
    Q_SCRIPTABLE void setEnabled(bool enabled);
    Q_SCRIPTABLE bool isEnabled() const;
    Q_SCRIPTABLE void toggle();
    Q_SCRIPTABLE bool setStyle(const QString &styleId);
    Q_SCRIPTABLE bool setStyleJson(const QString &json);
    Q_SCRIPTABLE QString currentStyleJson() const;
    Q_SCRIPTABLE void nextStyle();
    Q_SCRIPTABLE void setSize(double percent);
    Q_SCRIPTABLE void setOpacity(double opacity);
    Q_SCRIPTABLE void setHidePointerMode(int mode);
    Q_SCRIPTABLE void setHidePointer(bool hide);
    Q_SCRIPTABLE void setShowDot(bool show);
    Q_SCRIPTABLE void setHideTyping(bool hide);
    Q_SCRIPTABLE void setAllowSleep(bool allow);
    Q_SCRIPTABLE void setWindowReactions(bool enabled);
    Q_SCRIPTABLE void setToy(uint toyId);
    Q_SCRIPTABLE void setLookRed(bool red);
    Q_SCRIPTABLE void setSaysText(const QString &says);
    Q_SCRIPTABLE void toggleYarn();
    Q_SCRIPTABLE bool hasYarn() const;
    Q_SCRIPTABLE void triggerMeow(double loudness);
    Q_SCRIPTABLE QString debugState() const;

Q_SIGNALS:
    Q_SCRIPTABLE void soundCue(int actId, int animalId);

private:
    void ensureGLResources();
    void releaseGLResources();
    bool isSuppressed() const;
    void updateCursorVisibility();
    void checkCursorShape();
    void syncButtonStatesFromInput();
    bool isPointerOverWindowChrome() const;
    bool hasPendingAppLaunch(qint64 nowNs);
    void trackWindow(EffectWindow *w);
    void untrackWindow(EffectWindow *w);
    void onWindowStartUserMovedResized(EffectWindow *w);
    void onWindowStepUserMovedResized(EffectWindow *w, const RectF &geometry);
    void onWindowFinishUserMovedResized(EffectWindow *w);
    void onWindowMaximizedStateChanged(EffectWindow *w, bool horizontal, bool vertical);
    void onWindowMinimizedChanged(EffectWindow *w);
    void onWindowFullScreenChanged(EffectWindow *w);
    void wakeAnimator();
    void scheduleRepaint();
    void syncStyleMetaFromJson(const QString &json);
    void uploadTex2D(GLuint tex, int &curW, int &curH, const QImage &img);
    void drawBoundTextureQuad(GLuint tex, const RectF &logicalRect, const QMatrix4x4 &mvp, float alpha);
    QByteArray loadShaderSource(const QString &resPath, bool gles) const;

    CatEngine *m_engine = nullptr;
    CatConfig m_config{};
    CatFrameOut m_frame{};
    CatToySpot m_toySpot{};
    CatYarnState m_yarn{};
    CatStickerTransform m_sticker{};
    bool m_hasFrame = false;

    bool m_enabled = true;
    bool m_windowReactions = true;
    bool m_cursorHiddenByUs = false;
    bool m_isArrowCursor = true;
    bool m_isBusyCursor = false;
    bool m_isBlankCursor = false;
    bool m_screenLocked = false;
    bool m_colorPickerActive = false;
    bool m_userMovingWindow = false;
    bool m_userResizingWindow = false;
    bool m_overWindowChrome = false;
    bool m_redLook = true;
    uint32_t m_styleIndex = 0;

    QPointer<CursorSource> m_trackedCursorSource;
    QPointer<EffectWindow> m_activeMoveResizeWin;
    QHash<QString, qint64> m_pendingStartups; // startup id -> clock ns

    QString m_saysText = QStringLiteral("MEOW!");
    QString m_emoji = QStringLiteral("🐸");
    QString m_imageFile;
    QImage m_customImage;

    // Input state updated by CatInputSpy & window lifecycle hooks
    QPointF m_pointerPos;
    bool m_leftDown = false;
    bool m_rightDown = false;
    bool m_otherDown = false;
    int32_t m_leftClicks = 0;
    int32_t m_rightClicks = 0;
    int32_t m_otherClicks = 0;
    double m_scrollAccum = 0.0;
    bool m_typedSinceStep = false;
    bool m_urgentStep = false;
    bool m_pendingVolume = false;
    float m_pendingVolumeVal = 0.7f;
    uint8_t m_pendingWindowEvent = 0;

    QElapsedTimer m_clock;
    qint64 m_lastStepNs = 0;
    QTimer m_repaintTimer;

    RectF m_prevDirtyRect;
    std::unique_ptr<CatInputSpy> m_inputSpy;

    // Reusable CPU 2D buffers (avoid per-frame heap allocations)
    QImage m_fxBuf;
    QImage m_toyBehindBuf;
    QImage m_yarnBuf;
    double m_lastYarnSpin = -9999.0;
    bool m_lastYarnRed = true;
    int m_lastYarnPx = 0;
    uint64_t m_stepCounter = 0;
    uint64_t m_fxRenderedStep = 0;
    uint64_t m_toyBehindRenderedStep = 0;
    uint64_t m_dbgButtons = 0;
    uint64_t m_dbgAxis = 0;
    uint64_t m_dbgMotion = 0;
    uint64_t m_dbgKeys = 0;
    uint64_t m_dbgWinEvents = 0;
    std::vector<GLVertex2D> m_sparkVerts;

    // OpenGL resources
    bool m_glInitialized = false;
    bool m_glFailed = false;
    std::unique_ptr<GLShader> m_catShader;
    std::unique_ptr<GLShader> m_dotShader;
    std::unique_ptr<GLShader> m_texShader;
    std::unique_ptr<GLShader> m_sparkShader;
    GLuint m_primsTex = 0;
    GLuint m_sparksTex = 0;
    GLuint m_fxTex = 0;
    GLuint m_toyBehindTex = 0;
    GLuint m_yarnTex = 0;
    int m_fxTexW = 0, m_fxTexH = 0;
    int m_toyBehindTexW = 0, m_toyBehindTexH = 0;
    int m_yarnTexW = 0, m_yarnTexH = 0;

    int m_catMvpLoc = -1;
    int m_catUniformsLoc = -1;
    int m_catBoundsLoc = -1;
    int m_catPrimsTexLoc = -1;
    int m_catAlphaLoc = -1;

    int m_dotMvpLoc = -1;
    int m_dotRadiusLoc = -1;
    int m_dotAlphaLoc = -1;

    int m_texMvpLoc = -1;
    int m_texSamplerLoc = -1;
    int m_texAlphaLoc = -1;

    int m_sparkMvpLoc = -1;
    int m_sparkTexLoc = -1;
    int m_sparkAlphaLoc = -1;
};

} // namespace KWin
