# OsaMusiz User Manual

Welcome to **OsaMusiz** — a fast, minimalist desktop music player built with Rust & Tauri 2.

---

## 1. Getting Started

- **Install**: Run `OsaMusiz-Setup.exe` (or extract `OsaMusiz-Portable.zip` and run `OsaMusiz.exe`). No Rust or Node.js installation is required.
- **Import Local Music**: Click **Import Folder** in the bottom-left of the sidebar (or in **Settings → Local Music Library**) and choose your music folder.
  - Supported formats: **MP3, FLAC, WAV, OGG, AAC / M4A**.
  - OsaMusiz automatically reads metadata and embedded album artwork without modifying your original audio files.
  - A background file watcher automatically detects newly added or deleted files without rescanning your entire library on startup.

---

## 2. Navigation

- **Home (My Wave)**: Hero quick-play section, *Listening Right Now*, *Jump Back In*, *Most Saved*, *Recently Added*, and *Your Playlists*.
- **Search**: Unified search across your Local Library and SoundCloud, with recent searches, availability badges (`Playable`, `Preview`, `Unavailable`), and paginated loading.
- **Library**: Browse by *All Music*, *Local Music*, *Albums*, *Artists*, *Playlists*, *Favorites*, and *Recently Played*.
- **Sidebar Collapse**: Click the collapse icon beside the OsaMusiz logo to switch between expanded (`226px`) and compact icon (`68px`) mode. Your preference is saved automatically.

---

## 3. Player Controls, EQ, Lyrics & Visualizer

- **Bottom Player**: Play/Pause, Previous, Next, Shuffle, Repeat (Off / All / One), Seek bar, Volume slider, and Favorite toggle.
- **Queue**: Click the Queue icon to inspect, jump to, or remove queued tracks.
- **Equalizer & Visualizer**:
  - Enable the **10-Band Equalizer** (31 Hz – 16 kHz), select a preset (*Flat*, *Bass Boost*, *Electronic*, *Vocal*, *Acoustic*, *Late Night*), or tune **Bass Boost** (+0 to +12 dB).
  - The **Audio Visualizer** (*Bars*, *Spectrum*, *Waveform*) is **OFF by default** to keep CPU usage near zero. Toggle it on whenever you want visuals.
- **Synced Lyrics**:
  - Place a `.lrc` file with the same filename next to any local audio file (or use embedded lyrics tags).
  - Click any synced lyric line to seek directly to that timestamp, or click the expand button for **Fullscreen Lyrics**.

---

## 4. Floating Mini Player

- Minimizing the main window (or clicking the Mini Player icon in the bottom-right corner) hides the main window and opens the **Floating Mini Player**.
- It stays Always On Top, is draggable anywhere on screen, displays live synced lyrics, and shares the exact same Rust Audio Engine so playback never restarts or stutters.
- Click the expand icon on the Mini Player to restore the main window.
