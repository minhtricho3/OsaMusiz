# OsaMusiz — Performance Architecture & Benchmark Report

## 1. Performance Optimizations Implemented

OsaMusiz is engineered specifically to run smoothly on modest Windows hardware (including **Intel Core i5-4460 / 4 GB RAM** systems):

### CPU Optimizations
- **Zero-Polling Idle Audio Worker**: The dedicated Rust audio thread (`osamusiz-audio-engine`) blocks on `crossbeam_channel::Receiver::recv()` when stopped or paused — consuming **0% CPU** when idle.
- **No UI-Thread Decoding or Metadata Parsing**: All Symphonia audio decoding, 10-band biquad EQ filtering, and `lofty` folder scanning run off the UI thread (`std::thread` / `tokio::task::spawn_blocking`).
- **Visualizer Default OFF**: Audio spectrum/waveform calculation and Canvas rendering are completely bypassed when `visualizer_enabled == false`.
- **Incremental File Watcher**: Uses OS-native `notify::RecommendedWatcher` to detect newly added/removed local files without rescanning the library on every launch.
- **Throttled Position Events**: Emits `playback-position` at 250 ms intervals **only while actively playing**.

### RAM Optimizations
- **Bounded Audio Ring Buffers**:
  - Local/Decoded PCM ring buffer capped at ~2.5 seconds of stereo float audio (~880 KB max).
  - HTTP Streaming (`StreamingHttpSource`) capped at **512 KB** bounded chunk buffer — tracks are never loaded completely into RAM.
- **Single Active Decoder**: Switching tracks explicitly drops the previous Symphonia decoder, `cpal::Stream`, and HTTP cancellation token before opening the next source.
- **Bounded Artwork Cache**: Extracted embedded album artwork is deduplicated by SHA-256 hash on disk with automatic LRU eviction at the user-configured limit (default 128 MB), and rendered with `loading="lazy" decoding="async"`.
- **SQLite WAL Mode + Bounded Page Cache**: Configured with `PRAGMA journal_mode = WAL; PRAGMA cache_size = -4000;` (~4 MB SQLite cache cap).
- **Minimal Frontend Bundle**: Measured production Vite build output:
  - `dist/assets/main-*.js`: **81.52 kB** (`17.16 kB` gzip)
  - `dist/assets/mini-*.js`: **3.18 kB** (`1.25 kB` gzip)
  - `dist/assets/index-*.js` (React + Zustand + Tauri API): **235.43 kB** (`73.80 kB` gzip)
  - `dist/assets/index-*.css`: **38.46 kB** (`7.25 kB` gzip)

### UI Render Optimizations
- Fine-grained Zustand selectors isolate `positionMs` updates to the `ProgressBar` sub-component so the Sidebar, Track Lists, and Home Page do not re-render during playback.
- Minimized CSS blur usage (ambient hero glow uses static radial gradients without heavy live backdrop filters on scrolling lists).

---

## 2. Measured Runtime Benchmarks

> **Status: Pending local Release build (blocked by disk space on `C:`).**
>
> During the Rust compilation step on this machine (`C:` drive had `0.85 GB` free before compilation and hit `os error 112: There is not enough space on the disk`), the Release binary (`OsaMusiz.exe`) could not finish linking. Per strict engineering standards, **no benchmark figures are fabricated**.

Once at least **2.5 GB** of free disk space is available on `C:` (or via the included GitHub Actions `windows-latest` workflow), build and record actual measurements with:

```powershell
# 1. Build Release (tuned for 4GB RAM)
cd desktop
$env:CARGO_BUILD_JOBS="2"
npx tauri build --bundles nsis

# 2. Measure RAM & CPU of OsaMusiz.exe
Get-Process osamusiz | Select-Object ProcessName, @{N='WorkingSetMB';E={[math]::Round($_.WorkingSet64/1MB,1)}}, CPU
```

| Metric | Measured Value | Notes |
| --- | --- | --- |
| Frontend Bundle (Main JS, gzip) | **17.16 kB** | Measured (`vite build`) |
| Frontend Bundle (Mini Player JS, gzip) | **1.25 kB** | Measured (`vite build`) |
| Frontend Bundle (CSS, gzip) | **7.25 kB** | Measured (`vite build`) |
| RAM Idle | *Pending release build* | Requires >= 2.5 GB free on `C:` |
| RAM Playback | *Pending release build* | Requires >= 2.5 GB free on `C:` |
| CPU Idle | *Pending release build* | Requires >= 2.5 GB free on `C:` |
| CPU Playback | *Pending release build* | Requires >= 2.5 GB free on `C:` |
| Mini Player Overhead | *Pending release build* | Requires >= 2.5 GB free on `C:` |
| Startup Time | *Pending release build* | Requires >= 2.5 GB free on `C:` |
