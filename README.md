<div align="center">

# Voice Typer

### Speak naturally. Type instantly.

[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-0078D4?style=for-the-badge&logo=windows&logoColor=white)](#installation)
[![Built With](https://img.shields.io/badge/Rust-Tauri%20v2-orange?style=for-the-badge&logo=rust&logoColor=white)](#architecture)
[![UI](https://img.shields.io/badge/UI-Glassy%20Spring%20HUD-6366f1?style=for-the-badge)](#features)
[![License](https://img.shields.io/badge/License-Apache%202.0-10b981?style=for-the-badge)](#license)

**A lightweight, cross-platform speech-to-text desktop utility with a glassy, spring-animated floating pill HUD.**

</div>

---

> [!NOTE]
> **Voice Typer v2.0** is a complete ground-up rewrite in **Rust + Tauri v2**, featuring a zero-focus-stealing floating pill UI, live audio waveform, and automated builds for both **Windows (`.exe`)** and **Linux (`.deb`)**.

## ✨ Features

- **Glassy Spring HUD** — A compact, frameless floating pill with `cubic-bezier` spring physics, ambient glow, cross-fade + blur transitions, and a live 7-bar audio waveform.
- **Bilingual Speech Recognition** — Automatic detection between **Persian (`fa-IR`)** and **English (`en-US`)**, or locked to a single language.
- **Global Hotkey Modes** — **Hold-to-talk** (`F8`–`F10`, `Pause`, `Insert`) or **Toggle** (`ScrollLock`), plus `Esc` to cancel mid-recording.
- **Smart Clipboard & Direct Typing** — Automatically restores your previous clipboard after pasting (`Ctrl+V`), or types directly via simulated keyboard input.
- **Resilient Networking** — Built-in **Auto-Retry** on transient timeouts, clickable **Retry** on the error pill, and **HTTP Proxy** support.
- **Privacy & Customization** — Optional **Privacy Mode** (disables history & logs), **Custom API Key**, **Mic Gain**, **Pill Position** (Bottom/Top), and **Accent Themes** (Blue, Emerald, Violet).

---

## 🏗️ Architecture

```mermaid
flowchart LR
    A[Global Hotkey - rdev] --> B[Audio Capture - cpal 16kHz]
    B --> C[Live Waveform - Tauri Events]
    B --> D[Speech API - reqwest + Retry]
    D --> E{Language Check}
    E -->|fa-IR / en-US| F[Smart Paste - arboard + enigo]
    D -->|Error| G[Glassy Pill + Retry]
```

---

## ⌨️ Hotkey Reference

| Key | Mode | Behavior |
| :--- | :--- | :--- |
| `F9` *(default)*, `F8`, `F10` | **Hold-to-talk** | Hold while speaking, release to recognize & type |
| `Pause`, `Insert` | **Hold-to-talk** | Hold while speaking, release to recognize & type |
| `Scroll Lock` | **Toggle** | Press once to start, press again to stop |
| `Esc` | **Cancel** | Immediately aborts recording without sending audio |

---

## 📦 Installation

Download the latest build for your OS from **GitHub Actions Artifacts** or **Releases**:

- **Windows**: Run `Voice Typer_2.0.0_x64-setup.exe`
- **Linux (Debian / Ubuntu)**:
  ```bash
  sudo dpkg -i voice-typer_2.0.0_amd64.deb
  sudo apt-get install -f
  ```

> [!TIP]
> Right-click the **Voice Typer** icon in the system tray and select **Settings...** to customize your hotkey, language, theme, proxy, or microphone gain.

---

<details>
<summary><b>🛠️ Build from Source (Developers)</b></summary>

### Prerequisites
- **Rust** (`stable`)
- **Tauri CLI**: `cargo install tauri-cli --locked`
- **Linux only**: `libwebkit2gtk-4.1-dev`, `libasound2-dev`, `libxdo-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

### Build Commands
```bash
# Windows (.exe NSIS installer)
cargo tauri build --bundles nsis

# Linux (.deb package)
cargo tauri build --bundles deb
```

</details>

---

## 📄 License

Licensed under the [Apache-2.0 License](LICENSE).
