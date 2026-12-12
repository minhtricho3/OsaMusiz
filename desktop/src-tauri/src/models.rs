use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SourceType {
    Local,
    SoundCloud,
    YouTube,
}

impl SourceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceType::Local => "local",
            SourceType::SoundCloud => "soundcloud",
            SourceType::YouTube => "youtube",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "soundcloud" => SourceType::SoundCloud,
            "youtube" => SourceType::YouTube,
            _ => SourceType::Local,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum TrackAvailability {
    Playable,
    Preview,
    Blocked,
}

impl TrackAvailability {
    pub fn as_str(&self) -> &'static str {
        match self {
            TrackAvailability::Playable => "PLAYABLE",
            TrackAvailability::Preview => "PREVIEW",
            TrackAvailability::Blocked => "BLOCKED",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "PREVIEW" => TrackAvailability::Preview,
            "BLOCKED" => TrackAvailability::Blocked,
            _ => TrackAvailability::Playable,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub source_type: SourceType,
    pub source_id: String,
    pub file_path: Option<String>,
    pub artwork_path: Option<String>,
    pub artwork_url: Option<String>,
    pub genre: Option<String>,
    pub permalink_url: Option<String>,
    pub availability: TrackAvailability,
    pub is_favorite: bool,
    pub play_count: u64,
    pub added_at: i64,
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub artwork_url: Option<String>,
    pub track_count: u64,
    pub source_type: SourceType,
    pub permalink_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artwork_path: Option<String>,
    pub artwork_url: Option<String>,
    pub track_count: u64,
    pub total_duration_ms: u64,
    pub source_type: SourceType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub artwork_path: Option<String>,
    pub artwork_url: Option<String>,
    pub track_count: u64,
    pub source_type: SourceType,
    pub permalink_url: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaginatedTracks {
    pub items: Vec<Track>,
    pub next_href: Option<String>,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResults {
    pub tracks: PaginatedTracks,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PlaybackSource {
    LocalFile(String),
    HttpStream {
        url: String,
        headers: Vec<(String, String)>,
        is_preview: bool,
    },
    WidgetOnly {
        permalink_url: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    One,
    All,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackStatus {
    Stopped,
    Loading,
    Playing,
    Paused,
    Buffering,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackStateSnapshot {
    pub current_track: Option<Track>,
    pub current_source: Option<String>,
    pub playback_status: PlaybackStatus,
    pub current_position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub queue: Vec<Track>,
    pub queue_index: Option<usize>,
    pub buffering_state: f32,
    pub crossfade_secs: f32,
    pub eq_enabled: bool,
    pub eq_bands: [f32; 10],
    pub bass_boost: f32,
    pub visualizer_enabled: bool,
    pub error_message: Option<String>,
}

impl Default for PlaybackStateSnapshot {
    fn default() -> Self {
        Self {
            current_track: None,
            current_source: None,
            playback_status: PlaybackStatus::Stopped,
            current_position_ms: 0,
            duration_ms: 0,
            volume: 0.8,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            queue: Vec::new(),
            queue_index: None,
            buffering_state: 0.0,
            crossfade_secs: 0.0,
            eq_enabled: false,
            eq_bands: [0.0; 10],
            bass_boost: 0.0,
            visualizer_enabled: false,
            error_message: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsData {
    pub track_id: String,
    pub synced: Vec<LyricLine>,
    pub plain: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchedFolder {
    pub id: i64,
    pub path: String,
    pub track_count: u64,
    pub last_scanned_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub language: String,
    pub theme: String,
    pub launch_on_startup: bool,
    pub minimize_to_mini: bool,
    pub crossfade_secs: f32,
    pub gapless: bool,
    pub output_device: Option<String>,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_bands: [f32; 10],
    pub bass_boost: f32,
    pub audio_quality: String,
    pub server_url: String,
    pub enable_online_music: bool,
    pub soundcloud_client_id: String,
    #[serde(default)]
    pub youtube_api_key: String,
    pub hardware_acceleration: bool,
    pub artwork_cache_limit_mb: u64,
    pub visualizer_enabled: bool,
    pub visualizer_mode: String,
    pub background_behavior: String,
    pub sidebar_collapsed: bool,
    #[serde(default = "default_true_bool")]
    pub discord_rpc_enabled: bool,
}

fn default_true_bool() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "en".to_string(),
            theme: "dark".to_string(),
            launch_on_startup: false,
            minimize_to_mini: true,
            crossfade_secs: 0.0,
            gapless: true,
            output_device: None,
            eq_enabled: false,
            eq_preset: "Flat".to_string(),
            eq_bands: [0.0; 10],
            bass_boost: 0.0,
            audio_quality: "high".to_string(),
            server_url: "http://ofsg1.stacloudnodes.eu.cc:45555".to_string(),
            enable_online_music: true,
            soundcloud_client_id: String::new(),
            youtube_api_key: String::new(),
            hardware_acceleration: true,
            artwork_cache_limit_mb: 128,
            visualizer_enabled: false,
            visualizer_mode: "bars".to_string(),
            background_behavior: "mini_player".to_string(),
            sidebar_collapsed: false,
            discord_rpc_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundCloudAuthStatus {
    pub connected: bool,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub expires_at: Option<i64>,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeData {
    pub listening_now: Vec<Track>,
    pub jump_back_in: Vec<Track>,
    pub most_saved: Vec<Track>,
    pub recently_added: Vec<Track>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub folder: String,
    pub added: u64,
    pub updated: u64,
    pub removed: u64,
    pub total_in_library: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerUser {
    pub id: String,
    pub username: String,
    pub email: String,
    pub created_at: i64,
    #[serde(default)]
    pub totp_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    pub online: bool,
    pub server_url: String,
    pub youtube_configured: bool,
    pub soundcloud_configured: bool,
    pub google_auth_configured: bool,
    pub user: Option<ServerUser>,
}
