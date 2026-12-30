#pragma once

#include "catcursor_core.h"

#include <QImage>
#include <QPainter>
#include <QString>

namespace Cat2D
{

constexpr double CANVAS_W = 240.0;
constexpr double CANVAS_H = 220.0;

/// Renders 2D effects (tap marks, Zzz, meow speech bubble, purr hearts, dizzy stars) and/or toy
/// into a QPainter whose coordinate space is [0..w] x [0..h] (top-left origin).
void paintEffects(QPainter &p,
                  int pxW,
                  int pxH,
                  const CatFrameOut &frame,
                  const CatToySpot &toy,
                  const QString &says,
                  bool redLook,
                  bool drawToy,
                  bool drawActFx);

/// Renders an emoji or custom picture sticker with bounce/squash/spin animation.
void paintSticker(QPainter &p,
                  int pxW,
                  int pxH,
                  const CatStickerTransform &st,
                  const QImage &customImage,
                  const QString &emoji);

/// Renders the interactive desktop throwable ball of yarn into a square QImage.
void paintYarnBall(QPainter &p, int pxSize, double spin, bool redLook);

} // namespace Cat2D
