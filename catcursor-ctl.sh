#!/usr/bin/env bash
set -euo pipefail

BUS="org.kde.KWin"
OBJ="/CatCursor"
IFACE="org.kde.kwin.CatCursor"
EFFECT="catcursor_effect"

usage() {
    cat <<EOF
Usage: $0 <command> [args]

Commands:
  load                     Load the effect in KWin
  unload                   Unload the effect in KWin (restores system cursor)
  toggle                   Toggle Cat Cursor on/off
  style <id>               Switch character:
                             midnight, marmalade, tuxedo, calico, siamese, smoke,
                             fox, bunny, bear, puppy, santa, frog,
                             voltpaw, emberfox, frostbun, bouldor, duskclaw, novahound
  next                     Cycle to next character
  size <percent>           Set size (25..250, default 72)
  opacity <0..1>           Set opacity (0.1..1.0)
  pointer <smart|off|on>   System cursor visibility (smart=hide arrow only, off=always hide, on=keep arrow)
  dot <on|off>             Show/hide click guide dot
  windows <on|off>         Enable/disable window reactions (maximize, minimize, drag, app launch)
  yarn                     Throw or put away the interactive desktop yarn ball
  meow [loudness]          Trigger meow animation (0.0..1.0)
  debug                    Show live KWin effect version and input/window counters
EOF
}

cmd="${1:-help}"
case "$cmd" in
    load)
        qdbus6 "$BUS" /Effects org.kde.kwin.Effects.unloadEffect catcursor 2>/dev/null || true
        qdbus6 "$BUS" /Effects org.kde.kwin.Effects.loadEffect "$EFFECT"
        ;;
    unload)
        qdbus6 "$BUS" /Effects org.kde.kwin.Effects.unloadEffect "$EFFECT" 2>/dev/null || true
        qdbus6 "$BUS" /Effects org.kde.kwin.Effects.unloadEffect catcursor 2>/dev/null || true
        ;;
    toggle)  qdbus6 "$BUS" "$OBJ" "$IFACE.toggle" ;;
    style)   qdbus6 "$BUS" "$OBJ" "$IFACE.setStyle" "${2:?Specify style id}" ;;
    next)    qdbus6 "$BUS" "$OBJ" "$IFACE.nextStyle" ;;
    size)    qdbus6 "$BUS" "$OBJ" "$IFACE.setSize" "${2:?Specify size percent}" ;;
    opacity) qdbus6 "$BUS" "$OBJ" "$IFACE.setOpacity" "${2:-1.0}" ;;
    pointer)
        case "${2:-smart}" in
            on)    qdbus6 "$BUS" "$OBJ" "$IFACE.setHidePointerMode" 0 ;;
            smart) qdbus6 "$BUS" "$OBJ" "$IFACE.setHidePointerMode" 1 ;;
            off)   qdbus6 "$BUS" "$OBJ" "$IFACE.setHidePointerMode" 2 ;;
            *)     usage; exit 1 ;;
        esac
        ;;
    dot)
        if [[ "${2:-}" == "off" ]]; then
            qdbus6 "$BUS" "$OBJ" "$IFACE.setShowDot" false
        else
            qdbus6 "$BUS" "$OBJ" "$IFACE.setShowDot" true
        fi
        ;;
    windows)
        if [[ "${2:-}" == "off" ]]; then
            qdbus6 "$BUS" "$OBJ" "$IFACE.setWindowReactions" false
        else
            qdbus6 "$BUS" "$OBJ" "$IFACE.setWindowReactions" true
        fi
        ;;
    yarn)    qdbus6 "$BUS" "$OBJ" "$IFACE.toggleYarn" ;;
    meow)    qdbus6 "$BUS" "$OBJ" "$IFACE.triggerMeow" "${2:-0.8}" ;;
    debug)   qdbus6 "$BUS" "$OBJ" "$IFACE.debugState" ;;
    *)       usage ;;
esac
