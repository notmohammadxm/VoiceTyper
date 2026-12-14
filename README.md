# Voice Typer (Rust + Tauri)

A lightweight, cross-platform (Windows & Linux) speech-to-text desktop utility with a glassy, spring-animated floating pill UI.

## Features
- **Glassy Floating Pill UI**: Spring-animated HUD with live 7-bar audio waveform, blur transitions, and clickable Retry on errors.
- **Bilingual Recognition**: Supports Persian (`fa-IR`), English (`en-US`), or Auto-detect.
- **Global Hotkey**: Hold-to-talk (`F8`–`F10`, `Pause`, `Insert`) or Toggle (`ScrollLock`), plus `Esc` to cancel.
- **Smart Clipboard & Direct Typing**: Restores previous clipboard content after `Ctrl+V` or types directly.
- **Cross-Platform Builds**: Automated GitHub Actions workflow producing Windows `.exe` (NSIS) and Linux `.deb` artifacts.
