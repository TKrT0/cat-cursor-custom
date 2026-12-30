# Architecture Guide — Cat Cursor

Technical overview of **Cat Cursor** across Linux, Windows 10/11, and planned macOS support. For agent-focused line maps and invariants, see [AGENTS.md](../AGENTS.md). For profiling and budgets, see [PERFORMANCE.md](PERFORMANCE.md).

---

## 1. High-Level Architecture

```mermaid
flowchart LR
    Core["catcursor-core (Rust)\nPhysics · Rigs · Powers · Yarn · Sticker"]
    Studio["catcursor-studio (GPUI 0.2.2)\nAtelier UI · Tray · Audio · Config/Lang"]
    KWin["platforms/linux/kwin-effect (C++ / KWin 6)\nInputEventSpy · GLSL · Cat2D"]
    Win["platform/windows/backend.rs (Win32 + WGL GL 3.3)\nOverlayGl · Win2dFx · WinHookThread · MiniCat"]

    Studio -- "D-Bus (Linux)" --> KWin
    Studio -- "Arc<Mutex> (Windows)" --> Win
    KWin -- "C FFI" --> Core
    Win -- "C FFI" --> Core
    Studio -- "Preview Stage FFI" --> Core
```

### Shared Rust Core (`crates/catcursor-core`)
- **Single source of truth** for movement spring physics (`follower.rs`), 17 procedural animations (`pose.rs`), 96-primitive SDF rig generation (`rig.rs`), 6 superhero particle systems (`powers.rs`), throwable yarn ball (`yarn.rs`), idle toys (`toys.rs`), picture/emoji sticker transforms (`sticker.rs`), 18 built-in styles + JSON serialization (`style.rs`, `json.rs`), and C ABI (`ffi.rs`, mirrored in `crates/catcursor-core/include/catcursor_core.h`).
- **Simulation frame budget:** `< 50 µs` per tick (enforced by unit test `engine_frame_budget_under_50us`).

### Coordinate Systems
| Space | Origin & Axes | Where Used |
| :--- | :--- | :--- |
| **Screen / Desktop** | Top-left, **Y-down** (physical px on Windows PerMonitorV2, logical px on KWin) | `CatMouseInput.screen_x/y`, `quad_left/top`, `spark_bounds`, `Spark.ab`, `Yarn.x/y` |
| **Simulation (`Follower` / `Powers`)** | **Y-up** (`y = -screen_y`) | Internal physics (`follower.rs`, `powers.rs`) |
| **Rig Canvas** | `240 × 220`, **Y-up**, feet at `(120, 58)` | `rig.rs`, `cat.frag`, `CatToySpot`, `CatFrameOut.head_x/y`, `ear_top_y`, `paw_x/y` |

---

## 2. Studio Lifecycle (`crates/catcursor-studio`)

- **On-Demand GPUI Loop (`main.rs`):**
  - Closing the Studio window (`×`, `Esc`, `Ctrl+W`, or tray toggle) exits `Application::run()` completely, dropping all GPUI Vulkan/DX11 and `StageRenderer` EGL/WGL GPU allocations (**0 MB Studio VRAM in background**).
  - Background threads keep running: `cat-cmd-router` (tray/IPC commands), `cat-cue-dispatch` (audio cues), `TrayController` (`ksni` / `Shell_NotifyIconW`), `SoundEngine` (PulseAudio / WinMM), and on Windows `cat-win-overlay` + `cat-win-hooks` + `cat-win-ipc`.
- **Platform Abstraction (`src/platform/`):**
  - `platform/mod.rs` routes OS-specific implementations under `platform/linux/` (`kwin.rs`, `tray.rs`), `platform/windows/` (`backend.rs`, `tray.rs`), and `platform/macos/` (scaffold), all exposing the unified `PlatformBridge`, `PlatformEvent`, and `TrayController` API.
- **Persistence & Upstream Compatibility (`config.rs`, `lang.rs`):**
  - Config dir: `~/.config/cat-cursor/` (Linux) / `%APPDATA%\cat-cursor\` (Windows) with `config.json` and `styles.json`.
  - Automatically imports non-duplicate custom styles and `Languages/*.json` packs from upstream `brocketdesign/cat-cursor` folders.

---

## 3. Desktop Rendering Backends

### Linux — KDE Plasma 6 Wayland (`platforms/linux/kwin-effect/`)
- Passive global `CatInputSpy` captures pointer, mouse buttons (`evdev 0x110..0x117`), scroll/gestures, touch, tablet, and non-modifier keys without interfering with Wayland clients.
- `paintScreen()` draws directly into KWin's OpenGL/GLES framebuffer per output (`viewport.scale()`), strictly bounded by `scheduleRepaint()` dirty rectangles.
- `isSuppressed()` checks lockscreen, color picker, blank cursor, and the topmost visible window under `effects->cursorPos()` (per-monitor fullscreen suppression).
- `platforms/linux/kwin-effect/src/cat2d.cpp` renders 2D FX (`Meow` bubble, `Zzz`, `Purr` hearts, `Fall` stars, tap marks, idle toys, stickers, yarn ball) into cached `QImage` textures.

### Windows 10 / 11 (`crates/catcursor-studio/src/platform/windows/backend.rs`)
- **Zero-Blocking Input (`WinHookThread`):** `WH_MOUSE_LL`, `WH_KEYBOARD_LL`, and `SetWinEventHook` run in a dedicated `GetMessageW` thread and unhook automatically when OFF or suppressed in fullscreen/Steam games (**0 ms input lag**).
- **Dynamic Layered Overlay (`OverlayGl` + `Win2dFx`):**
  - One reusable `1280×1280` WGL OpenGL 3.3 Core FBO + top-down DIB.
  - Each frame computes the tight union rect `cat ∪ sparks ∪ dot ∪ 2D FX` (`compute_overlay_rect`), renders with `gl.scissor`, composites 2D FX (`Win2dFx` with GDI grayscale alpha text masking for full-Unicode `"Dice"` speech bubbles, `Zzz`, hearts, stars, tap marks, stickers), clamps `RGB <= A`, and commits atomically via `UpdateLayeredWindow` (`ULW_ALPHA`).
  - `WinTimerResGuard` (`timeBeginPeriod(1)`) + deadline pacing maintain rock-solid `60.0 FPS` (stepping down to `30 / 15 FPS` when idle/asleep).
- **Protected Shell Z-Order & AMD iGPU Safety:**
  - `disable_dwm_transitions` (`DWMWA_TRANSITIONS_FORCEDISABLED`) prevents black transition frames on AMD Radeon iGPUs.
  - Over the Windows Taskbar, app previews (`TaskListThumbnailWnd`), Start Menu, or foreground `TaskManagerWindow`, `SystemCursorGuard` swaps to a `48×48` hardware Mini-Cat cursor (`make_cursor_bgra`, hotspot `(5, 5)`) that renders above every DWM Z-order band, while hiding `overlay_hwnd`.
- **Yarn Ball:** Dedicated `64×64` click-through layered window (`yarn_hwnd`) rendered procedurally (`render_yarn_ball_bgra`) with multi-monitor virtual screen bounds (`SM_XVIRTUALSCREEN`..).

---

## 4. Packaging & CI (`.github/workflows/build.yml`)
- **Linux:** `./build.sh` (wrapper around `scripts/linux/build.sh`) builds `catcursor-core` (tests), `cat-cursor` (GPUI Studio), and `catcursor_effect.so` (CMake/KWin 6); `packaging/linux/PKGBUILD` packages for Arch Linux.
- **Windows:** GitHub Actions discovers `fxc.exe` (`GPUI_FXC_PATH`) from the Windows SDK, builds `cat-cursor.exe`, creates `CatCursor-Portable-win-x64.zip`, compiles `packaging/windows/cat-cursor.iss` with Inno Setup 6 (`CatCursor-Setup-x64-<ver>.exe` with `[Code]` cursor-safe upgrade/uninstall), and publishes a GitHub Release automatically on `v*` tags.
