#include "iconmaker.h"

#include <QColor>
#include <QFile>
#include <QFont>
#include <QImage>
#include <QPainter>
#include <QPainterPath>
#include <QPen>
#include <QPixmap>
#include <algorithm>

namespace IconMaker
{

namespace
{

QColor hexCol(const QString &hex, const char *fallback)
{
    const QString s = hex.isEmpty() ? QLatin1String(fallback) : hex;
    QColor c(QStringLiteral("#") + s);
    return c.isValid() ? c : QColor(QStringLiteral("#") + QLatin1String(fallback));
}

void drawHeadVector(QPainter &p, const QJsonObject &st, double s, bool sleepy)
{
    const QString animal = st.value("animal").toString("cat");
    const QString emoji = st.value("emoji").toString("🐸");
    const QString imgFile = st.value("imageFile").toString();

    if (animal == "picture") {
        if (!imgFile.isEmpty() && QFile::exists(imgFile)) {
            QImage img(imgFile);
            if (!img.isNull()) {
                QPainterPath clip;
                clip.addEllipse(QRectF(s * 0.08, s * 0.08, s * 0.84, s * 0.84));
                p.save();
                p.setClipPath(clip);
                p.drawImage(QRectF(s * 0.08, s * 0.08, s * 0.84, s * 0.84), img);
                p.restore();
                p.setBrush(Qt::NoBrush);
                p.setPen(QPen(QColor("#FAFAF7"), s * 0.06));
                p.drawEllipse(QRectF(s * 0.08, s * 0.08, s * 0.84, s * 0.84));
                return;
            }
        }
        QFont f(QStringLiteral("Noto Color Emoji"));
        f.setPixelSize(static_cast<int>(s * 0.72));
        p.setFont(f);
        p.drawText(QRectF(0, 0, s, s), Qt::AlignCenter, emoji.isEmpty() ? QStringLiteral("🐸") : emoji);
        return;
    }

    const QColor fur = hexCol(st.value("fur").toString(), "141418");
    const QColor fur2 = hexCol(st.value("fur2").toString(), "2A2A2A");
    const QColor eye = hexCol(st.value("eye").toString(), "E5B437");
    const QColor pupil = hexCol(st.value("pupil").toString(), "101014");
    const QColor inner = hexCol(st.value("inner").toString(), "F09AA8");
    const QColor outline = hexCol(st.value("outline").toString(), "FAFAF7");
    const QColor acc = hexCol(st.value("accessoryColor").toString(), "D8392F");
    const int pat = st.value("pattern").toInt(0);
    const bool nose = st.value("nose").toBool(false) || animal == "fox" || animal == "dog" || animal == "bear";
    const QString accessory = st.value("accessory").toString("none");

    // Build head + ears path in normalized [0..1] coordinates scaled by s
    auto pt = [&](double x, double y) { return QPointF(x * s, y * s); };

    QPainterPath ears;
    QPainterPath innerL, innerR;
    if (animal == "bunny") {
        ears.addEllipse(QRectF(0.24 * s, 0.05 * s, 0.18 * s, 0.46 * s));
        ears.addEllipse(QRectF(0.58 * s, 0.05 * s, 0.18 * s, 0.46 * s));
        innerL.addEllipse(QRectF(0.29 * s, 0.12 * s, 0.08 * s, 0.30 * s));
        innerR.addEllipse(QRectF(0.63 * s, 0.12 * s, 0.08 * s, 0.30 * s));
    } else if (animal == "bear") {
        ears.addEllipse(QRectF(0.14 * s, 0.16 * s, 0.24 * s, 0.24 * s));
        ears.addEllipse(QRectF(0.62 * s, 0.16 * s, 0.24 * s, 0.24 * s));
        innerL.addEllipse(QRectF(0.19 * s, 0.21 * s, 0.13 * s, 0.13 * s));
        innerR.addEllipse(QRectF(0.68 * s, 0.21 * s, 0.13 * s, 0.13 * s));
    } else if (animal == "dog") {
        ears.addRoundedRect(QRectF(0.08 * s, 0.34 * s, 0.22 * s, 0.42 * s), 0.10 * s, 0.10 * s);
        ears.addRoundedRect(QRectF(0.70 * s, 0.34 * s, 0.22 * s, 0.42 * s), 0.10 * s, 0.10 * s);
    } else {
        // Cat / Fox pointy ears
        ears.moveTo(pt(0.20, 0.48));
        ears.lineTo(pt(0.15, 0.12));
        ears.lineTo(pt(0.42, 0.31));
        ears.closeSubpath();
        ears.moveTo(pt(0.80, 0.48));
        ears.lineTo(pt(0.85, 0.12));
        ears.lineTo(pt(0.58, 0.31));
        ears.closeSubpath();

        innerL.moveTo(pt(0.23, 0.41));
        innerL.lineTo(pt(0.20, 0.20));
        innerL.lineTo(pt(0.36, 0.33));
        innerL.closeSubpath();
        innerR.moveTo(pt(0.77, 0.41));
        innerR.lineTo(pt(0.80, 0.20));
        innerR.lineTo(pt(0.64, 0.33));
        innerR.closeSubpath();
    }

    QPainterPath head;
    const double hy = (animal == "bunny") ? 0.32 : 0.25;
    const double hh = (animal == "bunny") ? 0.58 : 0.64;
    head.addEllipse(QRectF(0.15 * s, hy * s, 0.70 * s, hh * s));
    const QPainterPath silhouette = head.united(ears);

    // Subtle dark outer shadow for readability on light themes + crisp outline rim
    p.setPen(QPen(QColor(0, 0, 0, 90), s * 0.11, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.setBrush(Qt::NoBrush);
    p.drawPath(silhouette);

    p.setPen(QPen(outline, s * 0.075, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.setBrush(pat == 7 ? fur2 : fur); // Hero hood covers head in fur2
    p.drawPath(silhouette);

    // Inner ears
    if (!innerL.isEmpty()) {
        p.setPen(Qt::NoPen);
        p.setBrush(inner);
        p.drawPath(innerL);
        p.drawPath(innerR);
    }

    // Face markings clipped to head
    p.save();
    p.setClipPath(head);
    p.setPen(Qt::NoPen);
    if (pat == 2) { // Tuxedo white lower muzzle
        p.setBrush(fur2);
        p.drawEllipse(QRectF(0.26 * s, (hy + hh * 0.52) * s, 0.48 * s, hh * 0.55 * s));
    } else if (pat == 3) { // Patches
        p.setBrush(fur2);
        p.drawEllipse(QRectF(0.48 * s, (hy - 0.05) * s, 0.45 * s, hh * 0.65 * s));
    } else if (pat == 4) { // Siamese points
        p.setBrush(fur2);
        p.drawEllipse(QRectF(0.25 * s, (hy + hh * 0.22) * s, 0.50 * s, hh * 0.56 * s));
    } else if (pat == 6) { // Hero eye mask
        p.setBrush(fur2);
        p.drawRoundedRect(QRectF(0.14 * s, (hy + hh * 0.28) * s, 0.72 * s, hh * 0.30 * s), 0.12 * s, 0.12 * s);
    } else if (pat == 7) { // Hero hood opening around muzzle
        p.setBrush(fur);
        p.drawEllipse(QRectF(0.28 * s, (hy + hh * 0.54) * s, 0.44 * s, hh * 0.45 * s));
    }
    if (animal == "bear") {
        p.setBrush(fur2);
        p.drawEllipse(QRectF(0.32 * s, (hy + hh * 0.48) * s, 0.36 * s, hh * 0.36 * s));
    }
    p.restore();

    // Eyes
    const double ey = (hy + hh * 0.47) * s;
    const double exL = 0.36 * s;
    const double exR = 0.64 * s;
    if (sleepy) {
        QColor ec = (eye.lightness() > fur.lightness() + 40) ? eye : QColor("#FAFAF7");
        p.setPen(QPen(ec, s * 0.06, Qt::SolidLine, Qt::RoundCap));
        p.setBrush(Qt::NoBrush);
        p.drawArc(QRectF(exL - 0.08 * s, ey - 0.05 * s, 0.16 * s, 0.12 * s), 200 * 16, 140 * 16);
        p.drawArc(QRectF(exR - 0.08 * s, ey - 0.05 * s, 0.16 * s, 0.12 * s), 200 * 16, 140 * 16);
    } else {
        const double er = 0.088 * s;
        const double pr = er * std::clamp(st.value("pupilSize").toDouble(0.68), 0.45, 0.90);
        p.setPen(Qt::NoPen);
        p.setBrush(eye);
        p.drawEllipse(QPointF(exL, ey), er, er * 1.08);
        p.drawEllipse(QPointF(exR, ey), er, er * 1.08);
        p.setBrush(pupil);
        p.drawEllipse(QPointF(exL, ey), pr, pr * 1.08);
        p.drawEllipse(QPointF(exR, ey), pr, pr * 1.08);
        p.setBrush(Qt::white);
        p.drawEllipse(QPointF(exL - er * 0.32, ey - er * 0.34), er * 0.28, er * 0.28);
        p.drawEllipse(QPointF(exR - er * 0.32, ey - er * 0.34), er * 0.28, er * 0.28);
    }

    // Nose
    if (nose) {
        const bool darkNose = (animal == "fox" || animal == "dog" || animal == "bear");
        p.setPen(Qt::NoPen);
        p.setBrush(darkNose ? QColor("#1A1212") : QColor("#F08A9B"));
        p.drawEllipse(QPointF(0.50 * s, (hy + hh * 0.64) * s), (darkNose ? 0.065 : 0.045) * s, (darkNose ? 0.045 : 0.032) * s);
    }

    // Santa hat hint
    if (accessory == "santa") {
        QPainterPath hat;
        hat.moveTo(pt(0.24, hy + 0.04));
        hat.quadTo(pt(0.52, 0.02), pt(0.84, hy - 0.02));
        hat.lineTo(pt(0.76, hy + 0.06));
        hat.closeSubpath();
        p.setPen(Qt::NoPen);
        p.setBrush(acc);
        p.drawPath(hat);
        p.setBrush(QColor("#FAFAF7"));
        p.drawRoundedRect(QRectF(0.22 * s, (hy - 0.01) * s, 0.56 * s, 0.09 * s), 0.045 * s, 0.045 * s);
        p.drawEllipse(QPointF(0.84 * s, hy * s), 0.065 * s, 0.065 * s);
    }
}

} // namespace

QIcon makeTrayIcon(const QJsonObject &style, bool enabled, bool muted, int size)
{
    auto renderAt = [&](int px) -> QPixmap {
        QImage img(px, px, QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::transparent);

        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.setRenderHint(QPainter::SmoothPixmapTransform, true);

        p.save();
        if (!enabled) {
            p.setOpacity(0.55);
        }
        drawHeadVector(p, style, static_cast<double>(px), !enabled);
        p.restore();

        // Clear bottom-right status badge (green = active, amber = muted, gray = paused)
        const double br = px * 0.16;
        const QPointF bc(px - br - px * 0.04, px - br - px * 0.04);
        p.setPen(QPen(QColor("#FFFFFF"), std::max(1.2, px * 0.05)));
        if (!enabled) {
            p.setBrush(QColor("#7F8C8D"));
        } else if (muted) {
            p.setBrush(QColor("#E67E22"));
        } else {
            p.setBrush(QColor("#2ECC71"));
        }
        p.drawEllipse(bc, br, br);

        p.end();
        return QPixmap::fromImage(img);
    };

    QIcon icon;
    for (int px : {22, 32, 48, 64}) {
        icon.addPixmap(renderAt(px));
    }
    if (size != 22 && size != 32 && size != 48 && size != 64) {
        icon.addPixmap(renderAt(size));
    }
    return icon;
}

QImage makeMiniAvatarImage(const QJsonObject &style, int size)
{
    QImage img(size, size, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing, true);
    drawHeadVector(p, style, static_cast<double>(size), false);
    p.end();
    return img;
}

QIcon makeMiniAvatar(const QJsonObject &style, int size)
{
    return QIcon(QPixmap::fromImage(makeMiniAvatarImage(style, size)));
}

QIcon makeWindowIcon(const QJsonObject &style, bool redLook, int size)
{
    auto renderAt = [&](int px) -> QPixmap {
        QImage img(px, px, QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::transparent);
        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing, true);

        const double pad = px * 0.06;
        const double r = px * 0.24;
        QLinearGradient grad(0, 0, px, px);
        if (redLook) {
            grad.setColorAt(0.0, QColor("#C23A54"));
            grad.setColorAt(1.0, QColor("#8E2239"));
        } else {
            grad.setColorAt(0.0, QColor("#E5B437"));
            grad.setColorAt(1.0, QColor("#B98A1E"));
        }
        p.setPen(Qt::NoPen);
        p.setBrush(grad);
        p.drawRoundedRect(QRectF(pad, pad, px - 2 * pad, px - 2 * pad), r, r);

        p.save();
        p.translate(px * 0.10, px * 0.10);
        drawHeadVector(p, style, px * 0.80, false);
        p.restore();

        p.end();
        return QPixmap::fromImage(img);
    };

    QIcon icon;
    for (int px : {32, 48, 64, 128}) {
        icon.addPixmap(renderAt(px));
    }
    if (size != 32 && size != 48 && size != 64 && size != 128) {
        icon.addPixmap(renderAt(size));
    }
    return icon;
}

} // namespace IconMaker
