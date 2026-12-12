import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  Album,
  AppSettings,
  Artist,
  AudioDeviceInfo,
  HomeData,
  LyricsData,
  PaginatedTracks,
  PlaybackStateSnapshot,
  Playlist,
  RepeatMode,
  ScanResult,
  SearchResults,
  ServerStatus,
  ServerUser,
  SoundCloudAuthStatus,
  Track,
  WatchedFolder,
} from "@/types";

export function resolveArtworkSrc(
  artworkPath: string | null | undefined,
  artworkUrl: string | null | undefined
): string | null {
  if (artworkPath) {
    return convertFileSrc(artworkPath);
  }
  if (artworkUrl) {
    return artworkUrl;
  }
  return null;
}

export function formatDuration(ms: number): string {
  if (!ms || ms < 0) return "0:00";
  const totalSeconds = Math.floor(ms / 1000);
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

export const api = {
  // Playback
  getPlaybackState: () => invoke<PlaybackStateSnapshot>("get_playback_state"),
  playTrack: (track: Track, queue?: Track[]) =>
    invoke<void>("play_track", { track, queue: queue ?? null }),
  playQueueIndex: (index: number) => invoke<void>("play_queue_index", { index }),
  pause: () => invoke<void>("pause_playback"),
  resume: () => invoke<void>("resume_playback"),
  togglePlayPause: () => invoke<void>("toggle_play_pause"),
  stop: () => invoke<void>("stop_playback"),
  seek: (positionMs: number) =>
    invoke<void>("seek_playback", { positionMs: Math.floor(positionMs) }),
  next: () => invoke<void>("next_track"),
  previous: () => invoke<void>("previous_track"),
  setVolume: (volume: number) => invoke<void>("set_volume", { volume }),
  setShuffle: (shuffle: boolean) => invoke<void>("set_shuffle", { shuffle }),
  setRepeatMode: (mode: RepeatMode) => invoke<void>("set_repeat_mode", { mode }),
  addToQueue: (track: Track) => invoke<void>("add_to_queue", { track }),
  removeFromQueue: (index: number) => invoke<void>("remove_from_queue", { index }),
  clearQueue: () => invoke<void>("clear_queue"),
  setCrossfade: (secs: number) => invoke<void>("set_crossfade", { secs }),
  setEq: (enabled: boolean, bands: number[], bassBoost: number) =>
    invoke<void>("set_eq", { enabled, bands, bassBoost }),
  setVisualizer: (enabled: boolean) => invoke<void>("set_visualizer", { enabled }),
  listAudioDevices: () => invoke<AudioDeviceInfo[]>("list_audio_devices"),
  setOutputDevice: (name: string | null) => invoke<void>("set_output_device", { name }),

  // Library & Home
  getHomeData: () => invoke<HomeData>("get_home_data"),
  getTracks: (sourceFilter?: string | null, limit = 200, offset = 0) =>
    invoke<Track[]>("get_tracks", {
      sourceFilter: sourceFilter ?? null,
      limit,
      offset,
    }),
  getAlbums: () => invoke<Album[]>("get_albums"),
  getArtists: () => invoke<Artist[]>("get_artists"),
  getFavorites: () => invoke<Track[]>("get_favorites"),
  toggleFavorite: (track: Track) => invoke<boolean>("toggle_favorite", { track }),
  getRecentlyPlayed: (limit = 50) => invoke<Track[]>("get_recently_played", { limit }),
  pickAndImportFolder: async (): Promise<ScanResult | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select Music Folder to Import",
    });
    if (!selected || typeof selected !== "string") return null;
    return invoke<ScanResult>("import_folder", { folderPath: selected });
  },
  importFolder: (folderPath: string) =>
    invoke<ScanResult>("import_folder", { folderPath }),
  rescanAllFolders: () => invoke<ScanResult[]>("rescan_all_folders"),
  getWatchedFolders: () => invoke<WatchedFolder[]>("get_watched_folders"),
  removeWatchedFolder: (path: string) =>
    invoke<void>("remove_watched_folder", { path }),

  // Playlists
  getPlaylists: () => invoke<Playlist[]>("get_playlists"),
  createPlaylist: (name: string, description?: string) =>
    invoke<Playlist>("create_playlist", { name, description: description ?? null }),
  deletePlaylist: (id: string) => invoke<void>("delete_playlist", { id }),
  getPlaylistTracks: (playlistId: string) =>
    invoke<Track[]>("get_playlist_tracks", { playlistId }),
  addTrackToPlaylist: (playlistId: string, track: Track) =>
    invoke<void>("add_track_to_playlist", { playlistId, track }),
  removeTrackFromPlaylist: (playlistId: string, trackId: string) =>
    invoke<void>("remove_track_from_playlist", { playlistId, trackId }),

  // Search
  searchMusic: (query: string, limit = 20) =>
    invoke<SearchResults>("search_music", { query, limit }),
  searchSoundCloudNext: (nextHref: string, query?: string) =>
    invoke<PaginatedTracks>("search_soundcloud_next", {
      nextHref,
      query: query ?? null,
    }),
  getRecentSearches: () => invoke<string[]>("get_recent_searches"),
  clearRecentSearches: () => invoke<void>("clear_recent_searches"),

  // Lyrics
  getTrackLyrics: (track: Track) => invoke<LyricsData | null>("get_track_lyrics", { track }),

  // SoundCloud & Server
  getSoundCloudAuthStatus: () =>
    invoke<SoundCloudAuthStatus>("get_soundcloud_auth_status"),
  startSoundCloudLogin: async () => {
    const url = await invoke<string>("start_soundcloud_login");
    await openUrl(url);
    return url;
  },
  disconnectSoundCloud: () => invoke<void>("disconnect_soundcloud"),
  testServerConnection: () =>
    invoke<Record<string, unknown>>("test_server_connection"),
  getServerStatus: () => invoke<ServerStatus>("get_server_status"),
  serverRegister: (username: string, email: string, password: string) =>
    invoke<ServerUser>("server_register", { username, email, password }),
  serverLogin: (identifier: string, password: string, totpCode?: string) =>
    invoke<ServerUser>("server_login", {
      identifier,
      password,
      totpCode: totpCode ?? null,
    }),
  serverLogout: () => invoke<void>("server_logout"),
  serverChangeUsername: (newUsername: string) =>
    invoke<ServerUser>("server_change_username", { newUsername }),
  serverChangePassword: (currentPassword: string, newPassword: string) =>
    invoke<void>("server_change_password", { currentPassword, newPassword }),
  serverRequestEmailChange: (newEmail: string, password: string) =>
    invoke<string>("server_request_email_change", { newEmail, password }),
  serverConfirmEmailChange: (code: string) =>
    invoke<ServerUser>("server_confirm_email_change", { code }),
  serverSetup2fa: () => invoke<[string, string]>("server_setup_2fa"),
  serverEnable2fa: (code: string) =>
    invoke<ServerUser>("server_enable_2fa", { code }),
  serverDisable2fa: (code: string) =>
    invoke<ServerUser>("server_disable_2fa", { code }),
  serverStartGoogleLogin: async (): Promise<string> => {
    const [url, stateId] = await invoke<[string, string]>("server_start_google_login");
    await openUrl(url);
    return stateId;
  },
  serverPollGoogleLogin: (stateId: string) =>
    invoke<ServerUser | null>("server_poll_google_login", { stateId }),
  serverSyncPush: () => invoke<number>("server_sync_push"),
  serverSyncPull: () => invoke<number>("server_sync_pull"),
  openExternalUrl: (url: string) => openUrl(url),

  // Settings & Cache
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<void>("save_settings", { settings }),
  updateDiscordPresence: (payload: {
    title: string | null;
    artist: string | null;
    artworkUrl: string | null;
    isPlaying: boolean;
    positionMs: number;
    durationMs: number;
  }) => invoke<void>("update_discord_presence", payload),
  clearArtworkCache: () => invoke<number>("clear_artwork_cache"),
  getCacheStats: () =>
    invoke<{ cache_bytes: number; total_tracks: number; db_path: string }>(
      "get_cache_stats"
    ),

  // Windows
  enterMiniPlayer: () => invoke<void>("enter_mini_player"),
  exitMiniPlayer: () => invoke<void>("exit_mini_player"),
};
