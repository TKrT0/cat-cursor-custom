#include "catcursoreffect.h"

namespace KWin
{

KWIN_EFFECT_FACTORY_SUPPORTED(CatCursorEffect,
                              "metadata.json",
                              return CatCursorEffect::supported();)

} // namespace KWin

#include "main.moc"
