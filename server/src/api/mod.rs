use crate::cache::MetadataCache;
use crate::database::{LoginError, ServerDatabase, UserPublic};
use crate::mail::SmtpMailer;
use crate::soundcloud::SoundCloudClient;
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect},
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
    pub mailer: SmtpMailer,
    pub rate_limiter: RateLimiter,
    pub http: reqwest::Client,
    pub youtube_api_key: String,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub public_server_url: String,
    pub pending_google: Mutex<HashMap<String, (String, UserPublic, Instant)>>,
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
    pub totp_code: Option<String>,
}

#[derive(Deserialize)]
pub struct ChangeUsernameRequest {
    pub new_username: String,
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Deserialize)]
pub struct RequestEmailChange {
    pub new_email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct CodeRequest {
    pub code: String,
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

#[derive(Deserialize)]
pub struct GoogleStartQuery {
    pub state: String,
}

#[derive(Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

pub fn build_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        // Auth
        .route("/api/v1/auth/register", post(register))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/auth/google/start", get(google_start))
        .route("/api/v1/auth/google/callback", get(google_callback))
        .route("/api/v1/auth/google/poll", get(google_poll))
        // Account Management (Profile, Password, SMTP Email Change, 2FA)
        .route("/api/v1/account/username", post(change_username))
        .route("/api/v1/account/password", post(change_password))
        .route("/api/v1/account/email/request", post(request_email_change))
        .route("/api/v1/account/email/confirm", post(confirm_email_change))
        .route("/api/v1/account/2fa/setup", post(setup_2fa))
        .route("/api/v1/account/2fa/enable", post(enable_2fa))
        .route("/api/v1/account/2fa/disable", post(disable_2fa))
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
        "google_auth_configured": !state.google_client_id.trim().is_empty() && !state.google_client_secret.trim().is_empty(),
        "smtp_configured": state.mailer.is_configured(),
        "soundcloud_configured": state.sc.is_configured(),
        "youtube_configured": !state.youtube_api_key.trim().is_empty(),
        "cache_entries": state.cache.len()
    }))
}

async fn google_start(
    State(state): State<Arc<ServerState>>,
    Query(q): Query<GoogleStartQuery>,
) -> impl IntoResponse {
    let cid = state.google_client_id.trim();
    if cid.is_empty() || state.google_client_secret.trim().is_empty() {
        return Html(
            "<html><body style='background:#080808;color:#ff8080;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Google Sign-In is not configured on this server (missing GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET).</h2></body></html>",
        )
        .into_response();
    }
    let redirect_uri = format!(
        "{}/api/v1/auth/google/callback",
        state.public_server_url.trim_end_matches('/')
    );
    let url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&state={}&prompt=select_account",
        url::form_urlencoded::byte_serialize(cid.as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(redirect_uri.as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(q.state.as_bytes()).collect::<String>(),
    );
    Redirect::temporary(&url).into_response()
}

async fn google_callback(
    State(state): State<Arc<ServerState>>,
    Query(q): Query<GoogleCallbackQuery>,
) -> impl IntoResponse {
    if let Some(err) = q.error {
        return Html(format!(
            "<html><body style='background:#080808;color:#ff8080;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Google sign-in cancelled: {}</h2></body></html>",
            err
        ));
    }
    let (Some(code), Some(st_id)) = (q.code, q.state) else {
        return Html(
            "<html><body style='background:#080808;color:#ff8080;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Invalid Google callback parameters.</h2></body></html>"
                .to_string(),
        );
    };

    let redirect_uri = format!(
        "{}/api/v1/auth/google/callback",
        state.public_server_url.trim_end_matches('/')
    );

    let token_resp = state
        .http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code.as_str()),
            ("client_id", state.google_client_id.trim()),
            ("client_secret", state.google_client_secret.trim()),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await;

    let access_token = match token_resp {
        Ok(r) if r.status().is_success() => r
            .json::<Value>()
            .await
            .ok()
            .and_then(|j| j.get("access_token").and_then(|v| v.as_str()).map(|s| s.to_string())),
        _ => None,
    };

    let Some(g_token) = access_token else {
        return Html(
            "<html><body style='background:#080808;color:#ff8080;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Failed to exchange Google OAuth code. Check Redirect URI in Google Cloud Console.</h2></body></html>"
                .to_string(),
        );
    };

    let info_resp = state
        .http
        .get("https://www.googleapis.com/oauth2/v3/userinfo")
        .header("Authorization", format!("Bearer {}", g_token))
        .send()
        .await;

    let info = match info_resp {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };

    let Some(profile) = info else {
        return Html(
            "<html><body style='background:#080808;color:#ff8080;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Failed to fetch Google user profile.</h2></body></html>"
                .to_string(),
        );
    };

    let email = profile.get("email").and_then(|v| v.as_str()).unwrap_or("");
    let name = profile.get("name").and_then(|v| v.as_str()).unwrap_or("");

    match state.db.login_or_register_google(email, name) {
        Ok((session_token, user)) => {
            let mut guard = state.pending_google.lock();
            let now = Instant::now();
            guard.retain(|_, (_, _, ts)| now.duration_since(*ts) < Duration::from_secs(180));
            guard.insert(st_id, (session_token, user.clone(), now));
            Html(format!(
                "<html><body style='background:#080808;color:#D8F5C4;font-family:sans-serif;display:flex;flex-direction:column;align-items:center;justify-content:center;height:100vh;text-align:center'><h2>Welcome to OsaMusiz, {}!</h2><p style='color:#A0A0A0'>You are signed in with Google. You can close this browser tab now.</p></body></html>",
                user.username
            ))
        }
        Err(e) => Html(format!(
            "<html><body style='background:#080808;color:#ff8080;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh'><h2>Sign-in error: {}</h2></body></html>",
            e
        )),
    }
}

async fn google_poll(
    State(state): State<Arc<ServerState>>,
    Query(q): Query<GoogleStartQuery>,
) -> impl IntoResponse {
    let mut guard = state.pending_google.lock();
    let now = Instant::now();
    guard.retain(|_, (_, _, ts)| now.duration_since(*ts) < Duration::from_secs(180));
    if let Some((token, user, _)) = guard.remove(&q.state) {
        (
            StatusCode::OK,
            Json(json!({ "status": "ready", "token": token, "user": user })),
        )
    } else {
        (StatusCode::OK, Json(json!({ "status": "pending" })))
    }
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
    match state
        .db
        .login(&body.identifier, &body.password, body.totp_code.as_deref())
    {
        Ok((token, user)) => (StatusCode::OK, Json(json!({ "token": token, "user": user }))),
        Err(LoginError::Requires2FA) => (
            StatusCode::FORBIDDEN,
            Json(json!({ "requires_2fa": true, "error": "Please enter your 6-digit 2FA code" })),
        ),
        Err(LoginError::Invalid(e)) => (StatusCode::UNAUTHORIZED, Json(json!({ "error": e }))),
    }
}

async fn change_username(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<ChangeUsernameRequest>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    match state.db.change_username(&user.id, &body.new_username) {
        Ok(updated) => (StatusCode::OK, Json(json!({ "user": updated }))),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

async fn change_password(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordRequest>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    match state
        .db
        .change_password(&user.id, &body.current_password, &body.new_password)
    {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

async fn request_email_change(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<RequestEmailChange>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    let code = match state
        .db
        .create_email_verification(&user.id, &body.new_email, &body.password)
    {
        Ok(c) => c,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    };
    match state
        .mailer
        .send_email_verification(&body.new_email, &user.username, &code)
        .await
    {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "message": "Verification code sent to your new email" })),
        ),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e }))),
    }
}

async fn confirm_email_change(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<CodeRequest>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    match state.db.confirm_email_verification(&user.id, &body.code) {
        Ok(updated) => (StatusCode::OK, Json(json!({ "user": updated }))),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

async fn setup_2fa(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    match state.db.setup_2fa(&user.id) {
        Ok((secret, otpauth_url)) => (
            StatusCode::OK,
            Json(json!({ "secret": secret, "otpauth_url": otpauth_url })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

async fn enable_2fa(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<CodeRequest>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    match state.db.enable_2fa(&user.id, &body.code) {
        Ok(updated) => (StatusCode::OK, Json(json!({ "user": updated }))),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

async fn disable_2fa(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<CodeRequest>,
) -> impl IntoResponse {
    let user = match require_user(&state, &headers) {
        Ok(u) => u,
        Err(resp) => return resp,
    };
    match state.db.disable_2fa(&user.id, &body.code) {
        Ok(updated) => (StatusCode::OK, Json(json!({ "user": updated }))),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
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
            Ok(mut val) => {
                // Enrich search items with real video durations via /videos?part=contentDetails
                let ids: Vec<String> = val
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|it| {
                                it.get("id")
                                    .and_then(|id| id.get("videoId"))
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                if !ids.is_empty() {
                    let dur_url = format!(
                        "https://www.googleapis.com/youtube/v3/videos?part=contentDetails&id={}&key={}",
                        ids.join(","),
                        url::form_urlencoded::byte_serialize(key.as_bytes()).collect::<String>()
                    );
                    if let Ok(dresp) = state.http.get(&dur_url).send().await {
                        if dresp.status().is_success() {
                            if let Ok(djson) = dresp.json::<Value>().await {
                                let mut dur_map: HashMap<String, Value> = HashMap::new();
                                if let Some(darr) = djson.get("items").and_then(|v| v.as_array()) {
                                    for dit in darr {
                                        if let (Some(id), Some(cd)) = (
                                            dit.get("id").and_then(|v| v.as_str()),
                                            dit.get("contentDetails"),
                                        ) {
                                            dur_map.insert(id.to_string(), cd.clone());
                                        }
                                    }
                                }
                                if let Some(arr) =
                                    val.get_mut("items").and_then(|v| v.as_array_mut())
                                {
                                    for it in arr.iter_mut() {
                                        if let Some(vid) = it
                                            .get("id")
                                            .and_then(|id| id.get("videoId"))
                                            .and_then(|v| v.as_str())
                                            .map(|s| s.to_string())
                                        {
                                            if let Some(cd) = dur_map.get(&vid) {
                                                if let Some(obj) = it.as_object_mut() {
                                                    obj.insert(
                                                        "contentDetails".to_string(),
                                                        cd.clone(),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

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
