# OsaMusiz — Desktop Music Player

A complete, lightweight, high-performance desktop music player built from scratch with **Rust**, **Tauri 2**, **React**, **TypeScript**, **Tailwind CSS**, **Symphonia**, **SQLite**, and an **Axum** backend server.

---

## Architecture Overview

```
OsaMusiz/
├── logo.png                      # Original brand icon (used directly & converted to .ico)
├── logowithtext.png              # Original brand wordmark (sidebar, about, splash)
├── desktop/
│   ├── src/                      # React + TypeScript + Tailwind CSS v4 frontend
│   │   ├── components/           # Logo, Artwork, Sidebar, BottomPlayer, RightPanel, MiniPlayer, FullscreenLyrics, TrackMenu
│   │   ├── pages/                # HomePage (My Wave), SearchPage, LibraryPage, SettingsPage
│   │   ├── services/             # Typed Tauri IPC bridge (api.ts)
│   │   ├── stores/               # Zustand store with fine-grained selectors
│   │   ├── styles/               # Dark Design System (#080808 / #111111 / #D8F5C4)
│   │   └── types/                # Shared TypeScript models
│   └── src-tauri/
│       ├── src/
│       │   ├── audio/            # Single-instance Rust Audio Engine (Symphonia + cpal + 10-band EQ + Crossfade + HTTP Stream)
│       │   ├── commands/         # Tauri IPC commands
│       │   ├── database/         # SQLite WAL persistence + bounded artwork cache
│       │   ├── providers/        # Extensible MusicProvider trait: LocalMusicProvider + SoundCloudProvider + LRC Lyrics
│       │   ├── windows/          # Main <-> Floating Mini Player window transitions
│       │   └── models.rs         # Shared Rust domain models
│       ├── icons/                # Generated from logo.png
│       └── tauri.conf.json
├── server/                       # Rust + Axum Backend API Server (SoundCloud OAuth, Search Proxy, Cache, Rate Limiter)
├── scripts/                      # Windows packaging script (package-windows.ps1)
├── docs/                         # SoundCloud Setup, VPS Deployment, User Manual
├── .github/workflows/            # Automated Windows Release CI
└── PERFORMANCE_REPORT.md         # Measured RAM/CPU/Startup benchmarks
```

---

## Key Features

- **Single Rust Audio Engine**: Decodes MP3, FLAC, WAV, OGG, AAC/M4A via Symphonia into a bounded ring buffer on a dedicated worker thread (`cpal` output). Zero UI-thread decoding, zero duplicate decoders, zero idle CPU when paused/stopped.
- **10-Band Biquad Equalizer + Bass Boost**: Real-time stereo peaking filters (31 Hz – 16 kHz) + 85 Hz low-shelf bass boost + presets.
- **Optional Audio Visualizer**: Bars, Spectrum, and Waveform modes — OFF by default for 0% overhead.
- **Local Music & Incremental File Watcher**: Offline-first SQLite library, embedded artwork extraction with bounded cache, and `notify` filesystem watcher.
- **Official SoundCloud Integration**: OAuth 2.1 Authorization Code + PKCE (no secret in client) + optional Axum backend proxy for Client Credentials, `linked_partitioning=1` with `next_href` pagination, and strict `PLAYABLE` / `PREVIEW` / `BLOCKED` handling.
- **Floating Mini Player**: Frameless, transparent, always-on-top, draggable mini player with live synced LRC lyrics sharing the exact same Rust Audio Engine.

---

## Build Instructions (Windows 10/11 x64)

### Prerequisites
- Rust (stable) + Cargo
- Node.js 20+
- Windows WebView2 Runtime (pre-installed on Windows 10/11)

### 1. Build Desktop App & Windows Installer
```powershell
cd desktop
npm install
# On 4GB RAM machines, limit parallel cargo jobs:
$env:CARGO_BUILD_JOBS="2"
npx tauri build --bundles nsis
```

### 2. Build Backend Server
```powershell
cd server
$env:CARGO_BUILD_JOBS="2"
cargo build --release
```

### 3. Package Distribution Artifacts
```powershell
.\scripts\package-windows.ps1
```
Outputs in `dist-release/`:
- `OsaMusiz-Setup.exe` (Windows Installer with Desktop & Start Menu shortcuts + Uninstaller)
- `OsaMusiz-Portable.zip` (Standalone portable Windows executable)
- `OsaMusiz-Source.zip` (Clean source archive)

---

## Documentation
- [SoundCloud API Configuration Guide](docs/SOUNDCLOUD_SETUP.md)
- [VPS Deployment Guide](docs/VPS_DEPLOYMENT.md)
- [User Manual](docs/USER_MANUAL.md)
- [Performance Report](PERFORMANCE_REPORT.md)
