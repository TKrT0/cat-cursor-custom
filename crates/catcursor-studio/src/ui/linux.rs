//! Linux-specific GPUI Studio chrome, Wayland/X11 CSD handles, and safe window lifecycle.
//!
//! Critical Wayland/X11 invariant (GPUI 0.2.2):
//! `WaylandWindow::drop()` queues `xdg_toplevel.destroy` / `wl_surface.destroy` on the Wayland
//! socket and spawns an async task `client.drop_window(&surface_id)` which stops `calloop` once
//! `windows.is_empty()`. Calling `cx.quit()` / `app.quit()` synchronously right after
//! `window.remove_window()` (or inside `on_window_closed`) stops `calloop` *before* the destroy
//! requests are flushed to KWin/Hyprland, leaving a frozen zombie surface on screen while a new
//! `Application::run()` opens a second window. Therefore Linux closes windows via
//! `window.remove_window()` alone and lets GPUI's native `drop_window` stop the loop cleanly.

use super::{icon, make_tooltip, CatStudioView, WindowSignal};
use crate::lang::Lang;
use crate::theme::Theme;
use gpui::*;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub fn window_options(cx: &mut App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1120.0), px(740.0)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Cat Cursor".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_decorations: Some(WindowDecorations::Client),
        window_min_size: Some(size(px(900.0), px(620.0))),
        app_id: Some("cat-cursor".into()),
        focus: true,
        show: true,
        is_resizable: true,
        is_minimizable: true,
        is_movable: true,
        ..Default::default()
    }
}

pub fn after_open_window() {}

pub fn register_window_closed_handler(_cx: &mut App) {
    // Do NOT call `cx.quit()` synchronously here on Linux; GPUI's `WaylandClient::drop_window`
    // and `X11Client::drop_window` automatically stop `calloop` after flushing surface destruction.
}

pub fn close_window<V: 'static>(window: &mut Window, _cx: &mut Context<V>) {
    window.remove_window();
}

pub fn after_run_cleanup() {}

pub fn spawn_window_signal_pump(rx: Receiver<WindowSignal>, cx: &mut App) {
    cx.spawn(async move |cx| loop {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        let mut focus = false;
        let mut close = false;
        let mut quit = false;
        while let Ok(sig) = rx.try_recv() {
            match sig {
                WindowSignal::Focus => focus = true,
                WindowSignal::Close => close = true,
                WindowSignal::Quit => quit = true,
            }
        }
        if quit || close {
            let had_windows = cx
                .update(|app| {
                    let wins = app.windows();
                    let any = !wins.is_empty();
                    for win in wins {
                        let _ = win.update(app, |_, window, _| {
                            window.remove_window();
                        });
                    }
                    if !any {
                        app.quit();
                    }
                    any
                })
                .unwrap_or(false);
            if had_windows {
                // Safety fallback: allow WaylandSource to flush `xdg_toplevel.destroy` and
                // `client.drop_window` to stop `calloop`; only force `app.quit()` if still alive.
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let _ = cx.update(|app| {
                    if app.windows().is_empty() {
                        app.quit();
                    }
                });
            }
            break;
        }
        if focus {
            let _ = cx.update(|app| {
                if let Some(win) = app.windows().first().copied() {
                    let _ = win.update(app, |_, window, _| {
                        window.activate_window();
                    });
                }
            });
        }
    })
    .detach();
}

pub fn titlebar_left_inset() -> Pixels {
    px(16.0)
}

pub fn window_corner_radius(is_maximized: bool) -> Pixels {
    if is_maximized {
        px(0.0)
    } else {
        px(11.0)
    }
}

pub fn configure_drag_area(d: Div) -> Div {
    d.window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |ev, window, _| {
            if ev.click_count >= 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
}

pub fn render_resize_edges(is_maximized: bool) -> Div {
    if is_maximized {
        return div();
    }
    let edge = px(5.0);
    let corner = px(11.0);
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .left_0()
                .top(corner)
                .bottom(corner)
                .w(edge)
                .cursor(CursorStyle::ResizeLeftRight)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::Left)
                }),
        )
        .child(
            div()
                .absolute()
                .right_0()
                .top(corner)
                .bottom(corner)
                .w(edge)
                .cursor(CursorStyle::ResizeLeftRight)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::Right)
                }),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left(corner)
                .right(corner)
                .h(edge)
                .cursor(CursorStyle::ResizeUpDown)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::Top)
                }),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left(corner)
                .right(corner)
                .h(edge)
                .cursor(CursorStyle::ResizeUpDown)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::Bottom)
                }),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size(corner)
                .cursor(CursorStyle::ResizeUpLeftDownRight)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::TopLeft)
                }),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .right_0()
                .size(corner)
                .cursor(CursorStyle::ResizeUpRightDownLeft)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::TopRight)
                }),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .size(corner)
                .cursor(CursorStyle::ResizeUpRightDownLeft)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::BottomLeft)
                }),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .right_0()
                .size(corner)
                .cursor(CursorStyle::ResizeUpLeftDownRight)
                .on_mouse_down(MouseButton::Left, |_, w, _| {
                    w.start_window_resize(ResizeEdge::BottomRight)
                }),
        )
}

pub fn render_window_controls(
    is_maximized: bool,
    t: Theme,
    min_tip: String,
    max_tip: String,
    close_tip: String,
    cx: &mut Context<CatStudioView>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .child(
            div()
                .w(px(1.0))
                .h(px(16.0))
                .mx(px(4.0))
                .bg(t.border_hairline)
                .flex_shrink_0(),
        )
        .child(
            div()
                .id("wc-min")
                .size(px(32.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0))
                .hover(move |st| st.bg(t.bg_hover).border_color(t.border_hairline))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .tooltip(make_tooltip(min_tip, t))
                .on_click(|_, window, _| window.minimize_window())
                .child(icon("icons/minimize.svg", 12.0, t.text_secondary)),
        )
        .child(
            div()
                .id("wc-max")
                .size(px(32.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0))
                .hover(move |st| st.bg(t.bg_hover).border_color(t.border_hairline))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .tooltip(make_tooltip(max_tip, t))
                .on_click(|_, window, _| window.zoom_window())
                .child(icon(
                    if is_maximized {
                        "icons/restore.svg"
                    } else {
                        "icons/maximize.svg"
                    },
                    11.0,
                    t.text_secondary,
                )),
        )
        .child(
            div()
                .id("wc-close")
                .size(px(32.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0))
                .hover(move |st| st.bg(t.danger).border_color(t.danger))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .tooltip(make_tooltip(close_tip, t))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.commit_text_edit(cx);
                    this.shared.lock().unwrap().save();
                    close_window(window, cx);
                }))
                .child(icon("icons/close.svg", 12.0, t.text_primary)),
        )
}

pub fn backend_connected_label(lang: &Lang, debug_state: &str) -> String {
    if debug_state.starts_with("wlroots") {
        lang.ui(
            "Wayland active",
            "Wayland activo",
            "Wayland actif",
            "Wayland 有効",
            "Wayland 已连接",
        )
    } else {
        lang.ui(
            "KWin active",
            "KWin activo",
            "KWin actif",
            "KWin 有効",
            "KWin 已连接",
        )
    }
}
