pub mod eq;
pub mod stream;

use crate::audio::eq::Equalizer;
use crate::audio::stream::StreamingHttpSource;
use crate::models::{
    AudioDeviceInfo, PlaybackSource, PlaybackStateSnapshot, PlaybackStatus, RepeatMode, Track,
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{bounded, Receiver, Sender};
use parking_lot::{Mutex, RwLock};
use rand::Rng;
use std::collections::VecDeque;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;
use tauri::{AppHandle, Emitter};

/// Bounded PCM ring buffer shared between the single decode loop and the cpal audio callback.
struct PcmBuffer {
    samples: VecDeque<f32>,
    max_samples: usize,
    eof: bool,
}

impl PcmBuffer {
    fn new(sample_rate: u32, channels: u16) -> Self {
        // ~2.5 seconds of buffered audio to keep RAM tiny while preventing underruns
        let max_samples = (sample_rate as usize) * (channels as usize) * 5 / 2;
        Self {
            samples: VecDeque::with_capacity(max_samples.min(262_144)),
            max_samples: max_samples.max(16_384),
            eof: false,
        }
    }
}

enum EngineCmd {
    LoadAndPlay {
        track: Track,
        source: PlaybackSource,
        start_position_ms: u64,
    },
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(f32),
    SetEq {
        enabled: bool,
        bands: [f32; 10],
        bass_boost: f32,
    },
    SetCrossfade(f32),
    SetVisualizer(bool),
    SetOutputDevice(Option<String>),
}

struct SharedState {
    snapshot: PlaybackStateSnapshot,
    output_device: Option<String>,
    history_indices: Vec<usize>,
}

pub struct AudioEngine {
    cmd_tx: Sender<EngineCmd>,
    state: Arc<RwLock<SharedState>>,
    app_handle: Arc<RwLock<Option<AppHandle>>>,
    position_ms: Arc<AtomicU64>,
    duration_ms: Arc<AtomicU64>,
    is_playing: Arc<AtomicBool>,
    visualizer_enabled: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    on_track_ended: Arc<RwLock<Option<Box<dyn Fn() + Send + Sync>>>>,
}

impl AudioEngine {
    pub fn new() -> Arc<Self> {
        let (cmd_tx, cmd_rx) = bounded::<EngineCmd>(64);
        let state = Arc::new(RwLock::new(SharedState {
            snapshot: PlaybackStateSnapshot::default(),
            output_device: None,
            history_indices: Vec::new(),
        }));
        let app_handle = Arc::new(RwLock::new(None));
        let position_ms = Arc::new(AtomicU64::new(0));
        let duration_ms = Arc::new(AtomicU64::new(0));
        let is_playing = Arc::new(AtomicBool::new(false));
        let visualizer_enabled = Arc::new(AtomicBool::new(false));
        let generation = Arc::new(AtomicU64::new(0));
        let on_track_ended: Arc<RwLock<Option<Box<dyn Fn() + Send + Sync>>>> =
            Arc::new(RwLock::new(None));

        let engine = Arc::new(Self {
            cmd_tx,
            state: Arc::clone(&state),
            app_handle: Arc::clone(&app_handle),
            position_ms: Arc::clone(&position_ms),
            duration_ms: Arc::clone(&duration_ms),
            is_playing: Arc::clone(&is_playing),
            visualizer_enabled: Arc::clone(&visualizer_enabled),
            generation: Arc::clone(&generation),
            on_track_ended: Arc::clone(&on_track_ended),
        });

        let state_bg = Arc::clone(&state);
        let app_bg = Arc::clone(&app_handle);
        let pos_bg = Arc::clone(&position_ms);
        let dur_bg = Arc::clone(&duration_ms);
        let playing_bg = Arc::clone(&is_playing);
        let vis_bg = Arc::clone(&visualizer_enabled);
        let gen_bg = Arc::clone(&generation);
        let ended_bg = Arc::clone(&on_track_ended);

        std::thread::Builder::new()
            .name("osamusiz-audio-engine".to_string())
            .spawn(move || {
                audio_worker_loop(
                    cmd_rx,
                    state_bg,
                    app_bg,
                    pos_bg,
                    dur_bg,
                    playing_bg,
                    vis_bg,
                    gen_bg,
                    ended_bg,
                );
            })
            .expect("Failed to spawn audio engine thread");

        engine
    }

    pub fn attach_app(&self, app: AppHandle) {
        *self.app_handle.write() = Some(app);
    }

    pub fn set_on_track_ended<F: Fn() + Send + Sync + 'static>(&self, cb: F) {
        *self.on_track_ended.write() = Some(Box::new(cb));
    }

    pub fn emit_state(&self) {
        let snap = self.snapshot();
        if let Some(ref app) = *self.app_handle.read() {
            let _ = app.emit("playback-state", &snap);
        }
    }

    pub fn snapshot(&self) -> PlaybackStateSnapshot {
        let mut snap = self.state.read().snapshot.clone();
        snap.current_position_ms = self.position_ms.load(Ordering::Relaxed);
        let dur = self.duration_ms.load(Ordering::Relaxed);
        if dur > 0 {
            snap.duration_ms = dur;
        }
        snap
    }

    pub fn set_queue(&self, queue: Vec<Track>, start_index: Option<usize>) {
        let mut st = self.state.write();
        st.snapshot.queue = queue;
        st.snapshot.queue_index = start_index;
        st.history_indices.clear();
        drop(st);
        self.emit_state();
    }

    pub fn add_to_queue(&self, track: Track) {
        let mut st = self.state.write();
        st.snapshot.queue.push(track);
        drop(st);
        self.emit_state();
    }

    pub fn remove_from_queue(&self, index: usize) {
        let mut st = self.state.write();
        if index < st.snapshot.queue.len() {
            st.snapshot.queue.remove(index);
            if let Some(cur) = st.snapshot.queue_index {
                if index < cur {
                    st.snapshot.queue_index = Some(cur - 1);
                } else if index == cur {
                    if st.snapshot.queue.is_empty() {
                        st.snapshot.queue_index = None;
                    } else {
                        st.snapshot.queue_index = Some(cur.min(st.snapshot.queue.len() - 1));
                    }
                }
            }
        }
        drop(st);
        self.emit_state();
    }

    pub fn clear_queue(&self) {
        let mut st = self.state.write();
        st.snapshot.queue.clear();
        st.snapshot.queue_index = None;
        st.history_indices.clear();
        drop(st);
        self.emit_state();
    }

    pub fn play_source(&self, track: Track, source: PlaybackSource, start_position_ms: u64) {
        {
            let mut st = self.state.write();
            st.snapshot.current_track = Some(track.clone());
            st.snapshot.current_source = Some(track.source_type.as_str().to_string());
            st.snapshot.playback_status = PlaybackStatus::Loading;
            st.snapshot.duration_ms = track.duration_ms;
            st.snapshot.current_position_ms = start_position_ms;
            st.snapshot.error_message = None;
            st.snapshot.buffering_state = 0.0;
        }
        self.position_ms.store(start_position_ms, Ordering::Relaxed);
        self.duration_ms.store(track.duration_ms, Ordering::Relaxed);
        self.emit_state();

        let _ = self.cmd_tx.send(EngineCmd::LoadAndPlay {
            track,
            source,
            start_position_ms,
        });
    }

    pub fn pause(&self) {
        let _ = self.cmd_tx.send(EngineCmd::Pause);
    }

    pub fn resume(&self) {
        let _ = self.cmd_tx.send(EngineCmd::Resume);
    }

    pub fn toggle_play_pause(&self) {
        let status = self.state.read().snapshot.playback_status;
        match status {
            PlaybackStatus::Playing => self.pause(),
            PlaybackStatus::Paused => self.resume(),
            _ => {}
        }
    }

    pub fn stop(&self) {
        let _ = self.cmd_tx.send(EngineCmd::Stop);
    }

    pub fn seek(&self, position_ms: u64) {
        self.position_ms.store(position_ms, Ordering::Relaxed);
        let _ = self.cmd_tx.send(EngineCmd::Seek(position_ms));
    }

    pub fn set_volume(&self, volume: f32) {
        let v = volume.clamp(0.0, 1.0);
        self.state.write().snapshot.volume = v;
        let _ = self.cmd_tx.send(EngineCmd::SetVolume(v));
        self.emit_state();
    }

    pub fn set_shuffle(&self, shuffle: bool) {
        self.state.write().snapshot.shuffle = shuffle;
        self.emit_state();
    }

    pub fn set_repeat_mode(&self, mode: RepeatMode) {
        self.state.write().snapshot.repeat_mode = mode;
        self.emit_state();
    }

    pub fn set_crossfade(&self, secs: f32) {
        let s = secs.clamp(0.0, 12.0);
        self.state.write().snapshot.crossfade_secs = s;
        let _ = self.cmd_tx.send(EngineCmd::SetCrossfade(s));
        self.emit_state();
    }

    pub fn set_eq(&self, enabled: bool, bands: [f32; 10], bass_boost: f32) {
        {
            let mut st = self.state.write();
            st.snapshot.eq_enabled = enabled;
            st.snapshot.eq_bands = bands;
            st.snapshot.bass_boost = bass_boost;
        }
        let _ = self.cmd_tx.send(EngineCmd::SetEq {
            enabled,
            bands,
            bass_boost,
        });
        self.emit_state();
    }

    pub fn set_visualizer(&self, enabled: bool) {
        self.visualizer_enabled.store(enabled, Ordering::Relaxed);
        self.state.write().snapshot.visualizer_enabled = enabled;
        let _ = self.cmd_tx.send(EngineCmd::SetVisualizer(enabled));
        self.emit_state();
    }

    pub fn set_output_device(&self, name: Option<String>) {
        self.state.write().output_device = name.clone();
        let _ = self.cmd_tx.send(EngineCmd::SetOutputDevice(name));
    }

    pub fn next_track_candidate(&self, user_triggered: bool) -> Option<(usize, Track)> {
        let mut st = self.state.write();
        let len = st.snapshot.queue.len();
        if len == 0 {
            return None;
        }
        let current = st.snapshot.queue_index.unwrap_or(0);

        if !user_triggered && st.snapshot.repeat_mode == RepeatMode::One {
            return st.snapshot.queue.get(current).cloned().map(|t| (current, t));
        }

        if st.snapshot.shuffle && len > 1 {
            st.history_indices.push(current);
            let mut rng = rand::thread_rng();
            let mut next = rng.gen_range(0..len);
            if next == current {
                next = (current + 1) % len;
            }
            st.snapshot.queue_index = Some(next);
            return st.snapshot.queue.get(next).cloned().map(|t| (next, t));
        }

        if current + 1 < len {
            st.history_indices.push(current);
            let next = current + 1;
            st.snapshot.queue_index = Some(next);
            return st.snapshot.queue.get(next).cloned().map(|t| (next, t));
        }

        if st.snapshot.repeat_mode == RepeatMode::All {
            st.history_indices.push(current);
            st.snapshot.queue_index = Some(0);
            return st.snapshot.queue.first().cloned().map(|t| (0, t));
        }

        None
    }

    pub fn previous_track_candidate(&self) -> Option<(usize, Track)> {
        let mut st = self.state.write();
        let len = st.snapshot.queue.len();
        if len == 0 {
            return None;
        }
        if let Some(prev) = st.history_indices.pop() {
            if prev < len {
                st.snapshot.queue_index = Some(prev);
                return st.snapshot.queue.get(prev).cloned().map(|t| (prev, t));
            }
        }
        let current = st.snapshot.queue_index.unwrap_or(0);
        let prev = if current > 0 { current - 1 } else { len - 1 };
        st.snapshot.queue_index = Some(prev);
        st.snapshot.queue.get(prev).cloned().map(|t| (prev, t))
    }

    pub fn set_error(&self, msg: String) {
        {
            let mut st = self.state.write();
            st.snapshot.playback_status = PlaybackStatus::Error;
            st.snapshot.error_message = Some(msg);
        }
        self.is_playing.store(false, Ordering::Relaxed);
        self.emit_state();
    }

    pub fn list_output_devices() -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.name().ok());
        let mut devices = Vec::new();
        if let Ok(iter) = host.output_devices() {
            for dev in iter {
                if let Ok(name) = dev.name() {
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    devices.push(AudioDeviceInfo { name, is_default });
                }
            }
        }
        devices
    }
}

struct ActivePlayback {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    _channels: u16,
    time_base: Option<symphonia::core::units::TimeBase>,
    pcm_buf: Arc<Mutex<PcmBuffer>>,
    _stream: cpal::Stream,
    cancel_http: Arc<AtomicBool>,
    samples_played: Arc<AtomicU64>,
    seek_offset_ms: u64,
    finished_emitted: bool,
}

fn emit_state_from_worker(
    app_handle: &Arc<RwLock<Option<AppHandle>>>,
    state: &Arc<RwLock<SharedState>>,
    position_ms: &Arc<AtomicU64>,
    duration_ms: &Arc<AtomicU64>,
) {
    let mut snap = state.read().snapshot.clone();
    snap.current_position_ms = position_ms.load(Ordering::Relaxed);
    let dur = duration_ms.load(Ordering::Relaxed);
    if dur > 0 {
        snap.duration_ms = dur;
    }
    if let Some(ref app) = *app_handle.read() {
        let _ = app.emit("playback-state", &snap);
    }
}

#[allow(clippy::too_many_arguments)]
fn audio_worker_loop(
    cmd_rx: Receiver<EngineCmd>,
    state: Arc<RwLock<SharedState>>,
    app_handle: Arc<RwLock<Option<AppHandle>>>,
    position_ms: Arc<AtomicU64>,
    duration_ms: Arc<AtomicU64>,
    is_playing: Arc<AtomicBool>,
    visualizer_enabled: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    on_track_ended: Arc<RwLock<Option<Box<dyn Fn() + Send + Sync>>>>,
) {
    let mut active: Option<ActivePlayback> = None;
    let volume_bits = Arc::new(AtomicU32::new(0.8_f32.to_bits()));
    let paused_flag = Arc::new(AtomicBool::new(false));
    let eq_shared = Arc::new(Mutex::new(Equalizer::new(44100.0)));
    let vis_bins = Arc::new(Mutex::new([0.0_f32; 32]));
    let mut output_device_name: Option<String> = None;
    let mut crossfade_secs: f32 = 0.0;
    let fade_gain = Arc::new(AtomicU32::new(1.0_f32.to_bits()));
    let mut last_pos_emit = Instant::now();
    let mut last_vis_emit = Instant::now();

    loop {
        // When idle (no active track or paused), block on cmd_rx -> 0% CPU!
        let cmd_opt = if active.is_none() || paused_flag.load(Ordering::Relaxed) {
            match cmd_rx.recv() {
                Ok(c) => Some(c),
                Err(_) => break,
            }
        } else {
            match cmd_rx.try_recv() {
                Ok(c) => Some(c),
                Err(_) => None,
            }
        };

        if let Some(cmd) = cmd_opt {
            match cmd {
                EngineCmd::LoadAndPlay {
                    track,
                    source,
                    start_position_ms,
                } => {
                    // Cleanly drop any existing decoder & audio stream first (prevents duplicate audio & leaks)
                    if let Some(old) = active.take() {
                        old.cancel_http.store(true, Ordering::Relaxed);
                        drop(old);
                    }
                    generation.fetch_add(1, Ordering::Relaxed);
                    paused_flag.store(false, Ordering::Relaxed);

                    match open_playback(
                        &track,
                        source,
                        start_position_ms,
                        output_device_name.as_deref(),
                        Arc::clone(&volume_bits),
                        Arc::clone(&paused_flag),
                        Arc::clone(&eq_shared),
                        Arc::clone(&visualizer_enabled),
                        Arc::clone(&vis_bins),
                        Arc::clone(&fade_gain),
                    ) {
                        Ok(pb) => {
                            if pb.sample_rate > 0 {
                                let st = state.read();
                                eq_shared.lock().configure(
                                    pb.sample_rate as f32,
                                    st.snapshot.eq_enabled,
                                    st.snapshot.eq_bands,
                                    st.snapshot.bass_boost,
                                );
                            }
                            if crossfade_secs > 0.1 {
                                fade_gain.store(0.05_f32.to_bits(), Ordering::Relaxed);
                            } else {
                                fade_gain.store(1.0_f32.to_bits(), Ordering::Relaxed);
                            }
                            let dur = pb
                                .time_base
                                .and_then(|_| None)
                                .unwrap_or(track.duration_ms);
                            if dur > 0 {
                                duration_ms.store(dur, Ordering::Relaxed);
                            }
                            position_ms.store(start_position_ms, Ordering::Relaxed);
                            is_playing.store(true, Ordering::Relaxed);
                            {
                                let mut st = state.write();
                                st.snapshot.playback_status = PlaybackStatus::Playing;
                                st.snapshot.buffering_state = 1.0;
                                st.snapshot.error_message = None;
                            }
                            active = Some(pb);
                            emit_state_from_worker(&app_handle, &state, &position_ms, &duration_ms);
                        }
                        Err(err) => {
                            is_playing.store(false, Ordering::Relaxed);
                            {
                                let mut st = state.write();
                                st.snapshot.playback_status = PlaybackStatus::Error;
                                st.snapshot.error_message = Some(err);
                            }
                            emit_state_from_worker(&app_handle, &state, &position_ms, &duration_ms);
                        }
                    }
                }
                EngineCmd::Pause => {
                    paused_flag.store(true, Ordering::Relaxed);
                    is_playing.store(false, Ordering::Relaxed);
                    if active.is_some() {
                        state.write().snapshot.playback_status = PlaybackStatus::Paused;
                        emit_state_from_worker(&app_handle, &state, &position_ms, &duration_ms);
                    }
                }
                EngineCmd::Resume => {
                    if active.is_some() {
                        paused_flag.store(false, Ordering::Relaxed);
                        is_playing.store(true, Ordering::Relaxed);
                        state.write().snapshot.playback_status = PlaybackStatus::Playing;
                        emit_state_from_worker(&app_handle, &state, &position_ms, &duration_ms);
                    }
                }
                EngineCmd::Stop => {
                    if let Some(old) = active.take() {
                        old.cancel_http.store(true, Ordering::Relaxed);
                        drop(old);
                    }
                    paused_flag.store(false, Ordering::Relaxed);
                    is_playing.store(false, Ordering::Relaxed);
                    position_ms.store(0, Ordering::Relaxed);
                    state.write().snapshot.playback_status = PlaybackStatus::Stopped;
                    emit_state_from_worker(&app_handle, &state, &position_ms, &duration_ms);
                }
                EngineCmd::Seek(target_ms) => {
                    if let Some(ref mut pb) = active {
                        let secs = target_ms / 1000;
                        let frac = (target_ms % 1000) as f64 / 1000.0;
                        if pb
                            .format
                            .seek(
                                SeekMode::Coarse,
                                SeekTo::Time {
                                    time: Time::new(secs, frac),
                                    track_id: Some(pb.track_id),
                                },
                            )
                            .is_ok()
                        {
                            pb.decoder.reset();
                            let mut buf = pb.pcm_buf.lock();
                            buf.samples.clear();
                            buf.eof = false;
                            drop(buf);
                            pb.samples_played.store(0, Ordering::Relaxed);
                            pb.seek_offset_ms = target_ms;
                            position_ms.store(target_ms, Ordering::Relaxed);
                            if let Some(ref app) = *app_handle.read() {
                                let _ = app.emit("playback-position", target_ms);
                            }
                        }
                    }
                }
                EngineCmd::SetVolume(v) => {
                    volume_bits.store(v.to_bits(), Ordering::Relaxed);
                }
                EngineCmd::SetEq {
                    enabled,
                    bands,
                    bass_boost,
                } => {
                    let sr = active.as_ref().map(|a| a.sample_rate as f32).unwrap_or(44100.0);
                    eq_shared.lock().configure(sr, enabled, bands, bass_boost);
                }
                EngineCmd::SetCrossfade(secs) => {
                    crossfade_secs = secs;
                }
                EngineCmd::SetVisualizer(en) => {
                    visualizer_enabled.store(en, Ordering::Relaxed);
                }
                EngineCmd::SetOutputDevice(name) => {
                    output_device_name = name;
                }
            }
            continue;
        }

        // Decode loop step when playing
        let mut track_finished = false;
        if let Some(ref mut pb) = active {
            // Update crossfade fade-in smoothly
            if crossfade_secs > 0.1 {
                let g = f32::from_bits(fade_gain.load(Ordering::Relaxed));
                if g < 1.0 {
                    let next_g = (g + 0.04).min(1.0);
                    fade_gain.store(next_g.to_bits(), Ordering::Relaxed);
                }
            }

            let (buf_len, buf_max, is_eof) = {
                let guard = pb.pcm_buf.lock();
                (guard.samples.len(), guard.max_samples, guard.eof)
            };

            if !is_eof && buf_len < buf_max / 2 {
                // Decode a few packets to keep buffer topped up
                for _ in 0..4 {
                    match pb.format.next_packet() {
                        Ok(packet) => {
                            if packet.track_id() != pb.track_id {
                                continue;
                            }
                            match pb.decoder.decode(&packet) {
                                Ok(decoded) => {
                                    let spec = *decoded.spec();
                                    let mut sample_buf =
                                        SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                                    sample_buf.copy_interleaved_ref(decoded);
                                    let samples = sample_buf.samples();
                                    let mut guard = pb.pcm_buf.lock();
                                    if spec.channels.count() == 1 {
                                        for &s in samples {
                                            guard.samples.push_back(s);
                                            guard.samples.push_back(s);
                                        }
                                    } else {
                                        guard.samples.extend(samples.iter().copied());
                                    }
                                    if guard.samples.len() >= guard.max_samples {
                                        break;
                                    }
                                }
                                Err(SymphoniaError::DecodeError(_)) => continue,
                                Err(_) => {
                                    pb.pcm_buf.lock().eof = true;
                                    break;
                                }
                            }
                        }
                        Err(SymphoniaError::IoError(ref e))
                            if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                        {
                            pb.pcm_buf.lock().eof = true;
                            break;
                        }
                        Err(_) => {
                            pb.pcm_buf.lock().eof = true;
                            break;
                        }
                    }
                }
            } else {
                // Buffer is healthy; sleep briefly to keep CPU near 0%
                std::thread::sleep(Duration::from_millis(12));
            }

            // Compute current playback position from samples consumed
            let played_frames = pb.samples_played.load(Ordering::Relaxed) / 2;
            let elapsed_ms = if pb.sample_rate > 0 {
                (played_frames * 1000) / pb.sample_rate as u64
            } else {
                0
            };
            let current_ms = pb.seek_offset_ms + elapsed_ms;
            position_ms.store(current_ms, Ordering::Relaxed);

            // Emit position every 250ms while playing
            if last_pos_emit.elapsed() >= Duration::from_millis(250) {
                last_pos_emit = Instant::now();
                if let Some(ref app) = *app_handle.read() {
                    let _ = app.emit("playback-position", current_ms);
                }
            }

            // Emit visualizer frame (~20fps) ONLY if visualizer is explicitly enabled
            if visualizer_enabled.load(Ordering::Relaxed)
                && last_vis_emit.elapsed() >= Duration::from_millis(50)
            {
                last_vis_emit = Instant::now();
                let bins = *vis_bins.lock();
                if let Some(ref app) = *app_handle.read() {
                    let _ = app.emit("visualizer-frame", bins.to_vec());
                }
            }

            // Check natural EOF completion
            let guard = pb.pcm_buf.lock();
            if guard.eof && guard.samples.is_empty() && !pb.finished_emitted {
                pb.finished_emitted = true;
                track_finished = true;
            }
        }

        if track_finished {
            if let Some(old) = active.take() {
                old.cancel_http.store(true, Ordering::Relaxed);
                drop(old);
            }
            is_playing.store(false, Ordering::Relaxed);
            state.write().snapshot.playback_status = PlaybackStatus::Stopped;
            emit_state_from_worker(&app_handle, &state, &position_ms, &duration_ms);
            if let Some(ref cb) = *on_track_ended.read() {
                cb();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn open_playback(
    track: &Track,
    source: PlaybackSource,
    start_position_ms: u64,
    output_device_name: Option<&str>,
    volume_bits: Arc<AtomicU32>,
    paused_flag: Arc<AtomicBool>,
    eq_shared: Arc<Mutex<Equalizer>>,
    visualizer_enabled: Arc<AtomicBool>,
    vis_bins: Arc<Mutex<[f32; 32]>>,
    fade_gain: Arc<AtomicU32>,
) -> Result<ActivePlayback, String> {
    let cancel_http = Arc::new(AtomicBool::new(false));
    let mut hint = Hint::new();

    let mss = match source {
        PlaybackSource::LocalFile(ref path_str) => {
            let path = Path::new(path_str);
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                hint.with_extension(ext);
            }
            let file =
                File::open(path).map_err(|e| format!("Cannot open audio file '{}': {e}", path_str))?;
            MediaSourceStream::new(Box::new(file), Default::default())
        }
        PlaybackSource::HttpStream {
            url,
            headers,
            is_preview: _,
        } => {
            if url.contains(".mp3") || url.contains("mpeg") {
                hint.with_extension("mp3");
            } else if url.contains(".ogg") || url.contains("opus") {
                hint.with_extension("ogg");
            }
            let http_src = StreamingHttpSource::open(url, headers, Arc::clone(&cancel_http))?;
            MediaSourceStream::new(Box::new(http_src), Default::default())
        }
        PlaybackSource::WidgetOnly { permalink_url } => {
            return Err(format!(
                "This track is restricted to SoundCloud Web/Widget playback: {}",
                permalink_url
            ));
        }
    };

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or invalid audio format for '{}': {e}", track.title))?;

    let mut format = probed.format;
    let audio_track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No playable audio track found in stream".to_string())?;

    let track_id = audio_track.id;
    let sample_rate = audio_track.codec_params.sample_rate.unwrap_or(44100);
    let time_base = audio_track.codec_params.time_base;

    let decoder = symphonia::default::get_codecs()
        .make(&audio_track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Audio codec initialization failed: {e}"))?;

    if start_position_ms > 0 {
        let secs = start_position_ms / 1000;
        let frac = (start_position_ms % 1000) as f64 / 1000.0;
        let _ = format.seek(
            SeekMode::Coarse,
            SeekTo::Time {
                time: Time::new(secs, frac),
                track_id: Some(track_id),
            },
        );
    }

    // Initialize cpal output device
    let host = cpal::default_host();
    let device = if let Some(target_name) = output_device_name {
        host.output_devices()
            .ok()
            .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(target_name)))
            .or_else(|| host.default_output_device())
    } else {
        host.default_output_device()
    }
    .ok_or_else(|| "No audio output device available".to_string())?;

    let supported = device
        .supported_output_configs()
        .map_err(|e| format!("Cannot query audio device configs: {e}"))?;

    let mut chosen_config: Option<cpal::StreamConfig> = None;
    for cfg in supported {
        if cfg.channels() >= 2
            && cfg.min_sample_rate().0 <= sample_rate
            && cfg.max_sample_rate().0 >= sample_rate
        {
            chosen_config = Some(cpal::StreamConfig {
                _channels: 2,
                sample_rate: cpal::SampleRate(sample_rate),
                buffer_size: cpal::BufferSize::Default,
            });
            break;
        }
    }

    let config = match chosen_config {
        Some(c) => c,
        None => {
            let def = device
                .default_output_config()
                .map_err(|e| format!("No default audio output config: {e}"))?;
            def.into()
        }
    };

    let out_channels = config.channels as usize;
    let out_sr = config.sample_rate.0;
    let pcm_buf = Arc::new(Mutex::new(PcmBuffer::new(sample_rate, 2)));
    let samples_played = Arc::new(AtomicU64::new(0));

    let pcm_cb = Arc::clone(&pcm_buf);
    let played_cb = Arc::clone(&samples_played);
    let ratio = sample_rate as f64 / out_sr.max(1) as f64;
    let mut frac_pos: f64 = 0.0;
    let mut cur_l: f32 = 0.0;
    let mut cur_r: f32 = 0.0;

    let stream = device
        .build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                if paused_flag.load(Ordering::Relaxed) {
                    for s in data.iter_mut() {
                        *s = 0.0;
                    }
                    return;
                }
                let vol = f32::from_bits(volume_bits.load(Ordering::Relaxed))
                    * f32::from_bits(fade_gain.load(Ordering::Relaxed));
                let mut guard = pcm_cb.lock();
                let mut eq = eq_shared.lock();
                let vis_on = visualizer_enabled.load(Ordering::Relaxed);
                let mut consumed: u64 = 0;

                let frames = data.len() / out_channels.max(1);
                let mut frame_energies = [0.0_f32; 32];

                for f in 0..frames {
                    // Simple linear step resampling if device sample rate differs from track
                    if (ratio - 1.0).abs() < 0.001 {
                        if guard.samples.len() >= 2 {
                            cur_l = guard.samples.pop_front().unwrap_or(0.0);
                            cur_r = guard.samples.pop_front().unwrap_or(0.0);
                            consumed += 2;
                        } else {
                            cur_l = 0.0;
                            cur_r = 0.0;
                        }
                    } else {
                        while frac_pos >= 1.0 {
                            if guard.samples.len() >= 2 {
                                cur_l = guard.samples.pop_front().unwrap_or(0.0);
                                cur_r = guard.samples.pop_front().unwrap_or(0.0);
                                consumed += 2;
                            } else {
                                cur_l = 0.0;
                                cur_r = 0.0;
                            }
                            frac_pos -= 1.0;
                        }
                        frac_pos += ratio;
                    }

                    let (pl, pr) = eq.process_stereo(cur_l, cur_r);
                    let ol = (pl * vol).clamp(-1.0, 1.0);
                    let or = (pr * vol).clamp(-1.0, 1.0);

                    let base = f * out_channels;
                    if out_channels >= 2 {
                        data[base] = ol;
                        data[base + 1] = or;
                        for ch in 2..out_channels {
                            data[base + ch] = 0.0;
                        }
                    } else if out_channels == 1 {
                        data[base] = (ol + or) * 0.5;
                    }

                    if vis_on {
                        let bin = (f * 32) / frames.max(1);
                        let amp = ((ol.abs() + or.abs()) * 0.5).min(1.0);
                        if amp > frame_energies[bin] {
                            frame_energies[bin] = amp;
                        }
                    }
                }
                drop(eq);
                drop(guard);

                if consumed > 0 {
                    played_cb.fetch_add(consumed, Ordering::Relaxed);
                }
                if vis_on {
                    let mut bins = vis_bins.lock();
                    for i in 0..32 {
                        // Smooth decay
                        bins[i] = (bins[i] * 0.65).max(frame_energies[i]);
                    }
                }
            },
            |err| {
                eprintln!("Audio output stream error: {err}");
            },
            None,
        )
        .map_err(|e| format!("Failed to create audio output stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("Failed to start audio stream: {e}"))?;

    Ok(ActivePlayback {
        format,
        decoder,
        track_id,
        sample_rate,
        _channels: 2,
        time_base,
        pcm_buf,
        _stream: stream,
        cancel_http,
        samples_played,
        seek_offset_ms: start_position_ms,
        finished_emitted: false,
    })
}
