mod api;
mod auth;
mod cache;
mod soundcloud;

use crate::api::{build_router, RateLimiter, ServerState};
use crate::auth::SoundCloudAuthManager;
use crate::cache::MetadataCache;
use crate::soundcloud::SoundCloudClient;
use reqwest::Client;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let client_id = std::env::var("SOUNDCLOUD_CLIENT_ID").unwrap_or_default();
    let client_secret = std::env::var("SOUNDCLOUD_CLIENT_SECRET").unwrap_or_default();
    let cache_ttl: u64 = std::env::var("CACHE_TTL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let rate_limit: usize = std::env::var("RATE_LIMIT_PER_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);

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
    let sc = Arc::new(SoundCloudClient::new(http, auth, Arc::clone(&cache)));

    let state = Arc::new(ServerState {
        sc,
        cache,
        rate_limiter: RateLimiter::new(rate_limit),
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
    println!("Note: Put behind Caddy/Nginx with HTTPS in production.");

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
