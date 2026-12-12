export type SourceType = "local" | "soundcloud" | "youtube";
export type TrackAvailability = "PLAYABLE" | "PREVIEW" | "BLOCKED";
export type RepeatMode = "off" | "one" | "all";
export type PlaybackStatus =
  | "stopped"
  | "loading"
  | "playing"
  | "paused"
  | "buffering"
  | "error";

export interface Track {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration_ms: number;
  source_type: SourceType;
  source_id: string;
  file_path: string | null;
  artwork_path: string | null;
  artwork_url: string | null;
  genre: string | null;
  permalink_url: string | null;
  availability: TrackAvailability;
  is_favorite: boolean;
  play_count: number;
  added_at: number;
  last_played_at: number | null;
}

export interface Artist {
  id: string;
  name: string;
  artwork_url: string | null;
  track_count: number;
  source_type: SourceType;
  permalink_url: string | null;
}

export interface Album {
  id: string;
  title: string;
  artist: string;
  artwork_path: string | null;
  artwork_url: string | null;
  track_count: number;
  total_duration_ms: number;
  source_type: SourceType;
}

export interface Playlist {
  id: string;
  name: string;
  description: string | null;
  artwork_path: string | null;
  artwork_url: string | null;
  track_count: number;
  source_type: SourceType;
  permalink_url: string | null;
  created_at: number;
}

export interface PaginatedTracks {
  items: Track[];
  next_href: string | null;
  total: number | null;
}

export interface SearchResults {
  tracks: PaginatedTracks;
  artists: Artist[];
  playlists: Playlist[];
}

export interface PlaybackStateSnapshot {
  current_track: Track | null;
  current_source: string | null;
  playback_status: PlaybackStatus;
  current_position_ms: number;
  duration_ms: number;
  volume: number;
  shuffle: boolean;
  repeat_mode: RepeatMode;
  queue: Track[];
  queue_index: number | null;
  buffering_state: number;
  crossfade_secs: number;
  eq_enabled: boolean;
  eq_bands: number[];
  bass_boost: number;
  visualizer_enabled: boolean;
  error_message: string | null;
}

export interface LyricLine {
  time_ms: number;
  text: string;
}

export interface LyricsData {
  track_id: string;
  synced: LyricLine[];
  plain: string | null;
  source: string;
}

export interface WatchedFolder {
  id: number;
  path: string;
  track_count: number;
  last_scanned_at: number | null;
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
}

export interface AppSettings {
  language: string;
  theme: string;
  launch_on_startup: boolean;
  minimize_to_mini: boolean;
  crossfade_secs: number;
  gapless: boolean;
  output_device: string | null;
  eq_enabled: boolean;
  eq_preset: string;
  eq_bands: number[];
  bass_boost: number;
  audio_quality: string;
  server_url: string;
  enable_online_music: boolean;
  soundcloud_client_id: string;
  youtube_api_key: string;
  hardware_acceleration: boolean;
  artwork_cache_limit_mb: number;
  visualizer_enabled: boolean;
  visualizer_mode: string;
  background_behavior: string;
  sidebar_collapsed: boolean;
  discord_rpc_enabled?: boolean;
}

export interface SoundCloudAuthStatus {
  connected: boolean;
  username: string | null;
  avatar_url: string | null;
  expires_at: number | null;
  mode: string;
}

export interface HomeData {
  listening_now: Track[];
  jump_back_in: Track[];
  most_saved: Track[];
  recently_added: Track[];
  playlists: Playlist[];
}

export interface ScanResult {
  folder: string;
  added: number;
  updated: number;
  removed: number;
  total_in_library: number;
}

export interface ServerUser {
  id: string;
  username: string;
  email: string;
  created_at: number;
  totp_enabled?: boolean;
}

export interface ServerStatus {
  online: boolean;
  server_url: string;
  youtube_configured: boolean;
  soundcloud_configured: boolean;
  google_auth_configured: boolean;
  user: ServerUser | null;
}

export type NavRoute =
  | "home"
  | "search"
  | "library"
  | "favorites"
  | "recent"
  | "playlists"
  | "settings";
