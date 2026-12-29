# Cat Cursor (Linux KDE Plasma 6 & Windows 10/11)

An animated animal & superhero cursor companion built natively in **Rust** for **Linux (KDE Plasma 6 / Wayland)** and **Windows 10 / 11**, powered by a shared physics & procedural animation core (`catcursor-core`), GPU **OpenGL / GLSL SDF** rendering, and a unified GPU-accelerated **GPUI Atelier Studio**.

> **Origin & Attribution**
> This project is an independent cross-platform native port inspired by [**brocketdesign/cat-cursor**](https://github.com/brocketdesign/cat-cursor). The original character roster, procedural animation concepts, multi-language packs, and sound assets originate from upstream `brocketdesign/cat-cursor`; the Rust simulation engine (`catcursor-core`), KWin 6 Wayland compositor plugin (`kwin-effect`), native Win32/OpenGL 3.3 Core layered overlay (`win_backend`), GLSL SDF & particle shaders, and GPUI Atelier Studio (`catcursor-studio`) were engineered from scratch for Linux and Windows. Existing custom styles and community language packs from `brocketdesign/cat-cursor` are imported automatically.

---

## Features

### Native Cross-Platform Engine (Linux + Windows 10/11)
- **Shared Rust Core (`catcursor-core`):** 60 FPS spring physics, 17 procedural animations, superhero particle emitters, and throwable yarn-ball simulation shared identically between Linux and Windows.
- **Multi-Monitor & Mixed-DPI Aware:**
  - **Windows 10/11:** Per-Monitor DPI Awareness V2 (`SetProcessDpiAwarenessContext`), dynamic per-monitor DPI scaling, negative-coordinate virtual desktop support, and per-monitor fullscreen detection (a fullscreen game or video on Monitor 2 will not hide your companion while you work on Monitor 1).
  - **Linux (KDE Plasma 6 / Wayland):** Per-output `RenderViewport` scaling, dirty-rect multi-screen compositing, virtual desktop yarn bounds across monitors, and per-monitor fullscreen suppression.
- **Smart Pointer & Respectful Auto-Suppression:**
  - **Smart Pointer Mode (Default):** Hides the standard arrow while keeping precision cursors visible (resize borders, text I-beam, hands, crosshairs, etc.) and smoothly shrinking the companion (`62%`) out of the way.
  - **Automatic Game & Fullscreen Hiding:** Automatically hides the companion and restores the native cursor in exclusive/borderless fullscreen games, fullscreen video players, lock screens, or whenever an app hides the system cursor (`CURSOR_SHOWING` / `isBlank`).
  - **Window & Input Reactions:** Reacts to left/right/middle clicks, drags, scroll wheels, typing (auto-fade while typing, ignoring modifier-only shortcuts), window move/minimize/restore, app launches (KWin), shake-to-purr / dizzy-fall gestures, and volume changes.

### Characters, Shaders & Interactive Studio
- **18 Built-in Companions:** Midnight, Marmalade, Tuxedo, Calico, Siamese, Smoke, Fox, Bunny, Bear, Puppy, Santa Paws, Emoji/Picture sticker mode, plus **6 Superheroes** (*Voltpaw, Emberfox, Frostbun, Bouldor, Duskclaw, Novahound*) with GPU-batched particle powers (lightning, fire, ice, quake, shadow, stardust).
- **Atelier GPUI Studio (`cat-cursor`):**
  - GPU-accelerated frameless window with native drag, Aero Snap / Wayland move, double-click maximize, and 8-edge resize.
  - Full-bleed 60 FPS live OpenGL character stage — click to paw-tap, scroll to roll, drag horizontally to rotate, or preview any animation.
  - Inspector for proportions, coat patterns, custom 2D HSV + HEX color picker, accessories, hero powers, custom emojis/PNG stickers, **Surprise Me** generator, and **`Ctrl+K` Command Palette**.
  - On-demand tray lifecycle: closing the Studio window releases UI/GPU memory while keeping the desktop companion, system tray, audio, and global shortcut (`Ctrl+Alt+Shift+C`) active.
- **Interactive Yarn Ball & Audio:** Throw, grab, fling, and bounce the desktop yarn ball across all connected monitors (right-click to put away); includes PipeWire/PulseAudio (Linux) and WinMM (Windows) sound effects, idle toys, and 5 built-in languages (`English`, `Español`, `Français`, `日本語`, `简体中文`).

---

## Download & Install

### Windows 10 / 11 (Pre-built Releases)
Download the latest release from [**GitHub Releases**](https://github.com/TKrT0/cat-cursor-custom/releases):

- **Installer (Recommended):** `CatCursor-Setup-x64-*.exe` — zero-UAC per-user install to `%LOCALAPPDATA%\CatCursor` with optional Start with Windows tray autostart and clean uninstaller.
- **Portable:** `CatCursor-Portable-win-x64.zip` — extract and run `cat-cursor.exe` directly.

### Linux — KDE Plasma 6 (Wayland)

#### Dependencies

**Arch Linux / CachyOS / EndeavourOS**
```bash
sudo pacman -S --needed rust cmake extra-cmake-modules pkgconf \
  kwin libpulse libepoxy vulkan-icd-loader wayland librsvg
```

**Fedora KDE**
```bash
sudo dnf install rust cargo cmake extra-cmake-modules pkgconf-pkg-config \
  kwin-devel pulseaudio-libs-devel libepoxy-devel vulkan-loader \
  wayland-devel librsvg2-tools
```

**Debian / Ubuntu / Kubuntu (Plasma 6)**
```bash
sudo apt install cargo rustc cmake extra-cmake-modules pkg-config \
  kwin-dev libpulse-dev libepoxy-dev libvulkan1 libwayland-dev librsvg2-bin
```

**openSUSE Tumbleweed**
```bash
sudo zypper install rust cargo cmake extra-cmake-modules pkgconf \
  kwin6-devel libpulse-devel libepoxy-devel libvulkan1 wayland-devel rsvg-convert
```

#### Build & Install from Source (Linux)
```bash
git clone https://github.com/TKrT0/cat-cursor-custom.git
cd cat-cursor-custom

# Build Rust workspace, run core unit tests, and build the KWin 6 effect
./build.sh

# Install system-wide (KWin effect + cat-cursor GPUI Studio + desktop icon)
./build.sh --install
```

Launch **Cat Cursor** from your application menu or run:
```bash
cat-cursor              # Open Atelier Studio + activate companion
cat-cursor --background # Start silently in the system tray
```

> The KWin effect is **not** forced on login unless you enable **Start with system** in Studio. Quitting from the system tray cleanly unloads the effect and restores your native cursor.

#### Arch Linux Package (`PKGBUILD`)
```bash
cd packaging
makepkg -si
```

#### Uninstall (Linux)
```bash
./uninstall.sh
```

### Build from Source on Windows 10 / 11
Requires Rust (`msvc` toolchain), Windows 10/11 SDK (`fxc.exe` for GPUI shaders), and optionally Inno Setup 6 (`iscc`) for the installer:

```powershell
.\packaging\windows\build-windows.ps1
```

Outputs `CatCursor-Portable-win-x64.zip` and `CatCursor-Setup-x64-*.exe` into `dist\`.

---

## CLI, Shortcut & D-Bus Control

Global toggle shortcut (Linux Wayland & Windows): **`Ctrl + Alt + Shift + C`**

On KDE Plasma 6, you can also control the live KWin effect via `./catcursor-ctl.sh` or `qdbus6`:

```bash
./catcursor-ctl.sh toggle                 # Pause / resume companion
./catcursor-ctl.sh style voltpaw          # Switch character
./catcursor-ctl.sh pointer smart          # smart | off | on
./catcursor-ctl.sh windows on             # Toggle window reactions
./catcursor-ctl.sh yarn                   # Throw / put away desktop yarn ball
./catcursor-ctl.sh meow 0.85              # Trigger speech bubble & voice
./catcursor-ctl.sh debug                  # Inspect live KWin effect counters
```

---

## Architecture & Performance

See [PERFORMANCE.md](PERFORMANCE.md) for CPU/GPU optimization details, memory budgets, adaptive FPS (`60/30/15 Hz`), fullscreen suppression architecture, and profiling guides on both Linux and Windows.

```text
├── crates/catcursor-core/   # Shared Rust FFI simulation core (physics, poses, rigs, powers, yarn)
├── crates/catcursor-studio/ # Cross-platform GPUI Atelier Studio, system tray, audio & Win32 overlay
├── kwin-effect/             # KDE Plasma 6 KWin C++ compositor effect (InputEventSpy, GLSL)
├── shaders/                 # GLSL 330 core / 300 es SDF character, spark particle, dot & tex shaders
├── shared/                  # Shared C ABI header and 2D vector FX renderer (toys, bubbles, yarn)
├── assets/                  # Embedded JSON language packs (5 locales) and WAV sound effects
└── packaging/               # Desktop entry, icons, Arch PKGBUILD, Windows Inno Setup & build scripts
```

---

## Credits & License

- **Original Concept & Upstream Project:** [brocketdesign/cat-cursor](https://github.com/brocketdesign/cat-cursor) — original character designs, procedural animation concepts, language packs, and audio assets.
- **Cross-Platform Linux & Windows Port:** [TKrT0/cat-cursor-custom](https://github.com/TKrT0/cat-cursor-custom) — Rust core (`catcursor-core`), GPUI Atelier Studio (`catcursor-studio`), KWin 6 Wayland plugin (`kwin-effect`), and native Win32/OpenGL overlay.
- Licensed under the **MIT License** — see [LICENSE](LICENSE).
