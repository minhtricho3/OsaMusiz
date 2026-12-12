use crate::cache::MetadataCache;
use crate::database::{ServerDatabase, UserPublic};
use crate::soundcloud::SoundCloudClient;
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct ServerState {
    pub sc: Arc<SoundCloudClient>,
    pub cache: Arc<MetadataCache>,
    pub db: Arc<ServerDatabase>,
    pub rate_limiter: RateLimiter,
    pub http: reqwest::Client,
    pub youtube_api_key: String,
}

pub struct RateLimiter {
    limit_per_min: usize,
    hits: Mutex<HashMap<String, Vec<Instant>>>,
}

impl RateLimiter {
    pub fn new(limit_per_min: usize) -> Self {
        Self {
            limit_per_min: limit_per_min.max(10),
            hits: Mutex::new(HashMap::new()),
        }
    }

    pub fn allow(&self, ip: &str) -> bool {
        let mut guard = self.hits.lock();
        let now = Instant::now();
        let window = Duration::from_secs(60);
        let entry = guard.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < window);
        if entry.len() >= self.limit_per_min {
            return false;
        }
        entry.push(now);
        true
    }
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub limit: Option<usize>,
    pub next_href: Option<String>,
    pub page_token: Option<String>,
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct SyncPushRequest {
    pub favorites: Value,
    pub playlists: Value,
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get("authorization")?.to_str().ok()?;
    let trimmed = raw.trim();
    trimmed
        .strip_prefix("Bearer ")
        .or_else(|| trimmed.strip_prefix("bearer "))
        .map(|s| s.trim().to_string())
}

fn require_user(state: &ServerState, headers: &HeaderMap) -> Result<UserPublic, (StatusCode, Json<Value>)> {
    let Some(token) = extract_bearer(headers) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Missing Authorization Bearer token" })),
        ));
    };
    state.db.verify_session(&token).ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Session expired or invalid" })),
        )
    })
}

pub fn build_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        // Auth
        .route("/api/v1/auth/register", post(register))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/auth/logout", post(logout))
        // Cloud Sync
        .route("/api/v1/sync", get(sync_pull).post(sync_push))
        // Music Search Proxies
        .route("/api/v1/search/tracks", get(search_tracks))
        .route("/api/v1/search/artists", get(search_artists))
        .route("/api/v1/search/playlists", get(search_playlists))
        .route("/api/v1/tracks/{id}", get(get_track))
        .route("/api/v1/youtube/search", get(search_youtube))
        .with_state(state)
}

async fn health(State(state): State<Arc<ServerState>>) -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "osamusiz-server",
        "version": "1.0.0",
        "auth_enabled": true,
        "soundcloud_configured": state.sc.is_configured(),
        "youtube_configured": !state.youtube_api_key.trim().is_empty(),
        "cache_entries": state.cache.len()
    }))
}

async fn register(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<RegisterRequest>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }
    match state.db.register(&body.username, &body.email, &body.password) {
        Ok((token, user)) => (
            StatusCode::CREATED,
            Json(json!({ "token": token, "user": user })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

async fn login(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginRequest>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }
    match state.db.login(&body.identifier, &body.password) {
        Ok((token, user)) => (StatusCode::OK, Json(json!({ "token": token, "user": user }))),
        Err(e) => (StatusCode::UNAUTHORIZED, Json(json!({ "error": e }))),
    }
}

async fn me(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    match require_user(&state, &headers) {
        Ok(user) => (StatusCode::OK, Json(json!({ "user": user }))),
        Err(resp) => resp,
    }
}

async fn logout(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Some(token) = extract_bearer(&headers) {
        state.db.revoke_session(&token);
    }
    (StatusCode::OK, Json(json!({ "ok": true })))
}

async fn sync_push(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<SyncPushRequest>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let fav_str = body.favorites.to_string();
    let pl_str = body.playlists.to_string();
    match (
        state.db.save_sync_data(&user.id, "favorites", &fav_str),
        state.db.save_sync_data(&user.id, "playlists", &pl_str),
    ) {
        (Ok(ts), Ok(_)) => (StatusCode::OK, Json(json!({ "ok": true, "updated_at": ts }))),
        (Err(e), _) | (_, Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        ),
    }
}

async fn sync_pull(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let favorites: Value = state
        .db
        .load_sync_data(&user.id, "favorites")
        .and_then(|(s, _)| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!([]));
    let playlists: Value = state
        .db
        .load_sync_data(&user.id, "playlists")
        .and_then(|(s, _)| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!([]));
    (
        StatusCode::OK,
        Json(json!({ "favorites": favorites, "playlists": playlists })),
    )
}

async fn search_youtube(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<SearchQuery>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }
    let key = state.youtube_api_key.trim();
    if key.is_empty() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "YOUTUBE_API_KEY not configured on server" })),
        );
    }
    let q = params.q.unwrap_or_default();
    if q.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing search query 'q'" })),
        );
    }
    let limit = params.limit.unwrap_or(20).clamp(1, 25);
    let cache_key = format!(
        "yt:{}:{}:{}",
        q.trim(),
        limit,
        params.page_token.as_deref().unwrap_or("")
    );
    if let Some(hit) = state.cache.get(&cache_key) {
        return (StatusCode::OK, Json(hit));
    }

    let mut url = format!(
        "https://www.googleapis.com/youtube/v3/search?part=snippet&type=video&videoCategoryId=10&maxResults={}&q={}&key={}",
        limit,
        url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(key.as_bytes()).collect::<String>(),
    );
    if let Some(ref pt) = params.page_token {
        url.push_str("&pageToken=");
        url.push_str(&url::form_urlencoded::byte_serialize(pt.as_bytes()).collect::<String>());
    }

    match state.http.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
            Ok(val) => {
                state.cache.insert(cache_key, val.clone());
                (StatusCode::OK, Json(val))
            }
            Err(e) => (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "error": e.to_string() })),
            ),
        },
        Ok(resp) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": format!("YouTube API returned {}", resp.status()) })),
        ),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": e.to_string() })),
        ),
    }
}

async fn search_tracks(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<SearchQuery>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }

    let q = params.q.unwrap_or_default();
    if q.trim().is_empty() && params.next_href.is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing search query 'q' or 'next_href'" })),
        );
    }

    match state
        .sc
        .search_tracks(&q, params.limit.unwrap_or(20), params.next_href.as_deref())
        .await
    {
        Ok(val) => (StatusCode::OK, Json(val)),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e }))),
    }
}

async fn search_artists(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<SearchQuery>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }
    let q = params.q.unwrap_or_default();
    if q.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing search query 'q'" })),
        );
    }
    match state.sc.search_artists(&q, params.limit.unwrap_or(10)).await {
        Ok(val) => (StatusCode::OK, Json(val)),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e }))),
    }
}

async fn search_playlists(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<SearchQuery>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }
    let q = params.q.unwrap_or_default();
    if q.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing search query 'q'" })),
        );
    }
    match state
        .sc
        .search_playlists(&q, params.limit.unwrap_or(10))
        .await
    {
        Ok(val) => (StatusCode::OK, Json(val)),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e }))),
    }
}

async fn get_track(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !state.rate_limiter.allow(&addr.ip().to_string()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded" })),
        );
    }
    match state.sc.get_track(&id).await {
        Ok(val) => (StatusCode::OK, Json(val)),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e }))),
    }
}
