# EnigmaSuite V2 🚀

**Modern, fast, cross-platform Enigma2 receiver suite written in Rust.**

Supports all Enigma2-based satellite and cable set-top boxes (VU+, Dreambox, Gigablue, Octagon, Zgemma running OpenATV, VTi, OpenPLi, PurE2, etc.).

---

## What's New in v2.0.1

### 🎬 Smart Recordings & Storage Manager
EnigmaSuite now features an integrated, high-performance recordings manager:
- **Virtual Series Folders & Timeline:** Automatically groups episodes into series folders or displays them in a chronological timeline view.
- **Watched & Unwatched Tracking:** Visual color-coded badges to easily spot new vs. watched recordings.
- **Smart Duplicate Selection:** Detects and selects duplicate episodes within series folders for easy clean-up.
- **Multi-Selection & Batch Delete:** Checkbox selection, "Select All", and "Select Watched" buttons for quick storage management.
- **Direct Playback:** Stream recordings directly to VLC / media player over your local network.

### ⚡ EnigmaMenu – Menu Bar & System Tray Companion
EnigmaSuite includes **EnigmaMenu** (`enigma_tray`), a lightweight companion app residing directly in the macOS Menu Bar and Windows Taskbar / System Tray:
- **Instant Channel Zapping & VLC Streaming:** Zap bouquets and stream live TV directly with VLC/mpv with a single click.
- **Quick Remote Control:** Geometric arrow D-Pad (`▲`, `◀`, `OK`, `▶`, `▼`) with dedicated color keys and instant standby/wakeup toggles.
- **Bi-directional Power Control:** Put receiver into standby or wake it up from either EnigmaMenu or EnigmaSuite.
- **Integrated Background Mode:** Auto-starts with EnigmaSuite and remains conveniently in the menu bar when the main window is closed (configurable in Settings).
- **Responsive Layout:** Polished layout and toolbar adapted cleanly for varying window widths and resolutions.

---

## Core Features

- 🎛️ **Box Manager:** Manage multiple Enigma2 receivers with automatic online status detection, hardware info, and tuner details.
- 📺 **Channels & EPG:** Browse bouquets, view live electronic program guides, zap channels, and stream directly with VLC/mpv.
- 🎬 **Recordings & Storage:** Series folder grouping, duplicate detection, watched state tracking, and batch deletion.
- 📱 **Virtual Remote Control:** Full responsive remote keypad, on-screen TV screenshots, and volume/power control.
- ⏱️ **Timers & AutoTimers:** Manage scheduled recordings and timers over local network.
- 🎨 **Bootlogo & MVI Creator:** Create and flash custom bootlogos and backdrop images. Supports automatic image-to-MVI conversion via FFmpeg with preset paths for VTi (`/usr/share/vuplus-bootlogo`), OpenATV/PurE2 (`/etc/enigma2`), and OpenPLi/OpenViX (`/usr/share/enigma2`).
- 🔄 **Settings Sync:** Compare and clone channel lists and `/etc/enigma2/settings` between two receivers.
- 💾 **Image Manager & Multiboot:** Slot inspection and full backup flashing.
- 🌐 **Bilingual:** Instant switching between English 🇬🇧 and Finnish 🇫🇮.

---

## Supported Platforms & Downloads

Download the latest version from [GitHub Releases](https://github.com/pietini69/EnigmaSuite/releases/tag/v2.0.1):

### macOS (Universal 2 Binary – Apple Silicon & Intel)
- **EnigmaSuite:** Full receiver manager and studio ([EnigmaSuite-2.0.1-universal.dmg](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaSuite-2.0.1-universal.dmg) or [.zip](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaSuite-2.0.1-macos-universal.zip)).
- **EnigmaMenu:** Lightweight menu bar companion ([EnigmaMenu-2.0.1-universal.dmg](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaMenu-2.0.1-universal.dmg) or [.zip](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaMenu-2.0.1-macos-universal.zip)).
- *Requirement:* macOS 11.0 (Big Sur) or newer. MVI bootlogo creator uses FFmpeg (`brew install ffmpeg`).

### Windows (x64)
- **Standalone Portable Zip:** Includes both `EnigmaSuite.exe` and `EnigmaTray.exe` ([EnigmaSuite-2.0.1-windows-x64.zip](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaSuite-2.0.1-windows-x64.zip)).
- **Microsoft Store MSIX Package:** Dual-application package ([EnigmaSuite-2.0.1.msix](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaSuite-2.0.1.msix)) registering both EnigmaSuite and EnigmaMenu, bundled with `ffmpeg.exe`.

### Linux (x64)
- **Standalone Tarball:** [EnigmaSuite-2.0.1-linux-x64.tar.gz](https://github.com/pietini69/EnigmaSuite/releases/download/v2.0.1/EnigmaSuite-2.0.1-linux-x64.tar.gz) with both `enigma_suite` and `enigma_tray` (compatible with glibc 2.17+ on Ubuntu, Debian, Fedora, Arch).

---

## Building from Source

Ensure you have Rust 1.80+ installed:

```bash
cargo build --release --bin enigma_suite --bin enigma_tray
```

### Packaging All Platforms

```bash
./scripts/build_all_platforms.sh
```

---

## Author

Developed by **Niko Pietinen**.
