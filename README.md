<div align="center">

<img src="docs/assets/banner.png" width="100%" alt="Cat Cursor Custom" />

<br />

### 🐾 Native Cross-Platform Animated Cursor Companion

**An ultra-lightweight, GPU-accelerated animal & superhero cursor companion built in Rust for Linux (Hyprland / wlroots & KDE Plasma 6) and Windows 10 / 11.**

<br />

[![Latest Release](https://img.shields.io/github/v/release/TKrT0/cat-cursor-custom?style=for-the-badge&logo=github&color=C23A54&label=Latest%20Release)](https://github.com/TKrT0/cat-cursor-custom/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/TKrT0/cat-cursor-custom/total?style=for-the-badge&logo=download&color=2E8B57&label=Downloads)](https://github.com/TKrT0/cat-cursor-custom/releases)
[![CI Build](https://img.shields.io/github/actions/workflow/status/TKrT0/cat-cursor-custom/build.yml?style=for-the-badge&logo=githubactions&logoColor=white&label=CI%20Build)](https://github.com/TKrT0/cat-cursor-custom/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-E5B437?style=for-the-badge&logo=opensourceinitiative&logoColor=111)](LICENSE)

<br />

![Hyprland / wlroots](https://img.shields.io/badge/Linux-Hyprland%20%2F%20wlroots-3AA8FF?style=flat-square&logo=wayland&logoColor=white)
![KDE Plasma 6](https://img.shields.io/badge/Linux-KDE%20Plasma%206%20Wayland-1D99F3?style=flat-square&logo=kde&logoColor=white)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6?style=flat-square&logo=windows&logoColor=white)
![macOS Scaffold](https://img.shields.io/badge/macOS-Core%20Ready-555555?style=flat-square&logo=apple&logoColor=white)
![Rust 2024](https://img.shields.io/badge/Core-Rust%202024-DEA584?style=flat-square&logo=rust&logoColor=111)
![GPUI](https://img.shields.io/badge/Studio-GPUI%200.2-2E8B57?style=flat-square)
![Shaders](https://img.shields.io/badge/Shaders-GLSL%20%2B%20WGSL-8A2BE2?style=flat-square)
![Companions](https://img.shields.io/badge/Pets-21%20Built--in%20%2B%206%20Heroes-FF6B81?style=flat-square)

<br />

[📥 **Download**](#-download--quick-start) · [✨ **Showcase**](#-visual-showcase) · [⚡ **Highlights**](#-highlights--platform-support) · [🎨 **Features**](#-features) · [🐧 **Linux**](#-linux--kde-plasma-6-wayland) · [🪟 **Windows**](#-windows-10--11-x64) · [⌨️ **Shortcuts**](#️-shortcuts--cli-control) · [🏗️ **Architecture**](#️-architecture--performance) · [❓ **FAQ**](#-faq--common-issues)

<br />

<img src="docs/assets/studio-dark-hero.png" width="880" alt="Cat Cursor Atelier Studio — Obsidian Dark with Voltpaw Superhero" />

<sub><i>Sora Ink Atelier Studio — Obsidian Dark theme, live 60 FPS SDF preview stage, companion-tinted ambient lighting & property inspector.</i></sub>

</div>

---

## 📥 Download & Quick Start

<div align="center">

[![Download for Windows](https://img.shields.io/badge/%E2%AC%87%EF%B8%8F%20Download%20Windows%20Installer-Windows%2010%2F11%20x64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/TKrT0/cat-cursor-custom/releases/latest)
[![All Releases](https://img.shields.io/badge/%F0%9F%93%A6%20All%20Releases%20%26%20Changelogs-GitHub%20Releases-C23A54?style=for-the-badge&logo=github&logoColor=white)](https://github.com/TKrT0/cat-cursor-custom/releases)

</div>

<br />

| Platform | Recommended Method | Quick Command / Link |
| :--- | :--- | :--- |
| 🪟 **Windows 10 / 11 (`x64`)** | Per-user installer (`.exe`) or Portable `.zip` | [**Download Latest Release ↗**](https://github.com/TKrT0/cat-cursor-custom/releases/latest) · [Details](#-windows-10--11-x64) |
| 🐧 **Hyprland / wlroots (Linux)** | Native `wlr-layer-shell` (no Qt/KDE needed) | `./build.sh --wlroots && ./target/release/cat-cursor --background` |
| 🐧 **KDE Plasma 6 (Linux)** | Native KWin 6 compositor effect + Studio | `./build.sh --install && cat-cursor` |
| 📦 **Arch Linux / CachyOS** | Native `PKGBUILD` | `cd packaging/linux && makepkg -si && cat-cursor` |
| 🍎 **macOS** | Core, WGSL shaders & LaunchAgent ready | Native AppKit / Metal overlay planned ([Architecture](docs/ARCHITECTURE.md)) |

> [!TIP]
> **Built-in Update Notifier:** Starting in `v1.1.0`, Cat Cursor automatically checks GitHub Releases for updates and notifies you right in Studio and the system tray (toggleable in Settings).

---

## ✨ Visual Showcase

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/assets/studio-light-classic.png" alt="Warm Light Theme — Marmalade" />
      <br />
      <sub><b>☀️ Light Theme + Sora Ink Accent</b> — Classic Marmalade</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/assets/studio-dark-es.png" alt="Obsidian Dark Theme in Spanish — Emberfox" />
      <br />
      <sub><b>🌍 5 Built-in Languages + Heroes</b> — Emberfox (Español)</sub>
    </td>
  </tr>
</table>

---

## ⚡ Highlights & Platform Support

| Capability | 🐧 Hyprland / wlroots | 🐧 KDE Plasma 6 (Wayland) | 🪟 Windows 10 / 11 (`x64`) |
| :--- | :---: | :---: | :---: |
| **Zero-Alloc Rust Core (`< 20 µs/frame`)** | ✅ `catcursor-core` | ✅ `catcursor-core` | ✅ `catcursor-core` |
| **GPU-Accelerated GPUI Atelier Studio** | ✅ Vulkan / Wayland CSD | ✅ Vulkan / Wayland CSD | ✅ DirectX 11 / Aero Snap |
| **Desktop Renderer** | `zwlr_layer_surface_v1` + EGL/GLES 3.0 | Native KWin 6 GLSL pass | Dynamic WGL GL 3.3 layered overlay |
| **21 Built-in Pets + 6 Superheroes** | ✅ Batched GPU sparks | ✅ Batched GPU sparks | ✅ Batched GPU sparks |
| **Interactive Throwable Yarn Ball** | ✅ Exact multi-monitor topology | ✅ Exact multi-monitor topology | ✅ Exact multi-monitor topology |
| **Adaptive High-Refresh Pacing** | ✅ Up to 240 Hz (`refreshRate`) | ✅ Up to 240 Hz (`screens()`) | ✅ Steady 60 Hz (`1ms` timer) |
| **Multi-Monitor & HiDPI** | ✅ Per-output + Hyprland IPC | ✅ Per-output `RenderViewport` | ✅ Per-Monitor DPI V2 |
| **Fullscreen Game / Video Auto-Hide** | ✅ True fullscreen (`== 2`) | ✅ Per-monitor + `isBlank` | ✅ Per-monitor + D3D / Steam |
| **Global Clicks / Scroll / Typing** | ✅ Passive `evdev` (`input` group) | ✅ Native `CatInputSpy` | ✅ Dedicated `WinHookThread` |
| **Native Tray & Global Toggle** | ✅ SNI + `cat-cursor --toggle` | ✅ SNI + `Ctrl+Alt+Shift+C` | ✅ `Shell_NotifyIconW` + `Ctrl+Alt+Shift+C` |
| **Sound Effects & Auto-Updater** | ✅ PipeWire / PulseAudio | ✅ PipeWire / PulseAudio | ✅ WinMM polyphonic mixer |

### 📊 Approximate Resource Usage

| Platform | Mode | CPU (1 core) | RAM (`VmRSS`) |
| :--- | :--- | :---: | :---: |
| 🐧 **Hyprland (`0.57.2`)** | Background (`--background`) | `~1.7–2.0%` | `~115 MB` |
| 🐧 **Hyprland (`0.57.2`)** | Studio window open | `~16–17.5%` | `~115 MB` |
| 🐧 **KDE Plasma 6** | Background (`--background`) | `~1–2%` | `~30–40 MB` |
| 🪟 **Windows 10 / 11** | Background (`--background`) | `~2–4%` | `~40–60 MB` |
| 🎮 **All platforms** | Fullscreen games / videos | `~0%` | Auto-hidden |

<sub><i>Core simulation benchmark (`CatEngine::step`): <b>~6–18 µs/frame</b> (~0.04–0.11% of 1 CPU core @ 60 FPS). Closing Studio frees all Studio GPU memory.</i></sub>

---

## 🎨 Features

### 🐾 Companions, Superheroes & Atelier Studio
- **21 Built-in Characters:** *Midnight, Marmalade, Tuxedo, Calico, Siamese, Smoke, Fox, Bunny, Bear, Puppy, Santa Paws, Frog*, **Manitas** (chonky raccoon), **Roky** (stoic pet rock), **Mise** (tiny cartoon rat), custom **Emoji / Picture sticker** mode, plus **6 Superheroes** (*Voltpaw, Emberfox, Frostbun, Bouldor, Duskclaw, Novahound*) with GPU-batched particle trails (⚡ lightning, 🔥 fire, ❄️ ice, 🪨 quake, 🌑 shadow, ✨ stardust).
- **Interactive 60 FPS Stage:** Click to paw-tap, right/middle-click for alternate paws, scroll to roll, drag horizontally to rotate, or preview any of the 17 procedural animations live.
- **Deep Customization:** Coat patterns, body/head/ears/tail/fluff/eye/pupil sliders, 2D GPU HSV + HEX color picker, accessories (collar, bow, Santa hat, cape), hero powers, custom PNG/JPEG/emoji stickers, and a **🎲 Surprise Me** generator.
- **Zero-VRAM Background Mode:** Closing the Studio window (`×`, `Esc`, or `Ctrl+W`) exits the GPUI window and releases all Studio GPU memory while keeping the desktop companion, tray, audio, and global shortcut alive.

### 🎮 Respectful Behavior & Gaming Ready
- **🎯 Smart Pointer Mode (Default):** Hides the standard arrow while automatically keeping precision cursors (resize borders, text I-beam, hands, crosshairs) visible and politely shrinking the companion to `62%`.
- **⚡ Zero-Latency Gaming Mode:** Automatically hides the companion, restores the native OS cursor, and (on Windows) completely unhooks low-level input hooks (`WH_MOUSE_LL` / `WH_KEYBOARD_LL`) whenever a fullscreen game or video is active on the current monitor — **0 ms added input latency** in Steam and competitive games.
- **🖥️ Multi-Monitor & L-Shape Friendly:** A fullscreen game or video on Monitor 2 will never hide your companion while you work on Monitor 1, and the throwable yarn ball respects exact multi-monitor boundaries (never escaping into off-screen dead corners).
- **🧶 Playful Desktop Touches:** Throwable desktop yarn ball (grab, fling, bounce across monitors, right-click to put away), idle toys (yarn, wind-up mouse, feather, plush fish), shake-to-purr / dizzy-fall gestures, typing auto-fade (ignoring modifier-only shortcuts), and **5 built-in languages** (`English`, `Español`, `Français`, `日本語`, `简体中文`).

---

## 📦 Installation Guides

### 🪟 Windows 10 / 11 (`x64`)

Download the latest release directly from [**GitHub Releases ↗**](https://github.com/TKrT0/cat-cursor-custom/releases/latest):

| Package | Best For | Notes |
| :--- | :--- | :--- |
| **`CatCursor-Setup-x64-*.exe`** *(Recommended)* | Most users | Zero-UAC per-user install (`%LOCALAPPDATA%\CatCursor`), optional Start with Windows tray autostart, safe cursor-restoring updater & uninstaller. |
| **`CatCursor-Portable-win-x64.zip`** | Portable / USB | Extract anywhere and run `cat-cursor.exe` directly. |

<details>
<summary><b>🛠️ Build from Source on Windows 10 / 11</b></summary>

Requires Rust (`msvc` toolchain), Windows 10/11 SDK (`fxc.exe` for GPUI DirectX shaders), and optionally Inno Setup 6 (`iscc`) for the installer:

```powershell
.\packaging\windows\build-windows.ps1
```

Outputs `CatCursor-Portable-win-x64.zip` and `CatCursor-Setup-x64-*.exe` into `dist\`.

</details>

---

### 🐧 Linux — KDE Plasma 6 (Wayland)

<details>
<summary><b>📋 Install Build Dependencies (Arch, Fedora, Debian/Ubuntu, openSUSE)</b></summary>

#### Arch Linux / CachyOS / EndeavourOS
```bash
sudo pacman -S --needed rust cmake extra-cmake-modules pkgconf \
  kwin libpulse libepoxy vulkan-icd-loader wayland librsvg
```

#### Fedora KDE
```bash
sudo dnf install rust cargo cmake extra-cmake-modules pkgconf-pkg-config \
  kwin-devel pulseaudio-libs-devel libepoxy-devel vulkan-loader \
  wayland-devel librsvg2-tools
```

#### Debian / Ubuntu / Kubuntu (Plasma 6)
```bash
sudo apt install cargo rustc cmake extra-cmake-modules pkg-config \
  kwin-dev libpulse-dev libepoxy-dev libvulkan1 libwayland-dev librsvg2-bin
```

#### openSUSE Tumbleweed
```bash
sudo zypper install rust cargo cmake extra-cmake-modules pkgconf \
  kwin6-devel libpulse-devel libepoxy-devel libvulkan1 wayland-devel rsvg-convert
```

</details>

#### Build & Install from Source
```bash
git clone https://github.com/TKrT0/cat-cursor-custom.git
cd cat-cursor-custom

# Build Rust workspace, run core unit tests, and compile the KWin 6 effect
./build.sh

# Install system-wide (KWin effect + cat-cursor GPUI Studio + icons)
./build.sh --install
```

#### Arch Linux Package (`PKGBUILD`)
```bash
cd packaging/linux
makepkg -si
```

#### Launch & Uninstall
```bash
cat-cursor                    # Open Atelier Studio + activate companion
cat-cursor --background       # Start silently in the system tray
./scripts/linux/uninstall.sh  # Remove system-wide installation
```

> [!NOTE]
> The KWin effect is **not** forced on login unless you enable **Open at login** in Studio. Quitting from the system tray cleanly unloads the effect and restores your native cursor.

---

### 🐧 Linux — Hyprland & wlroots (`wlr-layer-shell`)

Cat Cursor runs natively on Hyprland (and `wlr-layer-shell` compositors) without KDE/KWin or Qt dependencies:

```bash
# Build without KWin/CMake
./build.sh --wlroots

# Run Studio + overlay, or start silently in tray (Waybar / AGS / Quickshell)
./target/release/cat-cursor
./target/release/cat-cursor --background
```

<details>
<summary><b>⚙️ Optional: Global Clicks/Typing (<code>evdev</code>), Cursor Hiding & Hyprland Keybinds</b></summary>

#### 1. Enable global clicks, scroll, drag & typing reactions
Wayland isolates input from click-through overlays. To enable full paw/scroll/typing reactions via passive `evdev`, add your user to the `input` group (re-login required):
```bash
sudo usermod -aG input "$USER"
```

#### 2. Hide the native mouse cursor in `~/.config/hypr/hyprland.conf`
```ini
# Option A: Hide the system cursor completely so only Cat Cursor is visible (Hyprland >= 0.42)
cursor {
    invisible = true
}

# Option B: Keep the cursor while moving, auto-hide after 1s of inactivity
cursor {
    inactive_timeout = 1
    hide_on_key_press = true
}
```

#### 3. Recommended Hyprland keybinds
```ini
# Toggle Cat Cursor on/off
bind = CTRL ALT SHIFT, C, exec, cat-cursor --toggle

# Toggle Cat Cursor + Hyprland native cursor visibility together
bind = CTRL ALT SHIFT, X, exec, cat-cursor --toggle && hyprctl keyword cursor:invisible "$(hyprctl getoption cursor:invisible -j | grep -q '"int": 1' && echo false || echo true)"

# Throw / remove the yarn ball
bind = CTRL ALT SHIFT, Y, exec, cat-cursor --yarn
```

> **Tip:** To restore your native cursor anytime from a terminal, run `hyprctl keyword cursor:invisible false`.

</details>

---

## ⌨️ Shortcuts & CLI Control

| Shortcut / Action | Description |
| :--- | :--- |
| **`Ctrl + Alt + Shift + C`** | Global toggle companion On / Off (Linux Wayland & Windows) |
| **`Ctrl + K`** | Open Zed-style Command Palette inside Studio |
| **`Esc` / `Ctrl + W`** | Hide Studio window to system tray (0 VRAM) |
| **Left-click + drag yarn ball** | Grab & fling the desktop yarn ball across monitors |
| **Right-click yarn ball** | Put away the desktop yarn ball |

<details>
<summary><b>🖥️ KDE Plasma 6 CLI Control (<code>catcursor-ctl.sh</code> / D-Bus)</b></summary>

```bash
./scripts/linux/catcursor-ctl.sh toggle                 # Pause / resume companion
./scripts/linux/catcursor-ctl.sh style voltpaw          # Switch character
./scripts/linux/catcursor-ctl.sh pointer smart          # smart | off | on
./scripts/linux/catcursor-ctl.sh windows on             # Toggle window reactions
./scripts/linux/catcursor-ctl.sh yarn                   # Throw / put away desktop yarn ball
./scripts/linux/catcursor-ctl.sh meow 0.85              # Trigger speech bubble & voice
./scripts/linux/catcursor-ctl.sh debug                  # Inspect live KWin effect counters
```

</details>

---

## 🏗️ Architecture & Performance

See [**docs/ARCHITECTURE.md**](docs/ARCHITECTURE.md) for the technical architecture & coordinate map, [**AGENTS.md**](AGENTS.md) for fast contributor/agent invariants, and [**docs/PERFORMANCE.md**](docs/PERFORMANCE.md) for CPU/GPU budgets (`< 20 µs` simulation), adaptive FPS (`15–240 Hz`), zero-latency gaming hooks, and profiling commands on both Linux and Windows.

```text
├── crates/
│   ├── catcursor-core/               # Zero-dep Rust simulation core (safe engine, fx2d, multi-monitor, C ABI)
│   └── catcursor-studio/             # Cross-platform GPUI Studio + unified src/platform/{linux,windows,macos}/
├── platforms/
│   └── linux/kwin-effect/            # KDE Plasma 6 KWin C++ compositor effect (InputEventSpy, GLSL, Cat2D)
├── shaders/
│   ├── *.vert / *.frag               # GLSL 330 core / 300 es SDF character, spark, dot & tex shaders
│   └── wgsl/                         # Portable WGSL shaders (Metal / DX12 / Vulkan via wgpu)
├── assets/                           # Embedded JSON language packs (5 locales) and WAV sound effects
├── packaging/
│   ├── linux/                        # Arch PKGBUILD, desktop entry & SVG icon
│   ├── windows/                      # Inno Setup installer, ICO icon & build-windows.ps1
│   └── macos/                        # Reserved for macOS .app / .dmg packaging
├── scripts/linux/                    # Linux build, uninstall & KWin D-Bus control scripts (root build.sh wraps it)
└── docs/                             # ARCHITECTURE.md, PERFORMANCE.md & Studio screenshots
```

---

## ❓ FAQ & Common Issues

<details>
<summary><b>The companion disappears in fullscreen games or videos</b></summary>

Intentional for fullscreen games and videos (`0%` GPU / `0 ms` input lag). On Hyprland, maximized windows (`fullscreen == 1`) keep the pet visible; only true fullscreen (`fullscreen == 2`) hides it.

</details>

<details>
<summary><b>Native cursor stuck invisible in Hyprland</b></summary>

Run `hyprctl keyword cursor:invisible false` from any terminal.

</details>

<details>
<summary><b>Clicks, scroll, or typing don't trigger on Hyprland</b></summary>

Add your user to the `input` group (`sudo usermod -aG input "$USER"`) and log back in.

</details>

<details>
<summary><b>Tray icon doesn't appear on Hyprland</b></summary>

Requires a StatusNotifierItem bar (Waybar `tray`, AGS, or Quickshell). You can always control it via `cat-cursor`, `cat-cursor --toggle`, or `cat-cursor --yarn`.

</details>

<details>
<summary><b>Build fails with <code>unable to find library -lxkbcommon-x11</code> (Debian/Ubuntu)</b></summary>

Install `sudo apt install libxkbcommon-dev libxkbcommon-x11-dev`.

</details>

---

## ❤️ Credits, Collaborators & License

> [!NOTE]
> **Origin & Attribution**
> This project is an independent cross-platform native port inspired by [**brocketdesign/cat-cursor**](https://github.com/brocketdesign/cat-cursor). The original character roster, procedural animation concepts, multi-language packs, and sound assets originate from upstream `brocketdesign/cat-cursor`; the Rust simulation engine (`catcursor-core`), KWin 6 Wayland compositor plugin (`kwin-effect`), Hyprland / wlroots `wlr-layer-shell` EGL backend, native Win32/OpenGL 3.3 Core layered overlay & hardware Mini-Cat cursor, GLSL/WGSL SDF & particle shaders, and GPUI Atelier Studio (`catcursor-studio`) were built natively for Linux and Windows.

- **Upstream Inspiration & Assets:** [brocketdesign/cat-cursor](https://github.com/brocketdesign/cat-cursor)
- **Linux KDE Plasma 6 & Windows 10/11 Port:** [TKrT0/cat-cursor-custom](https://github.com/TKrT0/cat-cursor-custom)
- **Collaborators:** Community contributors (wlroots / Hyprland backend, Manitas, Roky, Mise, live WebGL2 previewer)
- Licensed under the **MIT License** — see [LICENSE](LICENSE).
