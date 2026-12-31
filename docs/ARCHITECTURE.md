# Architecture Guide — Cat Cursor

Technical overview of **Cat Cursor** across Linux (Hyprland/wlroots & KDE Plasma 6), Windows 10/11, and planned macOS support. For agent-focused line maps and invariants, see [AGENTS.md](../AGENTS.md). For profiling and budgets, see [PERFORMANCE.md](PERFORMANCE.md).

---

## 1. High-Level Architecture

```mermaid
flowchart LR
    Core["catcursor-core (Rust, 0 deps)\nPhysics · Rigs · Powers · Yarn · Sticker"]
    Studio["catcursor-studio (GPUI 0.2.2)\nAtelier UI · Tray · Audio · Config/Lang"]
    Layer["platform/linux/layer/ (wlr-layer-shell)\nEGL/GLES 3.0 · Hyprland IPC · Evdev · LayerFx"]
    KWin["platforms/linux/kwin-effect (C++ / KWin 6)\nInputEventSpy · GLSL · Cat2D"]
    Win["platform/windows/backend.rs (Win32 + WGL GL 3.3)\nOverlayGl · Win2dFx · WinHookThread · MiniCat"]
    Preview["examples/preview.rs + tools/preview.html\nZero-dep HTTP + WebGL2 Live Preview"]

    Studio -- "Runtime Router (Linux)" --> Layer
    Studio -- "D-Bus (Linux KDE)" --> KWin
    Studio -- "Arc<Mutex> (Windows)" --> Win
    Layer -- "Rust FFI" --> Core
    KWin -- "C FFI" --> Core
    Win -- "C FFI" --> Core
    Studio -- "Preview Stage FFI" --> Core
    Preview -- "Direct Rust" --> Core
```

### Shared Rust Core (`crates/catcursor-core`)
- **Single source of truth** with **zero external dependencies** (WASM-portable `wasm32-unknown-unknown`) for movement spring physics (`follower.rs` with DPI-normalized gestures & reduced-motion mode), 17 procedural animations (`pose.rs`), 96-primitive zero-alloc SDF rig generation (`rig.rs`), 6 superhero particle systems (`powers.rs` with `SparkScratch`), multi-monitor L-shaped throwable yarn ball (`yarn.rs` + `MonitorRect`), idle toys (`toys.rs`), shared 2D FX DrawList + analytic SDF yarn ball (`fx2d.rs`), rolling telemetry (`metrics.rs`), picture/emoji sticker transforms (`sticker.rs`), **21 built-in styles** (including `Manitas`, `Roky`, and `Mise`) + JSON serialization (`style.rs`, `json.rs`), safe Rust engine (`engine.rs` with `EngineEvent` queue & unified `dirty_rect`), and thin C ABI (`ffi.rs`, `CATCURSOR_ABI_VERSION = 2`, mirrored in `crates/catcursor-core/include/catcursor_core.h`).
- **Simulation frame budget:** `< 50 µs` per tick (currently `~6–18 µs/frame`, enforced by `engine_frame_budget_under_50us`).
- **Portable Shaders (`shaders/wgsl/`):** WGSL shaders validated via `naga` (`tests/wgsl_shaders.rs`) for Metal (MSL), DirectX (HLSL), OpenGL 3.30, and OpenGL ES 3.00.
- **Live Dev Previewer (`examples/preview.rs` + `tools/preview.html`):** zero-dependency `TcpListener` HTTP server serving real `catcursor-core` rig frames and disk-watched `shaders/cat.vert`/`cat.frag` for WebGL2 hot-reload without recompiling Studio.

### Coordinate Systems
| Space | Origin & Axes | Where Used |
| :--- | :--- | :--- |
| **Screen / Desktop** | Top-left, **Y-down** (physical px on Windows PerMonitorV2, logical px on KWin & Hyprland/wlroots) | `CatMouseInput.screen_x/y`, `quad_left/top`, `spark_bounds`, `Spark.ab`, `Yarn.x/y` |
| **Simulation (`Follower` / `Powers`)** | **Y-up** (`y = -screen_y`) | Internal physics (`follower.rs`, `powers.rs`) |
| **Rig Canvas** | `240 × 220`, **Y-up**, feet at `(120, 58)` | `rig.rs`, `cat.frag`, `CatToySpot`, `CatFrameOut.head_x/y`, `ear_top_y`, `paw_x/y` |

---

## 2. Studio Lifecycle & Platform Layout (`crates/catcursor-studio`)

- **On-Demand GPUI Loop (`main.rs`):**
  - Closing the Studio window (`×`, `Esc`, `Ctrl+W`, or tray toggle) exits `Application::run()` completely, dropping all GPUI Vulkan/DX11 and `StageRenderer` EGL/WGL GPU allocations (**0 MB Studio VRAM in background**).
  - Background threads keep running: `cat-cmd-router` (tray/IPC commands), `cat-ctl-ipc` (unified `cat-cursor ctl` CLI/IPC server), `cat-cue-dispatch` (audio cues), `TrayController` (`ksni` / `Shell_NotifyIconW`), `SoundEngine` (PulseAudio / WinMM), plus the active desktop overlay thread (`cat-wayland-overlay` on wlroots, `cat-win-overlay` + `cat-win-hooks` + `cat-win-ipc` on Windows).
- **Platform Abstraction (`src/platform/`):**
  - `platform/mod.rs` defines the single shared `PlatformEvent`, `TrayCommand`, `TraySnapshot`, and `trait DesktopBackend` contract implemented by:
    - `platform/linux/`: `mod.rs`, `backend.rs` (runtime router selecting `LayerShell` vs `KWin` with Cargo features `kwin` and `layer-shell`), `kwin.rs` (KDE Plasma 6 D-Bus + CLI `--toggle`/`--yarn`), `tray.rs` (`ksni`), `hyprland_ipc.rs` (`Hyprland`, `Niri`, and `Sway` `CursorProvider` adapters), `evdev_input.rs`, and `layer/{mod,wayland,gl,runtime,fx}.rs`.
    - `platform/windows/`: `mod.rs`, `backend.rs`, `tray.rs`.
    - `platform/macos/`: `mod.rs` (scaffold implementing `DesktopBackend`, paired with LaunchAgent autostart in `config.rs`).
- **Persistence & Upstream Compatibility (`config.rs`, `lang.rs`):**
  - Config dir: `~/.config/cat-cursor/` (Linux) / `%APPDATA%\cat-cursor\` (Windows) with `config.json` and `styles.json`.
  - Automatically imports non-duplicate custom styles and `Languages/*.json` packs from upstream `brocketdesign/cat-cursor` folders.

---

## 3. Desktop Rendering Backends

### Linux — Hyprland & wlroots (`crates/catcursor-studio/src/platform/linux/`)
- **Modular `wlr-layer-shell` Backend (`layer/`):**
  - `layer/mod.rs`: `LayerShellBridge`, `LayerConfig`, and `zwlr_layer_shell_v1` global probe.
  - `layer/wayland.rs`: per-output `zwlr_layer_surface_v1` (`Layer::Overlay`, `exclusive_zone = -1`, `KeyboardInteractivity::None`, empty `wl_region` input region for 100% click-through).
  - `layer/gl.rs`: direct `wl_egl_window` + OpenGL ES 3.0 renderer reusing `shaders/*.vert/frag` (`#version 300 es`), full-buffer hardware fast-clear (prevents Wayland double/triple-buffer `EGL_BUFFER_DESTROYED` artifacts), scissored draw pass, `wl_surface.damage_buffer`, and `tex_sub_image_2d` reuse for `fx_tex`.
  - `layer/runtime.rs`: adaptive FPS pacing (`15–240 Hz` matching monitor refresh rate) and lazy EGL allocation with `attach(None)` buffer detach on inactive, disabled, or fullscreen outputs (**0 MB idle VRAM**).
  - `layer/fx.rs`: `tiny-skia` + `cosmic-text` 2D FX rasterizer consuming `catcursor_core::fx2d` (analytic SDF yarn ball, all 4 idle toys, `Zzz`, hearts, dizzy stars, tap rays, real speech-bubble text, and `256×256`-capped picture stickers).
- **Wayland Compositor IPC (`hyprland_ipc.rs`):** direct `UnixStream` providers for **Hyprland** (`.socket.sock`/`.socket2.sock`), **Niri** (`$NIRI_SOCKET`), and **Sway** (`$SWAYSOCK` i3-ipc binary framing) providing exact multi-monitor geometry, refresh rates, and per-monitor fullscreen suppression.
- **Optional Passive Input (`evdev_input.rs`):** zero-dependency Linux `/dev/input/event*` reader filtered via `/sys/class/input/*/device/capabilities` to pointer/keyboard devices only; degrades silently to a 0-thread no-op when not in the `input` group.

### Linux — KDE Plasma 6 Wayland (`platforms/linux/kwin-effect/`)
- Passive global `CatInputSpy` captures pointer, mouse buttons (`evdev 0x110..0x117`), scroll/gestures, touch, tablet, and non-modifier keys without interfering with Wayland clients.
- `paintScreen()` draws directly into KWin's OpenGL/GLES framebuffer per output (`viewport.scale()`), strictly bounded by `scheduleRepaint()` dirty rectangles.
- `isSuppressed()` checks lockscreen, color picker, blank cursor, and the topmost visible window under `effects->cursorPos()` (per-monitor fullscreen suppression).
- `platforms/linux/kwin-effect/src/cat2d.cpp` renders 2D FX (`Meow` bubble, `Zzz`, `Purr` hearts, `Fall` stars, tap marks, idle toys, stickers, yarn ball) into cached `QImage` textures.

### Windows 10 / 11 (`crates/catcursor-studio/src/platform/windows/backend.rs`)
- **Zero-Blocking Input (`WinHookThread`):** `WH_MOUSE_LL`, `WH_KEYBOARD_LL`, and `SetWinEventHook` run in a dedicated `GetMessageW` thread and unhook automatically when OFF or suppressed in fullscreen/Steam games (**0 ms input lag**).
- **Dynamic Layered Overlay (`OverlayGl` + `Win2dFx`):**
  - One reusable `1280×1280` WGL OpenGL 3.3 Core FBO + top-down DIB.
  - Each frame computes the tight union rect `cat ∪ sparks ∪ dot ∪ 2D FX` (`compute_overlay_rect`), renders with `gl.scissor`, composites 2D FX, clamps `RGB <= A`, and commits atomically via `UpdateLayeredWindow` (`ULW_ALPHA`).
  - `WinTimerResGuard` (`timeBeginPeriod(1)`) + deadline pacing maintain `60.0 FPS` (stepping down to `30 / 15 FPS` when idle/asleep).
- **Protected Shell Z-Order & AMD iGPU Safety:** `disable_dwm_transitions` prevents AMD iGPU black frames; over Taskbar/app previews/Task Manager, `SystemCursorGuard` swaps to a `48×48` hardware Mini-Cat cursor while hiding `overlay_hwnd`.
- **Yarn Ball:** Dedicated `64×64` click-through layered window (`yarn_hwnd`) with multi-monitor virtual screen bounds.

---

## 4. Packaging & CI (`.github/workflows/build.yml`)
- **Linux (`linux-check` & `linux-wlroots-build`):**
  - `./build.sh` (wraps `scripts/linux/build.sh`) builds `catcursor-core`, `cat-cursor`, and conditionally `catcursor_effect.so` when KWin headers + CMake are present (`./build.sh --wlroots` skips KWin).
  - `packaging/linux/PKGBUILD` treats `kwin` and `libepoxy` as `optdepends`.
  - CI validates all 3 Cargo feature combinations (`default`, `--features layer-shell`, `--features kwin`), runs workspace tests, and packages `CatCursor-wlroots-linux-x64.tar.gz`.
- **Windows (`windows-build`):** discovers `fxc.exe` (`GPUI_FXC_PATH`), builds `cat-cursor.exe`, creates `CatCursor-Portable-win-x64.zip`, and compiles `packaging/windows/cat-cursor.iss` with Inno Setup 6 (`CatCursor-Setup-x64-<ver>.exe`).
- **Release (`publish-release`):** automatically publishes Windows + Linux wlroots artifacts with `SHA256SUMS.txt` on `v*` tags.
