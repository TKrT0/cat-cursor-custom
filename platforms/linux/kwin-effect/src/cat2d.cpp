#include "cat2d.h"

#include <QFont>
#include <QFontMetricsF>
#include <QPainterPath>
#include <QPen>
#include <cmath>

namespace Cat2D
{

namespace
{

constexpr double kPi = 3.14159265358979323846;

QColor rgbHex(const char *hex, double alpha = 1.0)
{
    QColor c(QStringLiteral("#") + QLatin1String(hex));
    c.setAlphaF(std::clamp(alpha, 0.0, 1.0));
    return c;
}

// Convert canvas Y-up (0..220) to QPainter Y-down in canvas units
inline QPointF toQt(double x, double y)
{
    return QPointF(x, CANVAS_H - y);
}

void drawLineHalo(QPainter &p, const QPointF &a, const QPointF &b, const QColor &col, double w, const QColor &halo)
{
    if (halo.alpha() > 0) {
        QPen hp(halo, w + 2.4, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
        p.setPen(hp);
        p.drawLine(a, b);
    }
    QPen cp(col, w, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
    p.setPen(cp);
    p.drawLine(a, b);
}

void drawShapeHalo(QPainter &p, const QPainterPath &path, const QColor &col, const QColor &halo)
{
    p.setPen(QPen(halo, 2.4, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.setBrush(Qt::NoBrush);
    p.drawPath(path);
    p.setPen(Qt::NoPen);
    p.setBrush(col);
    p.drawPath(path);
}

void drawHeart(QPainter &p, const QPointF &o, double r, const QColor &col, const QColor &halo)
{
    auto q = [&](double x, double y) { return QPointF(o.x() + x * r, o.y() - y * r); };
    QPainterPath path;
    path.moveTo(q(0, -0.9));
    path.cubicTo(q(-1.5, 0.1), q(-0.8, 1.25), q(0, 0.5));
    path.cubicTo(q(0.8, 1.25), q(1.5, 0.1), q(0, -0.9));
    path.closeSubpath();
    drawShapeHalo(p, path, col, halo);
}

void drawStar(QPainter &p, const QPointF &o, double r, const QColor &col, const QColor &halo)
{
    QPainterPath path;
    for (int i = 0; i < 10; ++i) {
        const double g = static_cast<double>(i) / 10.0 * 2.0 * kPi + kPi * 0.5;
        const double k = (i % 2 == 0) ? r : r * 0.48;
        const QPointF pt(o.x() + std::cos(g) * k, o.y() - std::sin(g) * k);
        if (i == 0) path.moveTo(pt);
        else path.lineTo(pt);
    }
    path.closeSubpath();
    drawShapeHalo(p, path, col, halo);
}

QFont bubbleFont(double sizePx)
{
    QFont f(QStringLiteral("Comic Sans MS"));
    f.setPixelSize(std::max(8, static_cast<int>(std::round(sizePx))));
    f.setBold(true);
    return f;
}

void drawTextHalo(QPainter &p, const QString &s, const QPointF &at, double size, const QColor &col, const QColor &halo, double tiltRad)
{
    p.save();
    p.translate(at);
    p.rotate(-tiltRad * 180.0 / kPi);
    const QFont f = bubbleFont(size);
    p.setFont(f);
    QFontMetricsF fm(f);
    const QRectF br = fm.boundingRect(s);
    const QPointF pos(-br.width() * 0.5, br.height() * 0.32);

    if (halo.alpha() > 0) {
        QPainterPath tp;
        tp.addText(pos, f, s);
        QColor hc = halo;
        hc.setAlphaF(col.alphaF() * 0.9);
        p.setPen(QPen(hc, 3.5, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.setBrush(Qt::NoBrush);
        p.drawPath(tp);
    }
    p.setPen(col);
    p.drawText(pos, s);
    p.restore();
}

void drawComicOval(QPainter &p, const QRectF &r, double w)
{
    p.setBrush(Qt::white);
    p.setPen(QPen(QColor(10, 10, 10), w));
    p.drawEllipse(r);
    if (r.width() > 30.0) {
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(QColor(10, 10, 10), w * 0.55));
        p.drawEllipse(r.adjusted(-0.6, 1.0, 0.6, -1.0).translated(1.1, 0.8));
    }
}

void paintToyShape(QPainter &p, uint32_t toyId, double t, bool redLook)
{
    // Local coordinates: centered at (0,0), Y-up flipped via scale(1, -1)
    auto oval = [](double x, double y, double rx, double ry) {
        QPainterPath path;
        path.addEllipse(QPointF(x, y), rx, ry);
        return path;
    };
    auto edge = [&](const QList<QPainterPath> &list) {
        p.setPen(QPen(rgbHex("FAFAF7"), 3.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.setBrush(Qt::NoBrush);
        for (const auto &pp : list) p.drawPath(pp);
    };
    auto fill = [&](const QPainterPath &pp, const char *hex) {
        p.setBrush(rgbHex(hex));
        p.setPen(QPen(QColor(0, 0, 0, 56), 0.7, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawPath(pp);
    };
    auto stroke = [&](const QPainterPath &pp, const char *hex, double w, double al = 1.0) {
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(rgbHex(hex, al), w, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.drawPath(pp);
    };

    switch (toyId) {
    case 3: { // Mouse
        const double wag = std::sin(t * 14.0) * 3.0;
        QPainterPath tail;
        tail.moveTo(-10, -2);
        tail.cubicTo(-15, -5, -18, 5 - wag, -23, 1 + wag);
        QPainterPath body;
        body.moveTo(13, -2);
        body.cubicTo(8, 11, -11, 12, -11, -4);
        body.cubicTo(-9, -6, 10, -6, 13, -2);
        body.closeSubpath();
        const double kw = 1.2 + std::abs(std::cos(t * 9.0)) * 3.4;
        QPainterPath key;
        key.moveTo(-3, 6);
        key.lineTo(-3, 10);
        key.addEllipse(-3 - kw, 10, kw, 4.4);
        key.addEllipse(-3, 10, kw, 4.4);
        const QPainterPath ear = oval(3.5, 6, 3.6, 3.8);
        edge({tail, body, ear, key});
        stroke(tail, "E58B98", 1.8);
        stroke(key, "D9A02B", 1.7);
        fill(body, "9AA6B5");
        fill(ear, "B9C3CF");
        fill(oval(3.7, 5.8, 2.0, 2.2), "F0A9B4");
        p.setPen(Qt::NoPen);
        p.setBrush(rgbHex("1D1D1F"));
        p.drawPath(oval(8, 1.6, 1.2, 1.4));
        fill(oval(13, -1.6, 1.4, 1.3), "E58B98");
        break;
    }
    case 4: { // Feather
        auto plume = [](double g, double l) {
            QPainterPath pp;
            pp.moveTo(0, 0);
            pp.cubicTo(-6.5, -l * 0.35, -4, -l * 0.9, 0, -l);
            pp.cubicTo(4, -l * 0.9, 6.5, -l * 0.35, 0, 0);
            pp.closeSubpath();
            QTransform tr;
            tr.rotate(g * 180.0 / kPi);
            return tr.map(pp);
        };
        const double f = std::sin(t * 11.0) * 0.06;
        const QPainterPath p0 = plume(-0.62 - f, 15.0);
        const QPainterPath p1 = plume(0.62 + f, 15.0);
        const QPainterPath p2 = plume(0.0, 19.0);
        const QPainterPath cap = oval(0, 0, 2.8, 2.8);
        edge({p0, p1, p2, cap});
        fill(p0, "37A6A0");
        fill(p1, "F0A33A");
        fill(p2, "E0567A");
        for (double g : {-0.62 - f, 0.62 + f, 0.0}) {
            QPainterPath quill;
            quill.moveTo(0, 0);
            quill.lineTo(std::sin(g) * 11.0, -std::cos(g) * 11.0);
            stroke(quill, "FFFFFF", 0.9, 0.7);
        }
        fill(cap, "7A4B2E");
        break;
    }
    case 5: { // Fish
        const double w = std::sin(t * 13.0) * 2.0;
        QPainterPath fin;
        fin.moveTo(-8, 0);
        fin.lineTo(-16.5, 6.5 + w);
        fin.quadTo(-12.5, w, -16.5, -6.5 + w);
        fin.closeSubpath();
        QPainterPath body;
        body.moveTo(14, 0);
        body.cubicTo(8, 10.5, -4, 9, -10, 0);
        body.cubicTo(-4, -9, 8, -10.5, 14, 0);
        body.closeSubpath();
        edge({fin, body});
        fill(fin, "F08A4B");
        fill(body, "4FA9D8");
        for (double x : {-4.5, -0.5, 3.5}) {
            QPainterPath st;
            st.moveTo(x, 4.6);
            st.quadTo(x + 2.6, 0.0, x, -4.6);
            stroke(st, "FFFFFF", 1.2, 0.75);
        }
        QPainterPath eye;
        eye.moveTo(7.6, 3.0);
        eye.lineTo(10.0, 0.6);
        eye.moveTo(10.0, 3.0);
        eye.lineTo(7.6, 0.6);
        stroke(eye, "1D1D1F", 1.1);
        break;
    }
    default: { // Yarn ball
        const char *k = redLook ? "C23A54" : "E5B437";
        const QPainterPath o = oval(0, 0, 8.5, 8.5);
        QPainterPath end;
        end.moveTo(6, -6);
        end.cubicTo(10, -11, 12, -1, 17, -5);
        edge({o, end});
        stroke(end, k, 1.5);
        fill(o, k);
        p.save();
        p.setClipPath(o);
        struct ArcDef { double ax, ay, bx, by, dx, dy; bool white; };
        const ArcDef arcs[] = {
            {-2, -8, -6, -1, -1, 8, false},
            { 2, -8, -1, -1,  4, 7, false},
            {-8,  3,  1,  8,  8, 1, true},
            {-8, -1,  1,  4,  8, -2, true},
            {-7, -5,  1,  0,  7, -5, true},
        };
        for (const auto &a : arcs) {
            QPainterPath q;
            q.moveTo(a.ax, a.ay);
            q.quadTo(a.bx, a.by, a.dx, a.dy);
            stroke(q, a.white ? "FFFFFF" : "000000", 1.0, a.white ? 0.6 : 0.25);
        }
        p.restore();
        break;
    }
    }
}

} // namespace

void paintEffects(QPainter &p,
                  int pxW,
                  int pxH,
                  const CatFrameOut &frame,
                  const CatToySpot &toy,
                  const QString &says,
                  bool redLook,
                  bool drawToy,
                  bool drawActFx)
{
    p.save();
    p.setRenderHint(QPainter::Antialiasing, true);
    p.setRenderHint(QPainter::TextAntialiasing, true);
    p.scale(static_cast<double>(pxW) / CANVAS_W, static_cast<double>(pxH) / CANVAS_H);

    // 1. Toy
    if (drawToy && toy.show > 0.02f) {
        const double k = toy.show;
        const double far = toy.far;
        const QPointF low = toQt(toy.shadow_x, toy.shadow_y);
        const double w = (toy.toy_id == 5) ? 26.0 : 19.0;
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(0, 0, 0, static_cast<int>(std::round(255.0 * 0.15 * k * far))));
        p.drawEllipse(QRectF(low.x() - w * 0.5 * far + 2.0, low.y() - 3.25 * far, w * far, 6.5 * far));

        const QPointF tp = toQt(toy.x, toy.y);
        if (toy.toy_id == 4) { // Feather string
            const QPointF top = toQt(120.0 + (toy.x - 120.0) * 0.45, CANVAS_H - 4.0);
            for (int i = 0; i < 14; ++i) {
                const double f0 = static_cast<double>(i) / 14.0;
                const double f1 = static_cast<double>(i + 1) / 14.0;
                auto at = [&](double q) {
                    return QPointF(tp.x() + (top.x() - tp.x()) * q * q, tp.y() + (top.y() - tp.y()) * q);
                };
                p.setPen(QPen(rgbHex("8A6A5A", (1.0 - f0) * 0.9 * k), 1.3, Qt::SolidLine, Qt::RoundCap));
                p.drawLine(at(f0), at(f1));
            }
        }

        p.save();
        p.translate(tp);
        p.scale(k * (toy.back ? -1.0 : 1.0), -k); // Flip Y so paintToyShape uses Y-up coordinates
        p.rotate(toy.turn * 180.0 / kPi);
        paintToyShape(p, toy.toy_id, toy.time, redLook);
        p.restore();
    }

    if (!drawActFx) {
        p.restore();
        return;
    }

    const double t = frame.anim_t;
    const QColor accent = QColor::fromRgbF(frame.accent_rgba[0], frame.accent_rgba[1], frame.accent_rgba[2], 1.0);
    const QColor white = rgbHex("FAFAF7");

    switch (frame.act) {
    case 7: // LeftPaw
    case 8: // RightPaw
    case 9: { // BothPaws
        const double k = (t - 0.09) / 0.3;
        if (k > 0.0 && k < 1.0) {
            const double dir = frame.anim_heading;
            const double base = std::atan2(std::sin(dir) * 0.42, std::cos(dir));
            for (int i = -2; i <= 2; ++i) {
                const double g = base + static_cast<double>(i) * 0.5;
                const double r0 = 9.0 + 7.0 * k;
                const double r1 = r0 + 7.0 * (1.0 - k * 0.6);
                const double ux = std::cos(g), uy = std::sin(g) * 0.75;
                const QPointF a = toQt(frame.paw_x + ux * r0, frame.paw_y + uy * r0);
                const QPointF b = toQt(frame.paw_x + ux * r1, frame.paw_y + uy * r1);
                QColor col(26, 26, 26);
                col.setAlphaF(1.0 - k);
                QColor halo = white;
                halo.setAlphaF(0.8 * (1.0 - k));
                drawLineHalo(p, a, b, col, 1.7, halo);
            }
        }
        break;
    }
    case 5: { // Sleep
        if (t > 1.2) {
            for (int i = 0; i < 3; ++i) {
                double k = std::fmod((t - 1.2) / 2.7 + static_cast<double>(i) / 3.0, 1.0);
                const double x = frame.head_x + 12.0 + 17.0 * k + std::sin(k * 7.0) * 2.0;
                const double y = frame.ear_top_y + 2.0 + 36.0 * k;
                QColor col(38, 38, 38);
                col.setAlphaF(std::min(1.0, k * 6.0) * (1.0 - k));
                drawTextHalo(p, QStringLiteral("Z"), toQt(x, y), 9.0 + 9.0 * k, col, white, 0.15);
            }
        }
        break;
    }
    case 14: { // Meow speech bubble
        const double pop = std::min(1.0, t / 0.13);
        const double out = std::max(0.0, (t - 0.88) / 0.22);
        const double k = (pop < 1.0 ? pop * 1.12 : 1.0) * (1.0 - out * 0.35);
        const double size = (0.62 + 0.5 * frame.anim_loudness) * k;
        const double alpha = 1.0 - out;
        if (size > 0.05 && alpha > 0.01) {
            p.save();
            p.setOpacity(alpha);
            const double left = (std::cos(frame.anim_heading) > 0.2) ? 1.0 : -1.0;
            const QString txt = says.isEmpty() ? QStringLiteral("MEOW!") : says;
            QFontMetricsF fm(bubbleFont(22.0));
            const double w = std::max(60.0, fm.horizontalAdvance(txt) + 28.0);
            const double half = w * 0.5 * size;
            const double cx = std::clamp(frame.head_x + left * 26.0, half + 4.0, CANVAS_W - half - 4.0);
            const double cy = std::min(frame.ear_top_y + 24.0, CANVAS_H - 21.0);
            p.translate(toQt(cx, cy));
            p.scale(size, size);
            // Trailing thought bubbles (Y down relative to center)
            drawComicOval(p, QRectF(-left * 14.0 - 4.2, 24.0 - 3.57, 8.4, 7.14), 2.0);
            drawComicOval(p, QRectF(-left * 18.0 - 2.6, 32.0 - 2.21, 5.2, 4.42), 2.0);
            const double wob = std::sin(t * 18.0) * 0.02 + 0.02;
            p.rotate(-wob * 180.0 / kPi);
            drawComicOval(p, QRectF(-w * 0.5, -17.0, w, 34.0), 3.0);
            drawTextHalo(p, txt, QPointF(0, 0), 22.0, QColor(10, 10, 10), Qt::transparent, 0.03);
            p.restore();
        }
        break;
    }
    case 12: { // Purr hearts & vibration lines
        for (int i = 0; i < 4; ++i) {
            const double k = t / 1.5 - static_cast<double>(i) * 0.16;
            if (k <= 0.0 || k >= 1.0) continue;
            const double side = (i % 2 == 0) ? 1.0 : -1.0;
            const double x = frame.head_x + side * (17.0 + i * 4.0) + std::sin(k * 8.0) * 2.0;
            const double y = frame.ear_top_y - 8.0 + 34.0 * k;
            QColor c = accent;
            c.setAlphaF(1.0 - k * k);
            QColor h = white;
            h.setAlphaF(1.0 - k * k);
            drawHeart(p, toQt(x, y), 5.5 + (i % 3) * 1.6, c, h);
        }
        const double v = std::sin(t * 45.0);
        for (double side : {-1.0, 1.0}) {
            const double rs[2] = {46.0, 51.0};
            for (int i = 0; i < 2; ++i) {
                const double x = 120.0 + side * (rs[i] + v);
                QPainterPath q;
                q.moveTo(toQt(x, 82.0));
                q.quadTo(toQt(x + side * 5.0, 93.0), toQt(x, 104.0));
                p.setBrush(Qt::NoBrush);
                p.setPen(QPen(QColor(115, 115, 115, i == 0 ? 190 : 90), 1.6, Qt::SolidLine, Qt::RoundCap));
                p.drawPath(q);
            }
        }
        break;
    }
    case 11: { // Fall dizzy stars
        if (t > 0.8) {
            const double fade = std::min(1.0, (t - 0.8) * 5.0) * std::clamp((2.6 - t) * 4.0, 0.0, 1.0);
            for (int i = 0; i < 5; ++i) {
                const double g = static_cast<double>(i) / 5.0 * 2.0 * kPi + t * 4.0;
                const double x = frame.head_x + std::cos(g) * 23.0;
                const double y = frame.head_y + 27.0 + std::sin(g) * 7.0;
                QColor c = accent;
                c.setAlphaF(fade);
                QColor h = white;
                h.setAlphaF(fade);
                drawStar(p, toQt(x, y), 4.2 - std::sin(g), c, h);
            }
        }
        break;
    }
    default:
        break;
    }

    p.restore();
}

void paintSticker(QPainter &p,
                  int pxW,
                  int pxH,
                  const CatStickerTransform &st,
                  const QImage &customImage,
                  const QString &emoji)
{
    p.save();
    p.setRenderHint(QPainter::Antialiasing, true);
    p.setRenderHint(QPainter::SmoothPixmapTransform, true);
    p.scale(static_cast<double>(pxW) / CANVAS_W, static_cast<double>(pxH) / CANVAS_H);

    // Ground shadow
    p.setPen(Qt::NoPen);
    p.setBrush(QColor(0, 0, 0, 33));
    const double sw = 60.0 * st.shadow_sx;
    const double sh = 16.0;
    const QPointF shTopLeft = toQt(122.0 - 28.0 * st.shadow_sx, 50.0 + sh);
    p.drawEllipse(QRectF(shTopLeft.x(), shTopLeft.y(), sw, sh));

    const double D = 78.0;
    const double anchorY = st.spin_center ? 0.5 : (customImage.isNull() ? 0.2 : 0.08);
    const double posX = 120.0 + st.x;
    const double posY = 58.0 + st.y + (st.spin_center ? D * 0.42 : 0.0);

    p.translate(toQt(posX, posY));
    p.rotate(-st.rot * 180.0 / kPi);
    p.scale(st.sx, st.sy);

    // Draw centered around anchor (0.5, anchorY from bottom -> 1.0 - anchorY from top)
    const QRectF target(-D * 0.5, -D * (1.0 - anchorY), D, D);
    if (!customImage.isNull()) {
        const QSizeF sz = customImage.size();
        const double sc = std::min(D / std::max(1.0, sz.width()), D / std::max(1.0, sz.height()));
        const double rw = sz.width() * sc;
        const double rh = sz.height() * sc;
        const QRectF imgRect(-rw * 0.5, target.bottom() - rh, rw, rh);
        p.drawImage(imgRect, customImage);
    } else {
        QFont f(QStringLiteral("Noto Color Emoji"));
        f.setPixelSize(62);
        p.setFont(f);
        p.setPen(Qt::black);
        p.drawText(target, Qt::AlignCenter, emoji.isEmpty() ? QStringLiteral("🐸") : emoji);
    }

    p.restore();
}

void paintYarnBall(QPainter &p, int pxSize, double spin, bool redLook)
{
    p.save();
    p.setRenderHint(QPainter::Antialiasing, true);
    p.scale(static_cast<double>(pxSize) / 64.0, static_cast<double>(pxSize) / 64.0);

    const QColor gold = rgbHex(redLook ? "C23A54" : "E5B437");
    const QColor dark = rgbHex(redLook ? "8E2239" : "B98A1E");
    const double r = 16.0;

    // Ground shadow
    p.setPen(Qt::NoPen);
    p.setBrush(QColor(0, 0, 0, 36));
    p.drawEllipse(QRectF(20.0, 42.0, 34.0, 11.0));

    // Loose yarn tail
    QPainterPath tail;
    tail.moveTo(38.0, 46.0);
    tail.cubicTo(48.0, 56.0, 52.0, 42.0, 61.0, 49.0);
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(Qt::white, 4.6, Qt::SolidLine, Qt::RoundCap));
    p.drawPath(tail);

    // White outline halo
    p.setPen(Qt::NoPen);
    p.setBrush(Qt::white);
    p.drawEllipse(QPointF(32.0, 32.0), r + 1.8, r + 1.8);

    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(gold, 2.0, Qt::SolidLine, Qt::RoundCap));
    p.drawPath(tail);

    // Ball body + rotating strands
    p.save();
    p.translate(32.0, 32.0);
    p.rotate(spin * 180.0 / kPi);
    QPainterPath clip;
    clip.addEllipse(QPointF(0, 0), r, r);
    p.setClipPath(clip);
    p.setPen(Qt::NoPen);
    p.setBrush(gold);
    p.drawEllipse(QPointF(0, 0), r, r);

    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(dark, 1.1, Qt::SolidLine, Qt::RoundCap));
    const std::pair<double, int> groups[3] = {{0.5, 5}, {-1.0, 4}, {2.2, 4}};
    for (auto [ang, n] : groups) {
        p.save();
        p.rotate(ang * 180.0 / kPi);
        for (int i = 0; i < n; ++i) {
            const double y = 3.0 + i * 3.2;
            QPainterPath s;
            s.moveTo(-r, -(y - 5.0));
            s.quadTo(0.0, -(y + 7.0), r * 0.7, -(y - 3.0));
            p.drawPath(s);
        }
        p.restore();
    }
    p.restore();

    p.restore();
}

} // namespace Cat2D
