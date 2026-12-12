mod api;
mod auth;
mod cache;
mod database;
mod mail;
mod soundcloud;

use crate::api::{build_router, RateLimiter, ServerState};
use crate::auth::SoundCloudAuthManager;
use crate::cache::MetadataCache;
use crate::database::ServerDatabase;
use crate::mail::SmtpMailer;
use crate::soundcloud::SoundCloudClient;
use reqwest::Client;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| {
        let port = std::env::var("SERVER_PORT")
            .or_else(|_| std::env::var("PORT"))
            .unwrap_or_else(|_| "8787".to_string());
        format!("0.0.0.0:{port}")
    });
    let db_path = std::env::var("DATABASE_PATH").unwrap_or_else(|_| "osamusiz_server.db".to_string());
    let client_id = std::env::var("SOUNDCLOUD_CLIENT_ID").unwrap_or_default();
    let client_secret = std::env::var("SOUNDCLOUD_CLIENT_SECRET").unwrap_or_default();
    let youtube_api_key = std::env::var("YOUTUBE_API_KEY").unwrap_or_default();
    let google_client_id = std::env::var("GOOGLE_CLIENT_ID").unwrap_or_default();
    let google_client_secret = std::env::var("GOOGLE_CLIENT_SECRET").unwrap_or_default();
    let public_server_url = std::env::var("PUBLIC_SERVER_URL")
        .unwrap_or_else(|_| format!("http://{bind_addr}"));
    let cache_ttl: u64 = std::env::var("CACHE_TTL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let rate_limit: usize = std::env::var("RATE_LIMIT_PER_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);

    let db = Arc::new(ServerDatabase::open(&db_path).expect("Failed to open server database"));

    let http = Client::builder()
        .user_agent("OsaMusiz-Server/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .expect("Failed to build HTTP client");

    let auth = Arc::new(SoundCloudAuthManager::new(
        client_id,
        client_secret,
        http.clone(),
    ));
    let cache = Arc::new(MetadataCache::new(cache_ttl, 500));
    let sc = Arc::new(SoundCloudClient::new(http.clone(), auth, Arc::clone(&cache)));

    let state = Arc::new(ServerState {
        sc,
        cache,
        db,
        mailer: SmtpMailer::from_env(),
        rate_limiter: RateLimiter::new(rate_limit),
        http,
        youtube_api_key,
        google_client_id,
        google_client_secret,
        public_server_url,
        pending_google: parking_lot::Mutex::new(std::collections::HashMap::new()),
    });

    let app = build_router(state).layer(
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any),
    );

    let addr: SocketAddr = bind_addr
        .parse()
        .expect("Invalid BIND_ADDR (expected host:port)");
    println!("OsaMusiz Backend Server listening on http://{addr}");
    println!("Database: {db_path}");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("Server error");
}
