# AGENTS.md — Fast Context & Invariants for Cat Cursor

Read this file first before scanning the repo. It avoids full-file reads of large modules (`ui.rs`, `platform/windows/backend.rs`, `catcursoreffect.cpp`) and documents hard-won cross-platform invariants.

## Codebase Map (Cross-Platform: Linux, Windows, macOS)

| Path | Lines | Purpose |
| :--- | ---: | :--- |
| `crates/catcursor-core/src/` | ~5.0k | Pure Rust FFI simulation (`follower.rs`, `pose.rs`, `rig.rs`, `powers.rs`, `yarn.rs`, `toys.rs`, `sticker.rs`, `style.rs`, `json.rs`, `ffi.rs`). |
| `crates/catcursor-core/include/catcursor_core.h` | ~171 | Shared C ABI header for native C++/ObjC/Swift compositor/overlay bridges. |
| `crates/catcursor-studio/src/main.rs` | ~279 | Entry point, single-instance guard, daemon/on-demand `Application::run()` tray loop, `#[cfg(target_os = "windows")]` DPI & `WM_QUIT` hooks. |
| `crates/catcursor-studio/src/ui/` | ~5.3k | GPUI 0.2.2 Studio UI split per OS: `mod.rs` (shared state, stage, inspector), `linux.rs` (Wayland/X11 CSD & safe flush-before-quit), `windows.rs` (Win11 Snap Layouts `WindowControlArea::Min/Max`, DWM, `apply_window_icon`), `macos.rs` (traffic-light inset & AppKit chrome). |
| `crates/catcursor-studio/src/platform/mod.rs` | ~35 | OS router exporting unified `PlatformBridge`, `PlatformEvent`, `TrayController`, `TraySnapshot`, `TrayCommand`. |
| `crates/catcursor-studio/src/platform/linux/` | ~2.7k | `mod.rs`, `backend.rs` (runtime router: `LayerShell` vs `KWin`), `kwin.rs` (KDE Plasma 6 D-Bus + CLI `--toggle`/`--yarn`), `tray.rs` (`ksni`), `hyprland_ipc.rs` (direct UNIX socket cursor & true-fullscreen provider), `evdev_input.rs` (optional filtered passive input spy), `layer/{mod,wayland,gl,runtime,fx}.rs` (`wlr-layer-shell` + EGL/GLES 3.0 + `tiny-skia` 2D FX). |
| `crates/catcursor-studio/src/platform/windows/` | ~3.9k | `mod.rs`, `backend.rs` (Win32 overlay, WGL GL 3.3, 2D FX, yarn ball, Mini-Cat hardware cursor, dedicated hook thread, fullscreen suppression), `tray.rs` (`Shell_NotifyIconW`). |
| `crates/catcursor-studio/src/platform/macos/` | ~125 | `mod.rs` scaffold defining the macOS backend/tray contract for future AppKit/Metal/CGEventTap implementation. |
| `tools/` | ~260 | `preview.html` + `preview.sh` (connects to `crates/catcursor-core/examples/preview.rs` for zero-recompile WebGL2 pet & shader hot-reload). |
| `crates/catcursor-studio/src/stage_gl.rs` | ~866 | 60 FPS live preview renderer (EGL GLES 3.0 Linux / WGL GL 3.3 Windows). |
| `crates/catcursor-studio/src/sound.rs` | ~608 | Shared WAV decoder + polyphonic mixer (PulseAudio Linux / WinMM `waveOut` Windows). |
| `crates/catcursor-studio/src/avatar.rs` | ~410 | Analytic SDF avatar generator (Studio thumbnails, tray icons, Windows `48×48` hardware Mini-Cat cursor `make_cursor_bgra`). |
| `crates/catcursor-studio/src/config.rs` / `lang.rs` | ~277 / 191 | Settings/styles persistence, autostart, 5 locales + upstream `brocketdesign/cat-cursor` auto-import. |
| `platforms/linux/kwin-effect/src/catcursoreffect.cpp` | ~1.4k | KDE Plasma 6 Wayland KWin compositor effect (`CatInputSpy`, GLSL SDF + batched sparks, `Cat2D` FX, multi-monitor fullscreen suppression). |
| `platforms/linux/kwin-effect/src/cat2d.cpp` | ~552 | Qt `QPainter` 2D FX for KWin (speech bubbles, Zzz, hearts, stars, toys, stickers, yarn ball). |
| `shaders/` | ~500 | Shared GLSL (`cat.vert/frag`, `spark.vert/frag`, `dot.frag`, `tex.frag`). Header `#version 330 core` or `#version 300 es` is prepended at runtime. |
| `packaging/linux/` | — | Arch `PKGBUILD`, `cat-cursor.desktop`, `cat-cursor.svg`. |
| `packaging/windows/` | ~174 | Inno Setup 6 (`cat-cursor.iss`) per-user installer + `[Code]` cursor-restoring updater/uninstaller, `cat-cursor.ico`, `build-windows.ps1`. |
| `packaging/macos/` | — | Reserved for macOS `.app` / `.dmg` bundle packaging. |
| `scripts/linux/` | — | `build.sh` (wrapped by root `./build.sh`), `uninstall.sh`, `catcursor-ctl.sh`. |
| `.github/workflows/build.yml` | ~94 | CI + automatic GitHub Release on `v*` tags (discovers `GPUI_FXC_PATH` for DX11 shaders). |

---

## Line-Range Index for Large Files (Read Slices Only)

### `crates/catcursor-studio/src/ui.rs`
- `L26-237`: `SharedAppState` (settings/style mutations, platform sync, tray commands)
- `L346-703`: `StudioStrings` (5-language UI dictionary)
- `L704-1420`: `CatStudioView` state, 60/20 FPS preview pump, inline text editor, slider/HSV drag helpers
- `L1421-1879`: Reusable widgets (`render_switch`, `render_slider`, `render_inline_text_field`, `render_resize_edges`, `render_drag_spacer`)
- `L1880-3366`: `Render::render` (Titlebar, Atelier viewport, filmstrip, Command Palette `Ctrl+K`, outer CSD shell)
- `L3367-4617`: Right inspector tabs (`render_style_inspector`, `render_gpu_hsv_picker`, `render_shape_inspector`, `render_cursor_inspector`)
- `L4618-4655`: `spawn_window_signal_pump`

### `crates/catcursor-studio/src/platform/windows/backend.rs`
- `L83-250`: `init_dpi_awareness`, `monitor_dpi_scale`, `WinTimerResGuard` (`timeBeginPeriod(1)`), `compute_overlay_rect`, `drain_thread_quit_messages`
- `L252-490`: `disable_dwm_transitions`, `is_task_manager_foreground`, `check_higher_band_under_cursor`, `keep_overlay_topmost`, `overlay_wnd_proc`
- `L492-661`: `ipc_wnd_proc` (`WM_IPC_*`, `WM_CLOSE`, `WM_QUERYENDSESSION`, `WM_ENDSESSION`, `WM_HOTKEY`), `handle_single_instance`
- `L662-901`: `HookInputState`, `mouse_hook_proc`, `kbd_hook_proc`, `win_event_proc`, `WinHookThread` (dedicated zero-blocking hook thread)
- `L902-1058`: `WinCursorMode`, `create_hcursor_from_bgra`, `SystemCursorGuard` (`Native` / `Hidden` / `MiniCat`)
- `L1059-1656`: `OverlayGl` (WGL GL 3.3 FBO, batched sparks, cat SDF, dot, `gl.scissor` + premultiplied BGRA clamp)
- `L1657-1853`: `WinOverlayConfig`, `KWinBridge` public API (matches Linux `kwin.rs` 1-to-1)
- `L1854-2600`: `Win2dFx` (`Meow` speech bubble from *Dice*, `Zzz`, hearts, dizzy stars, tap marks, Picture/Emoji stickers)
- `L2601-end`: `render_yarn_ball_bgra`, `is_windows_suppressed`, `run_win_overlay_loop`

### `platforms/linux/kwin-effect/src/catcursoreffect.cpp`
- `L316-340`: `isSuppressed()` (per-monitor fullscreen + lockscreen + color picker + blank cursor)
- `L488-622`: `CatInputSpy` handlers (motion, buttons, touch, axis, gestures, tablet, keys)
- `L623-744`: `checkCursorShape`, `updateCursorVisibility`, `scheduleRepaint` (tight dirty rect)
- `L745-840`: `prePaintScreen` (multi-monitor once-per-tick step, virtual screen yarn bounds, adaptive timer)
- `L982-1227`: `paintScreen` (yarn, batched sparks, toy, SDF/sticker, 2D FX, pointer dot)
- `L1257-1435`: D-Bus control slots (`org.kde.kwin.CatCursor`)

---

## Critical Do-Not-Break Invariants

### GPUI 0.2.2 on Windows
1. **Never put `.track_focus(...)` or `.on_mouse_down(...)` on the outer shell `div()` wrapping the titlebar.** GPUI's `track_focus` calls `window.prevent_default()` on mouse down, which causes `WM_NCLBUTTONDOWN` (`HTCAPTION` drag & 8-edge resize) to return `Some(0)` and skip `DefWindowProcW`. Keep `.track_focus` on the body below the titlebar only.
2. **Never use `window.zoom_window()` on Windows** — GPUI 0.2.2 only calls `SW_MAXIMIZE` and never restores. Use `WindowControlArea::Max` / `WindowControlArea::Min` on Windows (and `window.zoom_window()` / `render_resize_edges()` on Linux).
3. **Always leave `6px` top clearance (`pt(px(6.0))`) above `WindowControlArea::Drag`** when not maximized so `HTTOP` resize works at the top border.
4. **Always call `platform::drain_thread_quit_messages()`** after `Application::run()` exits on Windows so duplicate `WM_QUIT` messages don't break reopening Studio.

### Windows 10/11 Native Overlay (`platform/windows/backend.rs`)
5. **Low-level hooks (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`) MUST stay on the dedicated `WinHookThread` (`GetMessageW` only, zero `sleep`, zero OpenGL)** and MUST unhook when `!active_now` (OFF or in fullscreen/Steam games). Putting hooks on a sleeping thread causes system-wide mouse stutter ("static mousepad" feel).
6. **Always call `UpdateLayeredWindow` BEFORE `ShowWindow`**; use `overlay_wnd_proc` (`WM_ERASEBKGND => 1`, `WM_PAINT => BeginPaint/EndPaint`), `disable_dwm_transitions(hwnd)` (`DWMWA_TRANSITIONS_FORCEDISABLED`), and strict premultiplied BGRA clamping (`b, g, r <= a`). Hide `overlay_hwnd` when `TaskManagerWindow` is foreground (prevents AMD Radeon iGPU MPO black plane).
7. **Taskbar & app previews (`TaskListThumbnailWnd` / `explorer.exe` `WS_EX_TOPMOST`)** sit in protected DWM Z-order bands (`ZBID_IMMERSIVE`/`ZBID_UIACCESS`). Use `WinCursorMode::MiniCat` (`48×48` hardware cursor) over them, and **exclude `#32768` and `Xaml_WindowedPopupClass`** so right-click context menus never hide superhero particles.
8. **Dynamic overlay sizing (`compute_overlay_rect`, up to `1280×1280`) + `WinTimerResGuard` (`timeBeginPeriod(1)`)** keep superhero trails unclipped at steady `60.0 FPS` while idle frames only transfer `~190×180`.
9. **Inno Setup `[Code]`** (`packaging/windows/cat-cursor.iss`) must always send `CAT_WM_IPC_QUIT` and call `SystemParametersInfoW(CAT_SPI_SETCURSORS, 0, 0, 0)` on install/upgrade/uninstall so the Windows cursor never disappears.

---

## Fast Verification & Release Checklist

- **Verify Windows symbols locally on Linux (no cross-compile needed):**
  Inspect `~/.cargo/registry/src/*/windows-sys-0.59.0/src/Windows/Win32/` directly for exact signatures/constants before pushing Windows changes. Avoid adding new `windows-sys` Cargo features when runtime `LoadLibraryA`/`GetProcAddress` suffices (`dwmapi.dll`, `shcore.dll`, `winmm.dll`, `user32.dll`).
- **Build & test locally (Linux):**
  ```bash
  cargo check --workspace && cargo test --release -p catcursor-core   # Fast check (~15s)
  ./build.sh                                                          # Full release + KWin plugin
  ./build.sh --install                                                # System-wide KDE install
  ```
- **Release bump (3 files):**
  1. `crates/catcursor-studio/Cargo.toml` (`version = "X.Y.Z"`)
  2. `packaging/linux/PKGBUILD` (`pkgver=X.Y.Z`)
  3. `packaging/windows/cat-cursor.iss` (`#define MyAppVersion "X.Y.Z"`)
  Then commit, `git tag -a vX.Y.Z -m "Cat Cursor vX.Y.Z"`, and `git push origin main vX.Y.Z` to trigger `.github/workflows/build.yml` and publish the GitHub Release.
