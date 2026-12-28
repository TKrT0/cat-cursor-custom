#include "catstageitem.h"
#include "cat2d.h"
#include "catcursor_core.h"

#include <QElapsedTimer>
#include <QFile>
#include <QImage>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMatrix4x4>
#include <QMouseEvent>
#include <QOpenGLContext>
#include <QOpenGLFramebufferObject>
#include <QOpenGLFramebufferObjectFormat>
#include <QOpenGLFunctions>
#include <QOpenGLFunctions_3_3_Core>
#include <QOpenGLShaderProgram>
#include <QOpenGLVersionFunctionsFactory>
#include <QPainter>
#include <QQuickWindow>
#include <QWheelEvent>
#include <algorithm>
#include <cmath>
#include <memory>

namespace
{

QByteArray loadShader(const QString &resPath, bool gles)
{
    QFile f(resPath);
    if (!f.open(QIODevice::ReadOnly)) return {};
    const QByteArray header = gles
        ? QByteArrayLiteral("#version 300 es\nprecision highp float;\n")
        : QByteArrayLiteral("#version 330 core\n");
    return header + f.readAll();
}

class CatStageRenderer final : public QQuickFramebufferObject::Renderer, protected QOpenGLFunctions
{
public:
    CatStageRenderer()
    {
        m_engine = cat_engine_new();
        cat_engine_set_preview_mode(m_engine, 1);

        CatConfig cfg{};
        cfg.size_percent = 100.0;
        cfg.opacity = 1.0;
        cfg.hide_pointer = 0;
        cfg.show_dot = 0;
        cfg.hide_typing = 0;
        cfg.allow_sleep = 1;
        cfg.toy = 2;
        cat_engine_set_config(m_engine, cfg);

        m_clock.start();
        m_lastNs = m_clock.nsecsElapsed();
    }

    ~CatStageRenderer() override
    {
        if (m_glInit) {
            m_catProg.reset();
            m_texProg.reset();
            if (m_primsTex) glDeleteTextures(1, &m_primsTex);
            if (m_fxTex) glDeleteTextures(1, &m_fxTex);
            if (m_toyBehindTex) glDeleteTextures(1, &m_toyBehindTex);
            if (m_vbo) glDeleteBuffers(1, &m_vbo);
            if (m_vao && m_gl33) m_gl33->glDeleteVertexArrays(1, &m_vao);
        }
        if (m_engine) {
            cat_engine_free(m_engine);
            m_engine = nullptr;
        }
    }

    QOpenGLFramebufferObject *createFramebufferObject(const QSize &size) override
    {
        QOpenGLFramebufferObjectFormat fmt;
        fmt.setAttachment(QOpenGLFramebufferObject::NoAttachment);
        fmt.setSamples(0);
        return new QOpenGLFramebufferObject(size, fmt);
    }

    void synchronize(QQuickFramebufferObject *item) override
    {
        auto *stage = static_cast<CatStageItem *>(item);
        bool styleChanged = false;
        const QString json = stage->takePendingStyleJson(styleChanged);
        if (styleChanged && !json.isEmpty() && m_engine) {
            const QByteArray utf8 = json.toUtf8();
            cat_engine_set_style_json(m_engine, utf8.constData());
            const QJsonDocument doc = QJsonDocument::fromJson(utf8);
            if (doc.isObject()) {
                const QJsonObject o = doc.object();
                m_emoji = o.value(QStringLiteral("emoji")).toString(QStringLiteral("🐸"));
                const QString img = o.value(QStringLiteral("imageFile")).toString();
                if (img != m_imageFile) {
                    m_imageFile = img;
                    m_customImage = (!img.isEmpty() && QFile::exists(img))
                        ? QImage(img).convertToFormat(QImage::Format_RGBA8888_Premultiplied)
                        : QImage();
                }
            }
        }

        m_says = stage->takeSaysText();
        m_redLook = stage->takeRedLook();
        m_darkMode = stage->takeDarkMode();

        const uint toy = stage->takeToyId();
        if (toy != m_toyId && m_engine) {
            m_toyId = toy;
            CatConfig cfg{};
            cfg.size_percent = 100.0;
            cfg.opacity = 1.0;
            cfg.allow_sleep = 1;
            cfg.toy = toy;
            cat_engine_set_config(m_engine, cfg);
        }

        const float turn = stage->takePendingTurnDelta();
        if (std::abs(turn) > 0.0001f && m_engine) {
            cat_engine_preview_turn(m_engine, turn);
        }

        const int act = stage->takePendingAct();
        if (act >= 0 && m_engine) {
            cat_engine_preview_act(m_engine, static_cast<uint32_t>(act));
        }

        if (m_engine) {
            const qint64 now = m_clock.nsecsElapsed();
            const double dt = std::clamp(static_cast<double>(now - m_lastNs) * 1e-9, 0.001, 0.05);
            m_lastNs = now;
            CatMouseInput in{};
            m_frame = cat_engine_step(m_engine, dt, in);
            m_toySpot = cat_engine_toy_spot(m_engine);
            m_sticker = cat_engine_sticker(m_engine);
            m_hasFrame = true;
            stage->setLastAnimalId(static_cast<int>(m_frame.animal));
        }
        m_dpr = stage->window() ? stage->window()->effectiveDevicePixelRatio() : 1.0;
    }

    void render() override
    {
        ensureGL();
        const QSize sz = framebufferObject() ? framebufferObject()->size() : QSize(1, 1);
        const int pw = std::max(1, sz.width());
        const int ph = std::max(1, sz.height());

        glViewport(0, 0, pw, ph);
        glClearColor(0.0f, 0.0f, 0.0f, 0.0f);
        glClear(GL_COLOR_BUFFER_BIT);

        if (!m_glInit || !m_hasFrame || !m_engine) {
            return;
        }

        const double logicalW = pw / m_dpr;
        const double logicalH = ph / m_dpr;
        const double scale = std::min(logicalW / Cat2D::CANVAS_W, logicalH / Cat2D::CANVAS_H) * 0.96;
        const double drawW = Cat2D::CANVAS_W * scale;
        const double drawH = Cat2D::CANVAS_H * scale;
        const double ox = (logicalW - drawW) * 0.5;
        const double oy = (logicalH - drawH) * 0.5;

        QMatrix4x4 mvp;
        mvp.ortho(0.0f, static_cast<float>(logicalW), static_cast<float>(logicalH), 0.0f, -1.0f, 1.0f);

        const float l = static_cast<float>(ox);
        const float t = static_cast<float>(oy);
        const float r = static_cast<float>(ox + drawW);
        const float b = static_cast<float>(oy + drawH);
        const int quadPxW = std::clamp(static_cast<int>(std::round(drawW * m_dpr)), 32, 1024);
        const int quadPxH = std::clamp(static_cast<int>(std::round(drawH * m_dpr)), 32, 1024);

        glDisable(GL_DEPTH_TEST);
        glDisable(GL_CULL_FACE);
        glEnable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);

        // 1. Toy behind cat
        if (m_toySpot.show > 0.02f && m_toySpot.behind_cat != 0) {
            if (m_toyBehindBuf.width() != quadPxW || m_toyBehindBuf.height() != quadPxH) {
                m_toyBehindBuf = QImage(quadPxW, quadPxH, QImage::Format_RGBA8888_Premultiplied);
            }
            m_toyBehindBuf.fill(Qt::transparent);
            QPainter p(&m_toyBehindBuf);
            Cat2D::paintEffects(p, quadPxW, quadPxH, m_frame, m_toySpot, m_says, m_redLook, true, false);
            p.end();
            uploadTex(m_toyBehindTex, m_toyBehindTexW, m_toyBehindTexH, m_toyBehindBuf);
            drawTexQuad(m_toyBehindTex, l, t, r, b, mvp);
        }

        // 2. Character body (Picture/Emoji OR GPU SDF shader)
        if (m_frame.is_picture != 0) {
            if (m_fxBuf.width() != quadPxW || m_fxBuf.height() != quadPxH) {
                m_fxBuf = QImage(quadPxW, quadPxH, QImage::Format_RGBA8888_Premultiplied);
            }
            m_fxBuf.fill(Qt::transparent);
            QPainter p(&m_fxBuf);
            Cat2D::paintSticker(p, quadPxW, quadPxH, m_sticker, m_customImage, m_emoji);
            const bool needFrontToy = (m_toySpot.show > 0.02f && m_toySpot.behind_cat == 0);
            if (m_frame.fx_active != 0 || needFrontToy) {
                Cat2D::paintEffects(p, quadPxW, quadPxH, m_frame, m_toySpot, m_says, m_redLook, needFrontToy, m_frame.fx_active != 0);
            }
            p.end();
            uploadTex(m_fxTex, m_fxTexW, m_fxTexH, m_fxBuf);
            drawTexQuad(m_fxTex, l, t, r, b, mvp);
        } else {
            if (m_frame.prim_count > 0) {
                const CatUniforms *uPtr = cat_engine_uniforms(m_engine);
                const CatPrim *pPtr = cat_engine_prims(m_engine);
                if (uPtr && pPtr) {
                    CatUniforms u = *uPtr;
                    const float fW = static_cast<float>(drawW * m_dpr);
                    const float fH = static_cast<float>(drawH * m_dpr);
                    u.view[0] = static_cast<float>(scale * m_dpr);
                    u.view[1] = fH;

                    glActiveTexture(GL_TEXTURE0);
                    glBindTexture(GL_TEXTURE_2D, m_primsTex);
                    const int count = std::min<int>(static_cast<int>(m_frame.prim_count), 96);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 5, count, GL_RGBA, GL_FLOAT, pPtr);

                    const float verts[6 * 4] = {
                        l, t, 0.0f, 0.0f,
                        r, t, fW,   0.0f,
                        r, b, fW,   fH,
                        l, t, 0.0f, 0.0f,
                        r, b, fW,   fH,
                        l, b, 0.0f, fH,
                    };

                    m_catProg->bind();
                    m_catProg->setUniformValue("modelViewProjectionMatrix", mvp);
                    glUniform4fv(m_catProg->uniformLocation("u"), 16, &u.view[0]);
                    m_catProg->setUniformValue("uBounds", QVector4D(
                        m_frame.canvas_bounds[0], m_frame.canvas_bounds[1],
                        m_frame.canvas_bounds[2], m_frame.canvas_bounds[3]));
                    m_catProg->setUniformValue("uPrimsTex", 0);
                    m_catProg->setUniformValue("uAlpha", 1.0f);
                    drawQuadVerts(verts);
                    m_catProg->release();
                    glBindTexture(GL_TEXTURE_2D, 0);
                }
            }

            // 3. 2D FX & front toy
            const bool needFrontToy = (m_toySpot.show > 0.02f && m_toySpot.behind_cat == 0);
            if (m_frame.fx_active != 0 || needFrontToy) {
                if (m_fxBuf.width() != quadPxW || m_fxBuf.height() != quadPxH) {
                    m_fxBuf = QImage(quadPxW, quadPxH, QImage::Format_RGBA8888_Premultiplied);
                }
                m_fxBuf.fill(Qt::transparent);
                QPainter p(&m_fxBuf);
                Cat2D::paintEffects(p, quadPxW, quadPxH, m_frame, m_toySpot, m_says, m_redLook, needFrontToy, m_frame.fx_active != 0);
                p.end();
                uploadTex(m_fxTex, m_fxTexW, m_fxTexH, m_fxBuf);
                drawTexQuad(m_fxTex, l, t, r, b, mvp);
            }
        }

        glDisable(GL_BLEND);
    }

private:
    void ensureGL()
    {
        if (m_glInit || m_glFailed) return;
        initializeOpenGLFunctions();
        QOpenGLContext *ctx = QOpenGLContext::currentContext();
        const bool gles = ctx && ctx->isOpenGLES();
        if (!gles && ctx) {
            m_gl33 = QOpenGLVersionFunctionsFactory::get<QOpenGLFunctions_3_3_Core>(ctx);
            if (m_gl33) m_gl33->initializeOpenGLFunctions();
        }

        m_catProg = std::make_unique<QOpenGLShaderProgram>();
        const bool okCat = m_catProg->addShaderFromSourceCode(QOpenGLShader::Vertex, loadShader(QStringLiteral(":/shaders/cat.vert"), gles))
            && m_catProg->addShaderFromSourceCode(QOpenGLShader::Fragment, loadShader(QStringLiteral(":/shaders/cat.frag"), gles))
            && m_catProg->link();

        m_texProg = std::make_unique<QOpenGLShaderProgram>();
        const bool okTex = m_texProg->addShaderFromSourceCode(QOpenGLShader::Vertex, loadShader(QStringLiteral(":/shaders/cat.vert"), gles))
            && m_texProg->addShaderFromSourceCode(QOpenGLShader::Fragment, loadShader(QStringLiteral(":/shaders/tex.frag"), gles))
            && m_texProg->link();

        if (!okCat || !okTex) {
            m_glFailed = true;
            return;
        }

        if (m_gl33) {
            m_gl33->glGenVertexArrays(1, &m_vao);
        }
        glGenBuffers(1, &m_vbo);

        glGenTextures(1, &m_primsTex);
        glBindTexture(GL_TEXTURE_2D, m_primsTex);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA32F, 5, 96, 0, GL_RGBA, GL_FLOAT, nullptr);

        auto makeLinear = [this](GLuint &id) {
            glGenTextures(1, &id);
            glBindTexture(GL_TEXTURE_2D, id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        };
        makeLinear(m_fxTex);
        makeLinear(m_toyBehindTex);
        glBindTexture(GL_TEXTURE_2D, 0);

        m_glInit = true;
    }

    void uploadTex(GLuint tex, int &curW, int &curH, const QImage &img)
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

    void drawQuadVerts(const float verts[24])
    {
        if (m_gl33 && m_vao) m_gl33->glBindVertexArray(m_vao);
        glBindBuffer(GL_ARRAY_BUFFER, m_vbo);
        glBufferData(GL_ARRAY_BUFFER, 24 * sizeof(float), verts, GL_STREAM_DRAW);
        glEnableVertexAttribArray(0);
        glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 4 * sizeof(float), reinterpret_cast<void *>(0));
        glEnableVertexAttribArray(1);
        glVertexAttribPointer(1, 2, GL_FLOAT, GL_FALSE, 4 * sizeof(float), reinterpret_cast<void *>(2 * sizeof(float)));
        glDrawArrays(GL_TRIANGLES, 0, 6);
        glDisableVertexAttribArray(0);
        glDisableVertexAttribArray(1);
        glBindBuffer(GL_ARRAY_BUFFER, 0);
        if (m_gl33 && m_vao) m_gl33->glBindVertexArray(0);
    }

    void drawTexQuad(GLuint tex, float l, float t, float r, float b, const QMatrix4x4 &mvp)
    {
        glActiveTexture(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, tex);
        const float verts[6 * 4] = {
            l, t, 0.0f, 0.0f,
            r, t, 1.0f, 0.0f,
            r, b, 1.0f, 1.0f,
            l, t, 0.0f, 0.0f,
            r, b, 1.0f, 1.0f,
            l, b, 0.0f, 1.0f,
        };
        m_texProg->bind();
        m_texProg->setUniformValue("modelViewProjectionMatrix", mvp);
        m_texProg->setUniformValue("uTex", 0);
        m_texProg->setUniformValue("uAlpha", 1.0f);
        drawQuadVerts(verts);
        m_texProg->release();
        glBindTexture(GL_TEXTURE_2D, 0);
    }

    CatEngine *m_engine = nullptr;
    QElapsedTimer m_clock;
    qint64 m_lastNs = 0;
    CatFrameOut m_frame{};
    CatToySpot m_toySpot{};
    CatStickerTransform m_sticker{};
    bool m_hasFrame = false;

    QString m_says = QStringLiteral("MEOW!");
    QString m_emoji = QStringLiteral("🐸");
    QString m_imageFile;
    QImage m_customImage;
    uint m_toyId = 2;
    bool m_redLook = true;
    bool m_darkMode = true;
    qreal m_dpr = 1.0;

    bool m_glInit = false;
    bool m_glFailed = false;
    QOpenGLFunctions_3_3_Core *m_gl33 = nullptr;
    std::unique_ptr<QOpenGLShaderProgram> m_catProg;
    std::unique_ptr<QOpenGLShaderProgram> m_texProg;
    GLuint m_vao = 0;
    GLuint m_vbo = 0;
    GLuint m_primsTex = 0;
    GLuint m_fxTex = 0;
    GLuint m_toyBehindTex = 0;
    int m_fxTexW = 0, m_fxTexH = 0;
    int m_toyBehindTexW = 0, m_toyBehindTexH = 0;
    QImage m_fxBuf;
    QImage m_toyBehindBuf;
};

} // namespace

CatStageItem::CatStageItem(QQuickItem *parent)
    : QQuickFramebufferObject(parent)
{
    setMirrorVertically(true);
    setAcceptedMouseButtons(Qt::LeftButton | Qt::RightButton | Qt::MiddleButton);
    setAcceptHoverEvents(true);
    setCursor(Qt::OpenHandCursor);

    m_timer.setInterval(16);
    connect(&m_timer, &QTimer::timeout, this, [this]() {
        if (isVisible() && window() && window()->isVisible()) {
            update();
        } else {
            m_timer.stop();
        }
    });
}

CatStageItem::~CatStageItem()
{
    m_timer.stop();
}

QQuickFramebufferObject::Renderer *CatStageItem::createRenderer() const
{
    return new CatStageRenderer();
}

void CatStageItem::setStyleJson(const QString &json)
{
    if (m_styleJson == json) return;
    m_styleJson = json;
    m_styleDirty = true;
    Q_EMIT styleJsonChanged();
    update();
}

void CatStageItem::setSaysText(const QString &says)
{
    if (m_saysText == says) return;
    m_saysText = says;
    Q_EMIT saysTextChanged();
    update();
}

void CatStageItem::setToyId(uint id)
{
    if (m_toyId == id) return;
    m_toyId = id;
    Q_EMIT toyIdChanged();
    update();
}

void CatStageItem::setRedLook(bool red)
{
    if (m_redLook == red) return;
    m_redLook = red;
    Q_EMIT redLookChanged();
    update();
}

void CatStageItem::setDarkMode(bool dark)
{
    if (m_darkMode == dark) return;
    m_darkMode = dark;
    Q_EMIT darkModeChanged();
    update();
}

void CatStageItem::playAct(int actId)
{
    m_pendingAct = actId;
    update();
}

QString CatStageItem::takePendingStyleJson(bool &changed)
{
    changed = m_styleDirty;
    m_styleDirty = false;
    return m_styleJson;
}

int CatStageItem::takePendingAct()
{
    const int a = m_pendingAct;
    m_pendingAct = -1;
    return a;
}

float CatStageItem::takePendingTurnDelta()
{
    const float d = m_pendingTurnDelta;
    m_pendingTurnDelta = 0.0f;
    return d;
}

void CatStageItem::mousePressEvent(QMouseEvent *event)
{
    if (event->button() == Qt::LeftButton) {
        m_dragging = true;
        m_dragMoved = false;
        m_pressPos = event->position();
        m_lastPos = m_pressPos;
        setCursor(Qt::ClosedHandCursor);
    } else if (event->button() == Qt::RightButton) {
        playAct(8);
        Q_EMIT stageInteracted(8, m_lastAnimalId);
    } else if (event->button() == Qt::MiddleButton) {
        playAct(9);
        Q_EMIT stageInteracted(9, m_lastAnimalId);
    }
    event->accept();
}

void CatStageItem::mouseMoveEvent(QMouseEvent *event)
{
    if (m_dragging) {
        const QPointF cur = event->position();
        const double dx = cur.x() - m_lastPos.x();
        m_lastPos = cur;
        if ((cur - m_pressPos).manhattanLength() > 5.0) {
            m_dragMoved = true;
        }
        if (m_dragMoved) {
            m_pendingTurnDelta += static_cast<float>(dx * 0.016);
            update();
        }
    }
    event->accept();
}

void CatStageItem::mouseReleaseEvent(QMouseEvent *event)
{
    if (event->button() == Qt::LeftButton && m_dragging) {
        m_dragging = false;
        setCursor(Qt::OpenHandCursor);
        if (!m_dragMoved) {
            playAct(7);
            Q_EMIT stageInteracted(7, m_lastAnimalId);
        }
    }
    event->accept();
}

void CatStageItem::wheelEvent(QWheelEvent *event)
{
    playAct(15);
    Q_EMIT stageInteracted(15, m_lastAnimalId);
    event->accept();
}

void CatStageItem::itemChange(ItemChange change, const ItemChangeData &value)
{
    QQuickFramebufferObject::itemChange(change, value);
    if (change == ItemVisibleHasChanged || change == ItemSceneChange) {
        if (change == ItemSceneChange && value.window) {
            connect(value.window, &QQuickWindow::visibleChanged, this, &CatStageItem::syncTimerState, Qt::UniqueConnection);
        }
        syncTimerState();
    }
}

void CatStageItem::syncTimerState()
{
    if (isVisible() && window() && window()->isVisible()) {
        if (!m_timer.isActive()) m_timer.start();
        update();
    } else {
        m_timer.stop();
    }
}
