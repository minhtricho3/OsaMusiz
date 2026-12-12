use crate::database::Database;
use crate::models::{
    Album, Artist, PaginatedTracks, PlaybackSource, Playlist, SoundCloudAuthStatus, SourceType,
    Track, TrackAvailability,
};
use crate::providers::{BoxFuture, MusicProvider};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use rand::RngCore;
use reqwest::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SC_API_BASE: &str = "https://api.soundcloud.com";
const SC_AUTH_URL: &str = "https://secure.soundcloud.com/authorize";
const SC_TOKEN_URL: &str = "https://secure.soundcloud.com/oauth/token";
const SC_REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";

pub struct SoundCloudProvider {
    db: Arc<Database>,
    http: Client,
}

impl SoundCloudProvider {
    pub fn new(db: Arc<Database>) -> Arc<Self> {
        let http = Client::builder()
            .user_agent("OsaMusiz/1.0")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("Failed to build HTTP client");
        Arc::new(Self { db, http })
    }

    pub fn auth_status(&self) -> SoundCloudAuthStatus {
        match self.db.get_oauth_token("soundcloud") {
            Ok(Some((_token, _refresh, expires_at, username, avatar_url, mode))) => {
                let expired = expires_at
                    .map(|exp| exp <= Utc::now().timestamp())
                    .unwrap_or(false);
                SoundCloudAuthStatus {
                    connected: !expired,
                    username,
                    avatar_url,
                    expires_at,
                    mode,
                }
            }
            _ => SoundCloudAuthStatus {
                connected: false,
                username: None,
                avatar_url: None,
                expires_at: None,
                mode: "disconnected".to_string(),
            },
        }
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.db.delete_oauth_token("soundcloud")
    }

    /// Starts SoundCloud OAuth 2.1 Authorization Code + PKCE flow.
    /// Never requires a Client Secret in the desktop binary.
    pub async fn start_pkce_login(&self) -> Result<(String, SoundCloudAuthStatus), String> {
        let settings = self.db.get_settings();
        let client_id = settings.soundcloud_client_id.trim().to_string();
        if client_id.is_empty() {
            return Err(
                "Please configure your SoundCloud Client ID in Settings > SoundCloud (or connect via OsaMusiz Backend Server)."
                    .to_string(),
            );
        }

        // Generate PKCE verifier & challenge (S256)
        let mut verifier_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut verifier_bytes);
        let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
        let mut hasher = Sha256::new();
        hasher.update(code_verifier.as_bytes());
        let code_challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());

        let mut state_bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut state_bytes);
        let state = URL_SAFE_NO_PAD.encode(state_bytes);

        let auth_url = format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&code_challenge={}&code_challenge_method=S256&state={}",
            SC_AUTH_URL,
            url::form_urlencoded::byte_serialize(client_id.as_bytes()).collect::<String>(),
            url::form_urlencoded::byte_serialize(SC_REDIRECT_URI.as_bytes()).collect::<String>(),
            code_challenge,
            state,
        );

        let listener = TcpListener::bind("127.0.0.1:43821")
            .await
            .map_err(|e| format!("Failed to bind local OAuth callback port 43821: {e}"))?;

        let db = Arc::clone(&self.db);
        let http = self.http.clone();
        let expected_state = state.clone();

        // Spawn background listener awaiting the single OAuth callback
        tokio::spawn(async move {
            let accept_res =
                tokio::time::timeout(std::time::Duration::from_secs(180), listener.accept()).await;
            if let Ok(Ok((mut socket, _))) = accept_res {
                let mut buf = [0u8; 4096];
                if let Ok(n) = socket.read(&mut buf).await {
                    let req_str = String::from_utf8_lossy(&buf[..n]);
                    if let Some(first_line) = req_str.lines().next() {
                        if let Some(path_q) = first_line.split_whitespace().nth(1) {
                            if let Ok(parsed) =
                                url::Url::parse(&format!("http://127.0.0.1:43821{}", path_q))
                            {
                                let mut code_opt = None;
                                let mut state_opt = None;
                                for (k, v) in parsed.query_pairs() {
                                    if k == "code" {
                                        code_opt = Some(v.to_string());
                                    } else if k == "state" {
                                        state_opt = Some(v.to_string());
                                    }
                                }
                                let ok = if let (Some(code), Some(st)) = (code_opt, state_opt) {
                                    if st == expected_state {
                                        exchange_pkce_code(
                                            &http,
                                            &db,
                                            &client_id,
                                            &code,
                                            &code_verifier,
                                        )
                                        .await
                                        .is_ok()
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                };

                                let body = if ok {
                                    "<html><body style='background:#080808;color:#D8F5C4;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Connected to OsaMusiz! You can close this window.</h2></body></html>"
                                } else {
                                    "<html><body style='background:#080808;color:#ff6b6b;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>SoundCloud authentication failed. Please try again.</h2></body></html>"
                                };
                                let resp = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                    body.len(),
                                    body
                                );
                                let _ = socket.write_all(resp.as_bytes()).await;
                            }
                        }
                    }
                }
            }
        });

        Ok((auth_url, self.auth_status()))
    }

    /// Returns a valid OAuth Bearer token if signed in via PKCE (auto-refreshing if expired).
    async fn get_valid_access_token(&self) -> Result<Option<String>, String> {
        let Some((access_token, refresh_token, expires_at, username, avatar_url, mode)) =
            self.db.get_oauth_token("soundcloud")?
        else {
            return Ok(None);
        };

        let now = Utc::now().timestamp();
        if let Some(exp) = expires_at {
            if exp > now + 60 {
                return Ok(Some(access_token));
            }
            if let Some(rt) = refresh_token {
                let settings = self.db.get_settings();
                if !settings.soundcloud_client_id.trim().is_empty() {
                    let resp = self
                        .http
                        .post(SC_TOKEN_URL)
                        .form(&[
                            ("grant_type", "refresh_token"),
                            ("client_id", settings.soundcloud_client_id.trim()),
                            ("refresh_token", rt.as_str()),
                        ])
                        .send()
                        .await;
                    if let Ok(r) = resp {
                        if r.status().is_success() {
                            if let Ok(json) = r.json::<Value>().await {
                                if let Some(new_token) =
                                    json.get("access_token").and_then(|v| v.as_str())
                                {
                                    let new_rt = json.get("refresh_token").and_then(|v| v.as_str());
                                    let expires_in = json
                                        .get("expires_in")
                                        .and_then(|v| v.as_i64())
                                        .unwrap_or(3600);
                                    let _ = self.db.save_oauth_token(
                                        "soundcloud",
                                        new_token,
                                        new_rt.or(Some(rt.as_str())),
                                        Some(now + expires_in),
                                        username.as_deref(),
                                        avatar_url.as_deref(),
                                        &mode,
                                    );
                                    return Ok(Some(new_token.to_string()));
                                }
                            }
                        }
                    }
                }
            }
            return Ok(None);
        }

        Ok(Some(access_token))
    }

    fn backend_base(&self) -> Option<String> {
        let settings = self.db.get_settings();
        if !settings.enable_online_music {
            return None;
        }
        let url = settings.server_url.trim().trim_end_matches('/').to_string();
        if url.is_empty() {
            None
        } else {
            Some(url)
        }
    }

    pub async fn test_server_connection(&self) -> Result<Value, String> {
        let base = self
            .backend_base()
            .ok_or_else(|| "Online music or Server URL is not configured".to_string())?;
        let resp = self
            .http
            .get(format!("{}/api/v1/health", base))
            .send()
            .await
            .map_err(|e| format!("Cannot reach OsaMusiz server: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Server returned status {}", resp.status()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("Invalid server response: {e}"))
    }

    fn map_sc_track(item: &Value) -> Option<Track> {
        let sc_id = item.get("id")?.as_u64()?.to_string();
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Untitled")
            .to_string();
        let artist = item
            .get("user")
            .and_then(|u| u.get("username"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Artist")
            .to_string();
        let duration_ms = item.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
        let artwork_url = item
            .get("artwork_url")
            .and_then(|v| v.as_str())
            .or_else(|| {
                item.get("user")
                    .and_then(|u| u.get("avatar_url"))
                    .and_then(|v| v.as_str())
            })
            .map(|u| u.replace("-large", "-t500x500"));
        let genre = item
            .get("genre")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let permalink_url = item
            .get("permalink_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let access = item.get("access").and_then(|v| v.as_str()).unwrap_or("");
        let streamable = item
            .get("streamable")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let availability = match access {
            "blocked" => TrackAvailability::Blocked,
            "preview" => TrackAvailability::Preview,
            "playable" => TrackAvailability::Playable,
            _ => {
                if streamable {
                    TrackAvailability::Playable
                } else {
                    TrackAvailability::Blocked
                }
            }
        };

        Some(Track {
            id: format!("sc_{}", sc_id),
            title,
            artist,
            album: "SoundCloud".to_string(),
            duration_ms,
            source_type: SourceType::SoundCloud,
            source_id: sc_id,
            file_path: None,
            artwork_path: None,
            artwork_url,
            genre,
            permalink_url,
            availability,
            is_favorite: false,
            play_count: item
                .get("playback_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            added_at: Utc::now().timestamp(),
            last_played_at: None,
        })
    }

    fn map_sc_artist(item: &Value) -> Option<Artist> {
        let id = item.get("id")?.as_u64()?.to_string();
        let name = item.get("username")?.as_str()?.to_string();
        let artwork_url = item
            .get("avatar_url")
            .and_then(|v| v.as_str())
            .map(|u| u.replace("-large", "-t300x300"));
        let track_count = item.get("track_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let permalink_url = item
            .get("permalink_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        Some(Artist {
            id: format!("sc_artist_{}", id),
            name,
            artwork_url,
            track_count,
            source_type: SourceType::SoundCloud,
            permalink_url,
        })
    }

    fn map_sc_playlist(item: &Value) -> Option<Playlist> {
        let id = item.get("id")?.as_u64()?.to_string();
        let name = item.get("title")?.as_str()?.to_string();
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let artwork_url = item
            .get("artwork_url")
            .and_then(|v| v.as_str())
            .map(|u| u.replace("-large", "-t500x500"));
        let track_count = item.get("track_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let permalink_url = item
            .get("permalink_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        Some(Playlist {
            id: format!("sc_pl_{}", id),
            name,
            description,
            artwork_path: None,
            artwork_url,
            track_count,
            source_type: SourceType::SoundCloud,
            permalink_url,
            created_at: Utc::now().timestamp(),
        })
    }
}

async fn exchange_pkce_code(
    http: &Client,
    db: &Database,
    client_id: &str,
    code: &str,
    code_verifier: &str,
) -> Result<(), String> {
    let resp = http
        .post(SC_TOKEN_URL)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("redirect_uri", SC_REDIRECT_URI),
            ("code_verifier", code_verifier),
            ("code", code),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("Token exchange failed: {}", resp.status()));
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    let access_token = json
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing access_token".to_string())?;
    let refresh_token = json.get("refresh_token").and_then(|v| v.as_str());
    let expires_in = json
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600);
    let expires_at = Utc::now().timestamp() + expires_in;

    // Fetch /me profile
    let mut username = None;
    let mut avatar_url = None;
    if let Ok(me_resp) = http
        .get(format!("{}/me", SC_API_BASE))
        .header("Authorization", format!("OAuth {}", access_token))
        .send()
        .await
    {
        if let Ok(me) = me_resp.json::<Value>().await {
            username = me
                .get("username")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            avatar_url = me
                .get("avatar_url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
        }
    }

    db.save_oauth_token(
        "soundcloud",
        access_token,
        refresh_token,
        Some(expires_at),
        username.as_deref(),
        avatar_url.as_deref(),
        "pkce",
    )
}

impl MusicProvider for SoundCloudProvider {
    fn name(&self) -> &'static str {
        "soundcloud"
    }

    fn search_tracks<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
        next_href: Option<&'a str>,
    ) -> BoxFuture<'a, PaginatedTracks> {
        let q = query.to_string();
        let next = next_href.map(|s| s.to_string());
        Box::pin(async move {
            let settings = self.db.get_settings();
            if !settings.enable_online_music {
                return Ok(PaginatedTracks {
                    items: vec![],
                    next_href: None,
                    total: Some(0),
                });
            }

            // 1. Direct official SoundCloud API if user has a valid OAuth token
            if let Ok(Some(token)) = self.get_valid_access_token().await {
                let url = if let Some(ref nh) = next {
                    nh.clone()
                } else {
                    format!(
                        "{}/tracks?q={}&limit={}&linked_partitioning=1&access=playable,preview,blocked",
                        SC_API_BASE,
                        url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                        limit.min(50)
                    )
                };
                let resp = self
                    .http
                    .get(&url)
                    .header("Authorization", format!("OAuth {}", token))
                    .send()
                    .await
                    .map_err(|e| format!("SoundCloud API request failed: {e}"))?;

                if resp.status().is_success() {
                    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
                    let items = json
                        .get("collection")
                        .and_then(|c| c.as_array())
                        .map(|arr| arr.iter().filter_map(Self::map_sc_track).collect())
                        .unwrap_or_default();
                    let next_href = json
                        .get("next_href")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    return Ok(PaginatedTracks {
                        items,
                        next_href,
                        total: None,
                    });
                }
            }

            // 2. Fallback to OsaMusiz Backend Server proxy (which manages shared Client Credentials securely)
            if let Some(base) = self.backend_base() {
                let mut url = format!(
                    "{}/api/v1/search/tracks?q={}&limit={}",
                    base,
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    limit.min(50)
                );
                if let Some(ref nh) = next {
                    url.push_str("&next_href=");
                    url.push_str(
                        &url::form_urlencoded::byte_serialize(nh.as_bytes()).collect::<String>(),
                    );
                }
                if let Ok(resp) = self.http.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            let items = json
                                .get("collection")
                                .and_then(|c| c.as_array())
                                .map(|arr| arr.iter().filter_map(Self::map_sc_track).collect())
                                .unwrap_or_default();
                            let next_href = json
                                .get("next_href")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            return Ok(PaginatedTracks {
                                items,
                                next_href,
                                total: None,
                            });
                        }
                    }
                }
            }

            Ok(PaginatedTracks {
                items: vec![],
                next_href: None,
                total: Some(0),
            })
        })
    }

    fn search_artists<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Artist>> {
        let q = query.to_string();
        Box::pin(async move {
            let settings = self.db.get_settings();
            if !settings.enable_online_music {
                return Ok(vec![]);
            }
            if let Ok(Some(token)) = self.get_valid_access_token().await {
                let url = format!(
                    "{}/users?q={}&limit={}&linked_partitioning=1",
                    SC_API_BASE,
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    limit.min(25)
                );
                if let Ok(resp) = self
                    .http
                    .get(&url)
                    .header("Authorization", format!("OAuth {}", token))
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            let items = json
                                .get("collection")
                                .and_then(|c| c.as_array())
                                .map(|arr| arr.iter().filter_map(Self::map_sc_artist).collect())
                                .unwrap_or_default();
                            return Ok(items);
                        }
                    }
                }
            }
            if let Some(base) = self.backend_base() {
                let url = format!(
                    "{}/api/v1/search/artists?q={}&limit={}",
                    base,
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    limit.min(25)
                );
                if let Ok(resp) = self.http.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            let items = json
                                .get("collection")
                                .and_then(|c| c.as_array())
                                .map(|arr| arr.iter().filter_map(Self::map_sc_artist).collect())
                                .unwrap_or_default();
                            return Ok(items);
                        }
                    }
                }
            }
            Ok(vec![])
        })
    }

    fn search_albums<'a>(&'a self, _query: &'a str, _limit: usize) -> BoxFuture<'a, Vec<Album>> {
        Box::pin(async move { Ok(vec![]) })
    }

    fn search_playlists<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Playlist>> {
        let q = query.to_string();
        Box::pin(async move {
            let settings = self.db.get_settings();
            if !settings.enable_online_music {
                return Ok(vec![]);
            }
            if let Ok(Some(token)) = self.get_valid_access_token().await {
                let url = format!(
                    "{}/playlists?q={}&limit={}&linked_partitioning=1",
                    SC_API_BASE,
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    limit.min(25)
                );
                if let Ok(resp) = self
                    .http
                    .get(&url)
                    .header("Authorization", format!("OAuth {}", token))
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            let items = json
                                .get("collection")
                                .and_then(|c| c.as_array())
                                .map(|arr| arr.iter().filter_map(Self::map_sc_playlist).collect())
                                .unwrap_or_default();
                            return Ok(items);
                        }
                    }
                }
            }
            if let Some(base) = self.backend_base() {
                let url = format!(
                    "{}/api/v1/search/playlists?q={}&limit={}",
                    base,
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    limit.min(25)
                );
                if let Ok(resp) = self.http.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            let items = json
                                .get("collection")
                                .and_then(|c| c.as_array())
                                .map(|arr| arr.iter().filter_map(Self::map_sc_playlist).collect())
                                .unwrap_or_default();
                            return Ok(items);
                        }
                    }
                }
            }
            Ok(vec![])
        })
    }

    fn get_track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Track>> {
        let sc_id = id.trim_start_matches("sc_").to_string();
        Box::pin(async move {
            if let Ok(Some(token)) = self.get_valid_access_token().await {
                let url = format!("{}/tracks/{}", SC_API_BASE, sc_id);
                if let Ok(resp) = self
                    .http
                    .get(&url)
                    .header("Authorization", format!("OAuth {}", token))
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            return Ok(Self::map_sc_track(&json));
                        }
                    }
                }
            }
            if let Some(base) = self.backend_base() {
                let url = format!("{}/api/v1/tracks/{}", base, sc_id);
                if let Ok(resp) = self.http.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            return Ok(Self::map_sc_track(&json));
                        }
                    }
                }
            }
            Ok(None)
        })
    }

    fn get_artist<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Option<Artist>> {
        Box::pin(async move { Ok(None) })
    }

    fn get_album<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Option<Album>> {
        Box::pin(async move { Ok(None) })
    }

    fn get_playback_source<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, PlaybackSource> {
        let track = track.clone();
        Box::pin(async move {
            if track.availability == TrackAvailability::Blocked {
                return Ok(PlaybackSource::WidgetOnly {
                    permalink_url: track
                        .permalink_url
                        .unwrap_or_else(|| "https://soundcloud.com".to_string()),
                });
            }

            let is_preview = track.availability == TrackAvailability::Preview;

            if let Ok(Some(token)) = self.get_valid_access_token().await {
                let streams_url = format!("{}/tracks/{}/streams", SC_API_BASE, track.source_id);
                let resp = self
                    .http
                    .get(&streams_url)
                    .header("Authorization", format!("OAuth {}", token))
                    .send()
                    .await
                    .map_err(|e| format!("Failed to fetch SoundCloud streams: {e}"))?;

                if resp.status().is_success() {
                    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
                    // Prefer progressive MP3 stream for direct Symphonia streaming
                    if let Some(mp3_url) = json
                        .get("http_mp3_128_url")
                        .and_then(|v| v.as_str())
                        .or_else(|| json.get("preview_mp3_128_url").and_then(|v| v.as_str()))
                    {
                        return Ok(PlaybackSource::HttpStream {
                            url: mp3_url.to_string(),
                            headers: vec![(
                                "Authorization".to_string(),
                                format!("OAuth {}", token),
                            )],
                            is_preview,
                        });
                    }
                }
            }

            // If direct stream URL is unavailable (e.g., restricted track or unauthenticated), use authorized SoundCloud link/widget
            Ok(PlaybackSource::WidgetOnly {
                permalink_url: track
                    .permalink_url
                    .unwrap_or_else(|| "https://soundcloud.com".to_string()),
            })
        })
    }
}
