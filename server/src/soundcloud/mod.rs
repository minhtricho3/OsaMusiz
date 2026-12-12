use crate::auth::SoundCloudAuthManager;
use crate::cache::MetadataCache;
use reqwest::Client;
use serde_json::Value;
use std::sync::Arc;

const SC_API_BASE: &str = "https://api.soundcloud.com";

pub struct SoundCloudClient {
    http: Client,
    auth: Arc<SoundCloudAuthManager>,
    cache: Arc<MetadataCache>,
}

impl SoundCloudClient {
    pub fn new(http: Client, auth: Arc<SoundCloudAuthManager>, cache: Arc<MetadataCache>) -> Self {
        Self { http, auth, cache }
    }

    pub fn is_configured(&self) -> bool {
        self.auth.is_configured()
    }

    async fn fetch_cached(&self, cache_key: String, url: String) -> Result<Value, String> {
        if let Some(hit) = self.cache.get(&cache_key) {
            return Ok(hit);
        }
        let token = self.auth.get_access_token().await?;
        let resp = self
            .http
            .get(&url)
            .header("Authorization", format!("OAuth {}", token))
            .send()
            .await
            .map_err(|e| format!("Upstream SoundCloud error: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("SoundCloud API returned {}", resp.status()));
        }
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;
        self.cache.insert(cache_key, json.clone());
        Ok(json)
    }

    pub async fn search_tracks(
        &self,
        query: &str,
        limit: usize,
        next_href: Option<&str>,
    ) -> Result<Value, String> {
        let url = if let Some(nh) = next_href {
            // Security validation: only proxy official api.soundcloud.com next_href URLs
            if !nh.starts_with(SC_API_BASE) {
                return Err("Invalid next_href origin".to_string());
            }
            nh.to_string()
        } else {
            format!(
                "{}/tracks?q={}&limit={}&linked_partitioning=1&access=playable,preview,blocked",
                SC_API_BASE,
                url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>(),
                limit.clamp(1, 50)
            )
        };
        let key = format!("tracks:{}", url);
        self.fetch_cached(key, url).await
    }

    pub async fn search_artists(&self, query: &str, limit: usize) -> Result<Value, String> {
        let url = format!(
            "{}/users?q={}&limit={}&linked_partitioning=1",
            SC_API_BASE,
            url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>(),
            limit.clamp(1, 30)
        );
        self.fetch_cached(format!("artists:{}", url), url).await
    }

    pub async fn search_playlists(&self, query: &str, limit: usize) -> Result<Value, String> {
        let url = format!(
            "{}/playlists?q={}&limit={}&linked_partitioning=1",
            SC_API_BASE,
            url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>(),
            limit.clamp(1, 30)
        );
        self.fetch_cached(format!("playlists:{}", url), url).await
    }

    pub async fn get_track(&self, id: &str) -> Result<Value, String> {
        if !id.chars().all(|c| c.is_ascii_digit()) {
            return Err("Invalid SoundCloud track ID".to_string());
        }
        let url = format!("{}/tracks/{}", SC_API_BASE, id);
        self.fetch_cached(format!("track:{}", id), url).await
    }
}
