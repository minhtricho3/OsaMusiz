use crate::audio::AudioEngine;
use crate::database::Database;
use crate::discord::DiscordRpc;
use crate::models::{
    Album, AppSettings, Artist, AudioDeviceInfo, HomeData, LyricsData, PaginatedTracks,
    PlaybackSource, PlaybackStateSnapshot, Playlist, RepeatMode, ScanResult, SearchResults,
    ServerStatus, ServerUser, SoundCloudAuthStatus, SourceType, Track, WatchedFolder,
};
use crate::providers::local::LocalMusicProvider;
use crate::providers::lyrics::load_track_lyrics;
use crate::providers::soundcloud::SoundCloudProvider;
use crate::providers::youtube::YouTubeMusicProvider;
use crate::providers::MusicProvider;
use crate::windows;
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub audio: Arc<AudioEngine>,
    pub local_provider: Arc<LocalMusicProvider>,
    pub soundcloud_provider: Arc<SoundCloudProvider>,
    pub youtube_provider: Arc<YouTubeMusicProvider>,
    pub discord: Arc<DiscordRpc>,
}

impl AppState {
    pub async fn resolve_and_play(&self, track: Track, start_ms: u64) -> Result<(), String> {
        if track.source_type == SourceType::YouTube {
            // Stop local audio engine so official YouTube IFrame Player plays cleanly without duplicate audio
            self.audio.stop();
            let _ = self.db.record_play(&track);
            return Err(format!("YOUTUBE_EMBED:{}", track.source_id));
        }
        let source = match track.source_type {
            SourceType::Local => self.local_provider.get_playback_source(&track).await?,
            SourceType::SoundCloud => self.soundcloud_provider.get_playback_source(&track).await?,
            SourceType::YouTube => unreachable!(),
        };
        if let PlaybackSource::WidgetOnly { ref permalink_url } = source {
            self.audio.set_error(format!(
                "Track unavailable for direct streaming. Open on SoundCloud: {}",
                permalink_url
            ));
            return Err(format!("WIDGET_ONLY:{}", permalink_url));
        }
        let _ = self.db.record_play(&track);
        self.audio.play_source(track, source, start_ms);
        Ok(())
    }
}

// --- Playback Commands ---

#[tauri::command]
pub fn get_playback_state(state: State<'_, Arc<AppState>>) -> PlaybackStateSnapshot {
    state.audio.snapshot()
}

#[tauri::command]
pub async fn play_track(
    state: State<'_, Arc<AppState>>,
    track: Track,
    queue: Option<Vec<Track>>,
) -> Result<(), String> {
    if let Some(q) = queue {
        let idx = q.iter().position(|t| t.id == track.id);
        state.audio.set_queue(q, idx);
    } else {
        let snap = state.audio.snapshot();
        if let Some(idx) = snap.queue.iter().position(|t| t.id == track.id) {
            state.audio.set_queue(snap.queue, Some(idx));
        } else {
            state.audio.set_queue(vec![track.clone()], Some(0));
        }
    }
    state.resolve_and_play(track, 0).await
}

#[tauri::command]
pub async fn play_queue_index(
    state: State<'_, Arc<AppState>>,
    index: usize,
) -> Result<(), String> {
    let snap = state.audio.snapshot();
    let track = snap
        .queue
        .get(index)
        .cloned()
        .ok_or_else(|| "Queue index out of bounds".to_string())?;
    state.audio.set_queue(snap.queue, Some(index));
    state.resolve_and_play(track, 0).await
}

#[tauri::command]
pub fn pause_playback(state: State<'_, Arc<AppState>>) {
    state.audio.pause();
    let snap = state.audio.snapshot();
    state.db.save_resume_state(
        snap.current_track.as_ref().map(|t| t.id.as_str()),
        snap.current_position_ms,
        snap.volume,
    );
}

#[tauri::command]
pub fn resume_playback(state: State<'_, Arc<AppState>>) {
    state.audio.resume();
}

#[tauri::command]
pub fn toggle_play_pause(state: State<'_, Arc<AppState>>) {
    state.audio.toggle_play_pause();
}

#[tauri::command]
pub fn stop_playback(state: State<'_, Arc<AppState>>) {
    state.audio.stop();
}

#[tauri::command]
pub fn seek_playback(state: State<'_, Arc<AppState>>, position_ms: u64) {
    state.audio.seek(position_ms);
}

#[tauri::command]
pub async fn next_track(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let Some((_idx, track)) = state.audio.next_track_candidate(true) {
        state.resolve_and_play(track, 0).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn previous_track(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let snap = state.audio.snapshot();
    if snap.current_position_ms > 3000 {
        state.audio.seek(0);
        return Ok(());
    }
    if let Some((_idx, track)) = state.audio.previous_track_candidate() {
        state.resolve_and_play(track, 0).await?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_volume(state: State<'_, Arc<AppState>>, volume: f32) {
    state.audio.set_volume(volume);
}

#[tauri::command]
pub fn set_shuffle(state: State<'_, Arc<AppState>>, shuffle: bool) {
    state.audio.set_shuffle(shuffle);
}

#[tauri::command]
pub fn set_repeat_mode(state: State<'_, Arc<AppState>>, mode: RepeatMode) {
    state.audio.set_repeat_mode(mode);
}

#[tauri::command]
pub fn add_to_queue(state: State<'_, Arc<AppState>>, track: Track) {
    state.audio.add_to_queue(track);
}

#[tauri::command]
pub fn remove_from_queue(state: State<'_, Arc<AppState>>, index: usize) {
    state.audio.remove_from_queue(index);
}

#[tauri::command]
pub fn clear_queue(state: State<'_, Arc<AppState>>) {
    state.audio.clear_queue();
}

#[tauri::command]
pub fn set_crossfade(state: State<'_, Arc<AppState>>, secs: f32) {
    state.audio.set_crossfade(secs);
}

#[tauri::command]
pub fn set_eq(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
    bands: [f32; 10],
    bass_boost: f32,
) {
    state.audio.set_eq(enabled, bands, bass_boost);
}

#[tauri::command]
pub fn set_visualizer(state: State<'_, Arc<AppState>>, enabled: bool) {
    state.audio.set_visualizer(enabled);
}

#[tauri::command]
pub fn list_audio_devices() -> Vec<AudioDeviceInfo> {
    AudioEngine::list_output_devices()
}

#[tauri::command]
pub fn set_output_device(state: State<'_, Arc<AppState>>, name: Option<String>) {
    state.audio.set_output_device(name);
}

// --- Library & Home Commands ---

#[tauri::command]
pub fn get_home_data(state: State<'_, Arc<AppState>>) -> Result<HomeData, String> {
    let listening_now = state.db.get_most_played(12)?;
    let jump_back_in = state.db.get_recently_played(12)?;
    let most_saved = state.db.get_favorites()?;
    let recently_added = state.db.get_all_tracks(None, 12, 0)?;
    let playlists = state.db.get_playlists()?;
    Ok(HomeData {
        listening_now,
        jump_back_in,
        most_saved,
        recently_added,
        playlists,
    })
}

#[tauri::command]
pub fn get_tracks(
    state: State<'_, Arc<AppState>>,
    source_filter: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<Track>, String> {
    state.db.get_all_tracks(
        source_filter.as_deref(),
        limit.unwrap_or(200),
        offset.unwrap_or(0),
    )
}

#[tauri::command]
pub fn get_albums(state: State<'_, Arc<AppState>>) -> Result<Vec<Album>, String> {
    state.db.get_albums()
}

#[tauri::command]
pub fn get_artists(state: State<'_, Arc<AppState>>) -> Result<Vec<Artist>, String> {
    state.db.get_artists()
}

#[tauri::command]
pub fn get_favorites(state: State<'_, Arc<AppState>>) -> Result<Vec<Track>, String> {
    state.db.get_favorites()
}

#[tauri::command]
pub fn toggle_favorite(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    track: Track,
) -> Result<bool, String> {
    let is_fav = state.db.toggle_favorite(&track)?;
    let _ = app.emit("library-updated", ());
    Ok(is_fav)
}

#[tauri::command]
pub fn get_recently_played(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> Result<Vec<Track>, String> {
    state.db.get_recently_played(limit.unwrap_or(50))
}

#[tauri::command]
pub async fn import_folder(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    folder_path: String,
) -> Result<ScanResult, String> {
    let provider = Arc::clone(&state.local_provider);
    let result = tokio::task::spawn_blocking(move || provider.scan_folder(&folder_path))
        .await
        .map_err(|e| e.to_string())??;
    let _ = app.emit("library-updated", ());
    Ok(result)
}

#[tauri::command]
pub async fn rescan_all_folders(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ScanResult>, String> {
    let folders = state.db.get_watched_folders()?;
    let provider = Arc::clone(&state.local_provider);
    let results = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        for f in folders {
            if let Ok(r) = provider.scan_folder(&f.path) {
                out.push(r);
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = app.emit("library-updated", ());
    Ok(results)
}

#[tauri::command]
pub fn get_watched_folders(state: State<'_, Arc<AppState>>) -> Result<Vec<WatchedFolder>, String> {
    state.db.get_watched_folders()
}

#[tauri::command]
pub fn remove_watched_folder(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<(), String> {
    state
        .local_provider
        .unwatch_folder(std::path::Path::new(&path));
    state.db.remove_watched_folder(&path)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

// --- Playlists ---

#[tauri::command]
pub fn get_playlists(state: State<'_, Arc<AppState>>) -> Result<Vec<Playlist>, String> {
    state.db.get_playlists()
}

#[tauri::command]
pub fn create_playlist(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    name: String,
    description: Option<String>,
) -> Result<Playlist, String> {
    let pl = state.db.create_playlist(&name, description)?;
    let _ = app.emit("library-updated", ());
    Ok(pl)
}

#[tauri::command]
pub fn delete_playlist(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    state.db.delete_playlist(&id)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn get_playlist_tracks(
    state: State<'_, Arc<AppState>>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    state.db.get_playlist_tracks(&playlist_id)
}

#[tauri::command]
pub fn add_track_to_playlist(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    playlist_id: String,
    track: Track,
) -> Result<(), String> {
    state.db.add_track_to_playlist(&playlist_id, &track)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn remove_track_from_playlist(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    state.db.remove_track_from_playlist(&playlist_id, &track_id)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

// --- Search ---

#[tauri::command]
pub async fn search_music(
    state: State<'_, Arc<AppState>>,
    query: String,
    limit: Option<usize>,
) -> Result<SearchResults, String> {
    let q = query.trim().to_string();
    if q.is_empty() {
        return Ok(SearchResults {
            tracks: PaginatedTracks {
                items: vec![],
                next_href: None,
                total: Some(0),
            },
            artists: vec![],
            playlists: vec![],
        });
    }
    let _ = state.db.add_recent_search(&q);
    let lim = limit.unwrap_or(20);

    let (
        local_tracks,
        local_artists,
        local_playlists,
        sc_tracks,
        sc_artists,
        sc_playlists,
        yt_tracks,
    ) = tokio::join!(
        state.local_provider.search_tracks(&q, lim, None),
        state.local_provider.search_artists(&q, 10),
        state.local_provider.search_playlists(&q, 10),
        state.soundcloud_provider.search_tracks(&q, lim, None),
        state.soundcloud_provider.search_artists(&q, 10),
        state.soundcloud_provider.search_playlists(&q, 10),
        state.youtube_provider.search_tracks(&q, lim, None),
    );

    let mut seen_ids = std::collections::HashSet::new();
    let mut tracks: Vec<Track> = Vec::new();
    let mut next_href = None;

    // Prefer fresh online results first (they carry accurate durations & artwork), then local tracks
    if let Ok(yt) = yt_tracks {
        for t in yt.items {
            if seen_ids.insert(t.id.clone()) {
                tracks.push(t);
            }
        }
        if yt.next_href.is_some() {
            next_href = yt.next_href;
        }
    }
    if let Ok(sc) = sc_tracks {
        for t in sc.items {
            if seen_ids.insert(t.id.clone()) {
                tracks.push(t);
            }
        }
        if next_href.is_none() {
            next_href = sc.next_href;
        }
    }
    if let Ok(loc) = local_tracks {
        for t in loc.items {
            if seen_ids.insert(t.id.clone()) {
                tracks.push(t);
            }
        }
    }

    let mut artists = local_artists.unwrap_or_default();
    if let Ok(sc_a) = sc_artists {
        artists.extend(sc_a);
    }

    let mut playlists = local_playlists.unwrap_or_default();
    if let Ok(sc_p) = sc_playlists {
        playlists.extend(sc_p);
    }

    Ok(SearchResults {
        tracks: PaginatedTracks {
            items: tracks,
            next_href,
            total: None,
        },
        artists,
        playlists,
    })
}

#[tauri::command]
pub async fn search_soundcloud_next(
    state: State<'_, Arc<AppState>>,
    next_href: String,
    query: Option<String>,
) -> Result<PaginatedTracks, String> {
    if next_href.starts_with("yt_page:") {
        return state
            .youtube_provider
            .search_tracks(query.as_deref().unwrap_or(""), 20, Some(&next_href))
            .await;
    }
    state
        .soundcloud_provider
        .search_tracks("", 20, Some(&next_href))
        .await
}

#[tauri::command]
pub fn get_recent_searches(state: State<'_, Arc<AppState>>) -> Result<Vec<String>, String> {
    state.db.get_recent_searches()
}

#[tauri::command]
pub fn clear_recent_searches(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.db.clear_recent_searches()
}

// --- Lyrics ---

#[tauri::command]
pub async fn get_track_lyrics(track: Track) -> Result<Option<LyricsData>, String> {
    Ok(load_track_lyrics(&track).await)
}

// --- SoundCloud & Server ---

#[tauri::command]
pub fn get_soundcloud_auth_status(state: State<'_, Arc<AppState>>) -> SoundCloudAuthStatus {
    state.soundcloud_provider.auth_status()
}

#[tauri::command]
pub async fn start_soundcloud_login(
    state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    let (auth_url, _) = state.soundcloud_provider.start_pkce_login().await?;
    Ok(auth_url)
}

#[tauri::command]
pub fn disconnect_soundcloud(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.soundcloud_provider.disconnect()
}

#[tauri::command]
pub async fn test_server_connection(state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    state.soundcloud_provider.test_server_connection().await
}

// --- OsaMusiz Server Auth & Cloud Sync ---

fn server_base_url(state: &AppState) -> Result<String, String> {
    let settings = state.db.get_settings();
    if !settings.enable_online_music {
        return Err("Online mode is disabled in Settings".to_string());
    }
    let url = settings.server_url.trim().trim_end_matches('/').to_string();
    if url.is_empty() {
        return Err("Please set OsaMusiz Server URL in Settings".to_string());
    }
    Ok(url)
}

#[tauri::command]
pub async fn get_server_status(state: State<'_, Arc<AppState>>) -> Result<ServerStatus, String> {
    let settings = state.db.get_settings();
    let base = settings.server_url.trim().trim_end_matches('/').to_string();
    if !settings.enable_online_music || base.is_empty() {
        return Ok(ServerStatus {
            online: false,
            server_url: base,
            youtube_configured: false,
            soundcloud_configured: false,
            google_auth_configured: false,
            user: None,
        });
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_default();

    let health = match client.get(format!("{}/api/v1/health", base)).send().await {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };

    let Some(h) = health else {
        return Ok(ServerStatus {
            online: false,
            server_url: base,
            youtube_configured: false,
            soundcloud_configured: false,
            google_auth_configured: false,
            user: None,
        });
    };

    let yt_ok = h
        .get("youtube_configured")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let sc_ok = h
        .get("soundcloud_configured")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let google_ok = h
        .get("google_auth_configured")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let mut user = None;
    if let Ok(Some((token, _, _, _, _, _))) = state.db.get_oauth_token("osamusiz_server") {
        if let Ok(resp) = client
            .get(format!("{}/api/v1/auth/me", base))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<Value>().await {
                    if let Some(u) = json.get("user") {
                        user = serde_json::from_value::<ServerUser>(u.clone()).ok();
                    }
                }
            }
        }
    }

    Ok(ServerStatus {
        online: true,
        server_url: base,
        youtube_configured: yt_ok,
        soundcloud_configured: sc_ok,
        google_auth_configured: google_ok,
        user,
    })
}

#[tauri::command]
pub fn server_start_google_login(
    state: State<'_, Arc<AppState>>,
) -> Result<(String, String), String> {
    let base = server_base_url(&state)?;
    let state_id = uuid::Uuid::new_v4().to_string();
    let url = format!(
        "{}/api/v1/auth/google/start?state={}",
        base,
        url::form_urlencoded::byte_serialize(state_id.as_bytes()).collect::<String>()
    );
    Ok((url, state_id))
}

#[tauri::command]
pub async fn server_poll_google_login(
    state: State<'_, Arc<AppState>>,
    state_id: String,
) -> Result<Option<ServerUser>, String> {
    let base = server_base_url(&state)?;
    let client = reqwest::Client::new();
    let resp = client
        .get(format!(
            "{}/api/v1/auth/google/poll?state={}",
            base,
            url::form_urlencoded::byte_serialize(state_id.as_bytes()).collect::<String>()
        ))
        .send()
        .await
        .map_err(|e| format!("Failed to reach server: {e}"))?;

    if !resp.status().is_success() {
        return Ok(None);
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if json.get("status").and_then(|v| v.as_str()) != Some("ready") {
        return Ok(None);
    }
    let token = json
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing token".to_string())?;
    let user: ServerUser = serde_json::from_value(
        json.get("user")
            .cloned()
            .ok_or_else(|| "Missing user".to_string())?,
    )
    .map_err(|e| e.to_string())?;

    state.db.save_oauth_token(
        "osamusiz_server",
        token,
        None,
        None,
        Some(&user.username),
        None,
        "bearer",
    )?;
    Ok(Some(user))
}

#[tauri::command]
pub async fn server_register(
    state: State<'_, Arc<AppState>>,
    username: String,
    email: String,
    password: String,
) -> Result<ServerUser, String> {
    let base = server_base_url(&state)?;
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/api/v1/auth/register", base))
        .json(&serde_json::json!({
            "username": username,
            "email": email,
            "password": password
        }))
        .send()
        .await
        .map_err(|e| format!("Cannot reach OsaMusiz Server: {e}"))?;

    let status = resp.status();
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Registration failed")
            .to_string());
    }

    let token = json
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing session token".to_string())?;
    let user: ServerUser = serde_json::from_value(
        json.get("user")
            .cloned()
            .ok_or_else(|| "Missing user object".to_string())?,
    )
    .map_err(|e| e.to_string())?;

    state.db.save_oauth_token(
        "osamusiz_server",
        token,
        None,
        None,
        Some(&user.username),
        None,
        "bearer",
    )?;
    Ok(user)
}

#[tauri::command]
pub async fn server_login(
    state: State<'_, Arc<AppState>>,
    identifier: String,
    password: String,
    totp_code: Option<String>,
) -> Result<ServerUser, String> {
    let base = server_base_url(&state)?;
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/api/v1/auth/login", base))
        .json(&serde_json::json!({
            "identifier": identifier,
            "password": password,
            "totp_code": totp_code
        }))
        .send()
        .await
        .map_err(|e| format!("Cannot reach OsaMusiz Server: {e}"))?;

    let status = resp.status();
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        if json.get("requires_2fa").and_then(|v| v.as_bool()) == Some(true) {
            return Err("REQUIRES_2FA".to_string());
        }
        return Err(json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Login failed")
            .to_string());
    }

    let token = json
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing session token".to_string())?;
    let user: ServerUser = serde_json::from_value(
        json.get("user")
            .cloned()
            .ok_or_else(|| "Missing user object".to_string())?,
    )
    .map_err(|e| e.to_string())?;

    state.db.save_oauth_token(
        "osamusiz_server",
        token,
        None,
        None,
        Some(&user.username),
        None,
        "bearer",
    )?;
    Ok(user)
}

#[tauri::command]
pub async fn server_logout(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let (Ok(base), Ok(Some((token, _, _, _, _, _)))) = (
        server_base_url(&state),
        state.db.get_oauth_token("osamusiz_server"),
    ) {
        let client = reqwest::Client::new();
        let _ = client
            .post(format!("{}/api/v1/auth/logout", base))
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await;
    }
    state.db.delete_oauth_token("osamusiz_server")
}

async fn authed_post_json(
    state: &AppState,
    path: &str,
    body: Value,
) -> Result<Value, String> {
    let base = server_base_url(state)?;
    let token = state
        .db
        .get_oauth_token("osamusiz_server")?
        .map(|t| t.0)
        .ok_or_else(|| "Please sign in first".to_string())?;
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}{}", base, path))
        .header("Authorization", format!("Bearer {}", token))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Server request failed: {e}"))?;
    let status = resp.status();
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Request failed")
            .to_string());
    }
    Ok(json)
}

#[tauri::command]
pub async fn server_change_username(
    state: State<'_, Arc<AppState>>,
    new_username: String,
) -> Result<ServerUser, String> {
    let json = authed_post_json(
        &state,
        "/api/v1/account/username",
        serde_json::json!({ "new_username": new_username }),
    )
    .await?;
    serde_json::from_value(json.get("user").cloned().ok_or("Missing user")?)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn server_change_password(
    state: State<'_, Arc<AppState>>,
    current_password: String,
    new_password: String,
) -> Result<(), String> {
    let _ = authed_post_json(
        &state,
        "/api/v1/account/password",
        serde_json::json!({
            "current_password": current_password,
            "new_password": new_password
        }),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn server_request_email_change(
    state: State<'_, Arc<AppState>>,
    new_email: String,
    password: String,
) -> Result<String, String> {
    let json = authed_post_json(
        &state,
        "/api/v1/account/email/request",
        serde_json::json!({ "new_email": new_email, "password": password }),
    )
    .await?;
    Ok(json
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("Verification code sent")
        .to_string())
}

#[tauri::command]
pub async fn server_confirm_email_change(
    state: State<'_, Arc<AppState>>,
    code: String,
) -> Result<ServerUser, String> {
    let json = authed_post_json(
        &state,
        "/api/v1/account/email/confirm",
        serde_json::json!({ "code": code }),
    )
    .await?;
    serde_json::from_value(json.get("user").cloned().ok_or("Missing user")?)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn server_setup_2fa(
    state: State<'_, Arc<AppState>>,
) -> Result<(String, String), String> {
    let json = authed_post_json(&state, "/api/v1/account/2fa/setup", serde_json::json!({})).await?;
    let secret = json
        .get("secret")
        .and_then(|v| v.as_str())
        .ok_or("Missing secret")?
        .to_string();
    let otpauth = json
        .get("otpauth_url")
        .and_then(|v| v.as_str())
        .ok_or("Missing otpauth_url")?
        .to_string();
    Ok((secret, otpauth))
}

#[tauri::command]
pub async fn server_enable_2fa(
    state: State<'_, Arc<AppState>>,
    code: String,
) -> Result<ServerUser, String> {
    let json = authed_post_json(
        &state,
        "/api/v1/account/2fa/enable",
        serde_json::json!({ "code": code }),
    )
    .await?;
    serde_json::from_value(json.get("user").cloned().ok_or("Missing user")?)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn server_disable_2fa(
    state: State<'_, Arc<AppState>>,
    code: String,
) -> Result<ServerUser, String> {
    let json = authed_post_json(
        &state,
        "/api/v1/account/2fa/disable",
        serde_json::json!({ "code": code }),
    )
    .await?;
    serde_json::from_value(json.get("user").cloned().ok_or("Missing user")?)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn server_sync_push(state: State<'_, Arc<AppState>>) -> Result<i64, String> {
    let base = server_base_url(&state)?;
    let token = state
        .db
        .get_oauth_token("osamusiz_server")?
        .map(|t| t.0)
        .ok_or_else(|| "Please sign in to your OsaMusiz account first".to_string())?;

    let favorites = state.db.get_favorites()?;
    let playlists = state.db.get_playlists()?;
    let mut pl_payload = Vec::new();
    for pl in playlists {
        let tracks = state.db.get_playlist_tracks(&pl.id).unwrap_or_default();
        pl_payload.push(serde_json::json!({
            "name": pl.name,
            "description": pl.description,
            "tracks": tracks
        }));
    }

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/api/v1/sync", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({
            "favorites": favorites,
            "playlists": pl_payload
        }))
        .send()
        .await
        .map_err(|e| format!("Sync upload failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Server rejected sync ({})", resp.status()));
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(json.get("updated_at").and_then(|v| v.as_i64()).unwrap_or(0))
}

#[tauri::command]
pub async fn server_sync_pull(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<u64, String> {
    let base = server_base_url(&state)?;
    let token = state
        .db
        .get_oauth_token("osamusiz_server")?
        .map(|t| t.0)
        .ok_or_else(|| "Please sign in to your OsaMusiz account first".to_string())?;

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/api/v1/sync", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .map_err(|e| format!("Sync download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Server rejected sync pull ({})", resp.status()));
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    let mut synced_count = 0u64;

    if let Some(favs) = json.get("favorites").and_then(|v| v.as_array()) {
        for f in favs {
            if let Ok(mut track) = serde_json::from_value::<Track>(f.clone()) {
                track.is_favorite = true;
                let _ = state.db.upsert_track(&track);
                synced_count += 1;
            }
        }
    }

    if let Some(pls) = json.get("playlists").and_then(|v| v.as_array()) {
        let existing_pls = state.db.get_playlists().unwrap_or_default();
        for p in pls {
            if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                let target_pl = if let Some(found) = existing_pls.iter().find(|ep| ep.name == name) {
                    found.clone()
                } else {
                    match state.db.create_playlist(
                        name,
                        p.get("description").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    ) {
                        Ok(created) => created,
                        Err(_) => continue,
                    }
                };
                if let Some(tracks) = p.get("tracks").and_then(|v| v.as_array()) {
                    for t in tracks {
                        if let Ok(track) = serde_json::from_value::<Track>(t.clone()) {
                            let _ = state.db.add_track_to_playlist(&target_pl.id, &track);
                            synced_count += 1;
                        }
                    }
                }
            }
        }
    }

    let _ = app.emit("library-updated", ());
    Ok(synced_count)
}

// --- Settings & Cache ---

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.db.get_settings()
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: AppSettings,
) -> Result<(), String> {
    state.audio.set_eq(settings.eq_enabled, settings.eq_bands, settings.bass_boost);
    state.audio.set_crossfade(settings.crossfade_secs);
    state.audio.set_visualizer(settings.visualizer_enabled);
    state.audio.set_output_device(settings.output_device.clone());
    state.discord.set_enabled(settings.discord_rpc_enabled);
    state.db.enforce_artwork_cache_limit(settings.artwork_cache_limit_mb);
    state.db.save_settings(&settings)
}

#[tauri::command]
pub fn update_discord_presence(
    state: State<'_, Arc<AppState>>,
    title: Option<String>,
    artist: Option<String>,
    artwork_url: Option<String>,
    is_playing: bool,
    position_ms: u64,
    duration_ms: u64,
) {
    state.discord.update_presence(
        title.as_deref(),
        artist.as_deref(),
        artwork_url.as_deref(),
        is_playing,
        position_ms,
        duration_ms,
    );
}

#[tauri::command]
pub fn clear_artwork_cache(state: State<'_, Arc<AppState>>) -> Result<u64, String> {
    state.db.clear_artwork_cache()
}

#[tauri::command]
pub fn get_cache_stats(state: State<'_, Arc<AppState>>) -> Value {
    let cache_bytes = state.db.cache_size_bytes();
    let total_tracks = state.db.count_tracks().unwrap_or(0);
    serde_json::json!({
        "cache_bytes": cache_bytes,
        "total_tracks": total_tracks,
        "db_path": state.db.db_path().to_string_lossy(),
    })
}

// --- Window Management ---

#[tauri::command]
pub fn enter_mini_player(app: AppHandle) -> Result<(), String> {
    windows::show_mini_player(&app)
}

#[tauri::command]
pub fn exit_mini_player(app: AppHandle) -> Result<(), String> {
    windows::restore_main_window(&app)
}
