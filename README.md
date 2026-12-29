# Cat Cursor for KDE Plasma 6 (Wayland)

An animated animal & superhero cursor companion built natively for **KDE Plasma 6 / KWin (Wayland)**, powered by a **Rust** physics and animation core, a **KWin 6 OpenGL/GLSL** compositor effect, and a modern **Qt Quick 6** frameless CSD Studio app.

> **Origin & Attribution**
> This project is an independent native Linux / KDE Plasma 6 port inspired by [**brocketdesign/cat-cursor**](https://github.com/brocketdesign/cat-cursor) (originally created for macOS and Windows). The character designs, procedural rig/animation concepts, multi-language strings, and sound effects originate from the upstream `brocketdesign/cat-cursor` project; the Rust simulation engine (`catcursor-core`), KWin 6 compositor plugin (`kwin-effect`), GLSL shaders, and Qt Quick 6 Studio (`app`) were built natively for Linux and KDE Plasma 6.

---

## Features

### Full Mouse, Pointer & Window Behavior
- **Smart Pointer Mode (Default):** Hides only the standard arrow and busy spinner while automatically revealing native system cursors for **window resize borders/corners, text I-beam, pointing hands, move/grab handles, drag-and-drop, crosshairs, zoom, and forbidden states** — smoothly shrinking the companion out of the way (`62%`) so precision work is never obstructed.
- **Window Lifecycle & Chrome Awareness:**
  - **Maximize / Restore:** Stretches excitedly when maximizing a window and perks up when restoring.
  - **Minimize / Unminimize:** Neatly sits/tucks down when minimizing a window and wakes when unminimizing.
  - **Interactive Window Move & Resize:** Pulls with both paws (`Drag`) while moving a window and shrinks politely out of the way while resizing or hovering over window titlebars (Minimize / Maximize / Close buttons).
  - **App Launch Feedback:** Listens to KWin startup notifications (`startupAdded` / `startupRemoved`) and plays the spinning loading animation while applications open.
  - **Respectful Auto-Suppression:** Automatically hides both the companion and guide dot when fullscreen games or video players hide the cursor (`isBlank`), while the screen is locked, or when KDE Color Picker is active.
- **Complete Input Coverage:** Left, right, middle, and side/extra mouse buttons; drag; vertical & horizontal scroll (respecting natural/inverted scroll); touchpad pinch/swipe gestures; touchscreens; and graphics tablet/stylus hover, tip press, and barrel buttons. Pure modifier keys (`Ctrl`, `Alt`, `Shift`, `Meta`) are ignored for hide-while-typing so keyboard+mouse shortcuts work uninterrupted.

### Characters, Shaders & Interactive Studio
- **18 Built-in Characters:** Midnight, Marmalade, Tuxedo, Calico, Siamese, Smoke, Fox, Bunny, Bear, Puppy, Santa Paws, Emoji/Picture sticker mode, plus **6 Superheroes** (*Voltpaw, Emberfox, Frostbun, Bouldor, Duskclaw, Novahound*) with GPU-batched particle powers (lightning, fire, ice, quake, shadow, stardust).
- **Custom Style Studio (Qt Quick 6 Frameless CSD):**
  - Integrated custom client-side titlebar (native Wayland drag-to-move, double-click maximize, 8-edge resize, and custom window controls).
  - Obsidian Dark & Warm Light themes with Crimson Yarn and Gold accents.
  - Live 60 FPS OpenGL character preview stage — click to paw-tap, scroll to roll, drag horizontally to rotate, or test any animation.
  - Full customization of coat patterns, colors, proportions, accessories, hero powers, custom emojis, or PNG/JPEG stickers, plus a **Surprise Me** generator.
- **Playful Touches & Audio:** Throwable interactive desktop yarn ball, idle toys (yarn, wind-up mouse, feather, plush fish), gentle/hard shake reactions (purr / dizzy fall), PipeWire/PulseAudio sound effects, and volume-change speech bubbles.
- **KDE Integration:** Native `KStatusNotifierItem` system tray, global Wayland shortcut (`Ctrl+Alt+Shift+C` via `KGlobalAccel`), D-Bus API (`org.kde.kwin.CatCursor`), and 5 languages (`English`, `Español`, `Français`, `日本語`, `简体中文`).

---

## Requirements

- **Desktop Environment:** KDE Plasma 6 with KWin (Wayland, OpenGL compositing)
- **Build Tools:** Rust (`cargo`), CMake ≥ 3.24, C++23 compiler (GCC/Clang), `extra-cmake-modules`, `pkg-config`
- **Libraries:** KWin 6 development headers, Qt 6 (`Base`, `Declarative/Quick`, `Svg`), KDE Frameworks 6 (`Config`, `CoreAddons`, `WindowSystem`, `GlobalAccel`, `StatusNotifierItem`), `libepoxy`, `libpulse` (PulseAudio / PipeWire-Pulse)

### Installing Dependencies

#### Arch Linux / CachyOS / EndeavourOS
```bash
sudo pacman -S --needed rust cmake extra-cmake-modules pkgconf \
  kwin qt6-base qt6-declarative qt6-svg \
  kglobalaccel kstatusnotifieritem libpulse libepoxy librsvg
```

#### Fedora KDE
```bash
sudo dnf install rust cargo cmake extra-cmake-modules pkgconf-pkg-config \
  kwin-devel qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg-devel \
  kf6-kconfig-devel kf6-kcoreaddons-devel kf6-kwindowsystem-devel \
  kf6-kglobalaccel-devel kf6-kstatusnotifieritem-devel \
  pulseaudio-libs-devel libepoxy-devel librsvg2-tools
```

#### Debian / Ubuntu / Kubuntu (Plasma 6)
```bash
sudo apt install cargo rustc cmake extra-cmake-modules pkg-config \
  kwin-dev qt6-base-dev qt6-declarative-dev libqt6svg6-dev \
  libkf6config-dev libkf6coreaddons-dev libkf6windowsystem-dev \
  libkf6globalaccel-dev libkf6statusnotifieritem-dev \
  libpulse-dev libepoxy-dev librsvg2-bin
```

#### openSUSE Tumbleweed
```bash
sudo zypper install rust cargo cmake extra-cmake-modules pkgconf \
  kwin6-devel qt6-base-devel qt6-declarative-devel qt6-svg-devel \
  kf6-kconfig-devel kf6-kcoreaddons-devel kf6-kwindowsystem-devel \
  kf6-kglobalaccel-devel kf6-kstatusnotifieritem-devel \
  libpulse-devel libepoxy-devel rsvg-convert
```

---

## Build & Install

```bash
git clone https://github.com/TKrT0/cat-cursor-kde.git
cd cat-cursor-kde

# Build and run Rust unit tests
./build.sh

# Build and install system-wide (KWin effect + cat-cursor app + desktop icon)
./build.sh --install
```

After installation, launch **Cat Cursor** from your application menu or terminal:
```bash
cat-cursor
```

> The KWin effect is **not** enabled by default on login. Opening `cat-cursor` loads and activates it, and quitting from the system tray cleanly unloads the effect and restores your standard cursor.

### Arch Linux Package (`PKGBUILD`)
```bash
cd packaging
makepkg -si
```

### Windows 10 / 11 (Native Win32 Overlay + GPUI Studio + Installer)
Cat Cursor shares the same Rust core (`catcursor-core`), Atelier GPUI Studio, GLSL SDF shaders, sounds, and language packs natively on Windows 10/11 (with automatic import of custom styles & community language packs from upstream `brocketdesign/cat-cursor`):

```powershell
# Build release binary, Portable ZIP, and Inno Setup installer (CatCursor-Setup-x64-*.exe)
.\packaging\windows\build-windows.ps1
```

Or trigger the **Build & Package (Linux + Windows)** workflow in GitHub Actions (`.github/workflows/build.yml`) to download the pre-built `CatCursor-Setup-x64-*.exe` installer and `CatCursor-Portable-win-x64.zip`.

### Uninstall
```bash
./uninstall.sh
```

---

## CLI & D-Bus Control

You can control the live KWin effect directly via `./catcursor-ctl.sh` or `qdbus6`:

```bash
./catcursor-ctl.sh toggle                 # Pause / resume companion
./catcursor-ctl.sh style voltpaw          # Switch character
./catcursor-ctl.sh pointer smart          # smart | off | on
./catcursor-ctl.sh windows on             # Toggle window reactions
./catcursor-ctl.sh yarn                   # Throw / put away desktop yarn ball
./catcursor-ctl.sh meow 0.85              # Trigger speech bubble & voice
./catcursor-ctl.sh debug                  # Inspect live KWin effect counters
```

Global Wayland shortcut: **`Ctrl + Alt + Shift + C`** (configurable in KDE System Settings → Shortcuts).

---

## Architecture

For a detailed breakdown of CPU/GPU optimizations, memory budgets, adaptive FPS, fullscreen game suppression, and profiling commands on both Linux and Windows, see [PERFORMANCE.md](PERFORMANCE.md).

```text
├── crates/catcursor-core/   # Rust FFI simulation engine (spring physics, poses, rigs, powers, yarn)
├── kwin-effect/             # KWin 6 C++ compositor plugin (InputEventSpy, window hooks, OpenGL/GLSL)
├── app/                     # Qt Quick 6 frameless CSD Studio app, tray icon, PipeWire/Pulse audio
├── shaders/                 # GLSL 330 core / 300 es SDF character, particle spark, dot & texture shaders
├── shared/                  # Shared C ABI header and 2D vector FX renderer (toys, bubbles, stickers, yarn)
├── assets/                  # Localized JSON language packs and WAV sound effects
└── packaging/               # Desktop entry, SVG app icon, and Arch Linux PKGBUILD
```

---

## Credits & License

- **Original Concept & Upstream Project:** [brocketdesign/cat-cursor](https://github.com/brocketdesign/cat-cursor) — original macOS/Windows application, character roster, procedural animation design, language packs, and sound assets.
- **KDE Plasma 6 / Wayland Port:** Rust core (`catcursor-core`), KWin 6 OpenGL/GLSL compositor plugin, full KWin mouse/cursor/window integration, and Qt Quick 6 CSD Studio.
- Licensed under the **MIT License** — see [LICENSE](LICENSE).
