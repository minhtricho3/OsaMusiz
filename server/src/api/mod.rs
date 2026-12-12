use crate::cache::MetadataCache;
use crate::soundcloud::SoundCloudClient;
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct ServerState {
    pub sc: Arc<SoundCloudClient>,
    pub cache: Arc<MetadataCache>,
    pub rate_limiter: RateLimiter,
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
}

pub fn build_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/search/tracks", get(search_tracks))
        .route("/api/v1/search/artists", get(search_artists))
        .route("/api/v1/search/playlists", get(search_playlists))
        .route("/api/v1/tracks/{id}", get(get_track))
        .with_state(state)
}

async fn health(State(state): State<Arc<ServerState>>) -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "osamusiz-server",
        "version": "1.0.0",
        "soundcloud_configured": state.sc.is_configured(),
        "cache_entries": state.cache.len()
    }))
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
