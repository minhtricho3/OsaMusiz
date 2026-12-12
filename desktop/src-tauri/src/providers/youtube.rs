use crate::database::Database;
use crate::models::{
    Album, Artist, PaginatedTracks, PlaybackSource, Playlist, SourceType, Track, TrackAvailability,
};
use crate::providers::{BoxFuture, MusicProvider};
use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

const YT_API_BASE: &str = "https://www.googleapis.com/youtube/v3";

/// Official YouTube Music provider using YouTube Data API v3 for search/metadata
/// and the official YouTube IFrame Player API for authorized playback.
pub struct YouTubeMusicProvider {
    db: Arc<Database>,
    http: Client,
}

impl YouTubeMusicProvider {
    pub fn new(db: Arc<Database>) -> Arc<Self> {
        let http = Client::builder()
            .user_agent("OsaMusiz/1.0")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("Failed to build YouTube HTTP client");
        Arc::new(Self { db, http })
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

    /// Parses ISO-8601 duration strings like "PT3M45S" or "PT1H2M10S" into milliseconds.
    fn parse_iso8601_duration(iso: &str) -> u64 {
        let s = iso.trim_start_matches("PT");
        let mut num = 0u64;
        let mut total_secs = 0u64;
        for ch in s.chars() {
            if let Some(d) = ch.to_digit(10) {
                num = num * 10 + d as u64;
            } else {
                match ch {
                    'H' => {
                        total_secs += num * 3600;
                        num = 0;
                    }
                    'M' => {
                        total_secs += num * 60;
                        num = 0;
                    }
                    'S' => {
                        total_secs += num;
                        num = 0;
                    }
                    _ => {
                        num = 0;
                    }
                }
            }
        }
        total_secs * 1000
    }

    fn map_items(json: &Value, durations: &HashMap<String, u64>) -> PaginatedTracks {
        let next_href = json
            .get("nextPageToken")
            .and_then(|v| v.as_str())
            .map(|t| format!("yt_page:{}", t));

        let items = json
            .get("items")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let video_id = item
                            .get("id")
                            .and_then(|id| id.get("videoId").or(Some(id)))
                            .and_then(|v| v.as_str())?
                            .to_string();
                        let snippet = item.get("snippet")?;
                        let title = html_unescape(
                            snippet
                                .get("title")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Untitled"),
                        );
                        let artist = html_unescape(
                            snippet
                                .get("channelTitle")
                                .and_then(|v| v.as_str())
                                .unwrap_or("YouTube Music"),
                        );
                        let thumbs = snippet.get("thumbnails");
                        let artwork_url = thumbs
                            .and_then(|t| t.get("high").or_else(|| t.get("medium")).or_else(|| t.get("default")))
                            .and_then(|t| t.get("url"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let duration_ms = durations
                            .get(&video_id)
                            .copied()
                            .or_else(|| {
                                item.get("contentDetails")
                                    .and_then(|c| c.get("duration"))
                                    .and_then(|v| v.as_str())
                                    .map(Self::parse_iso8601_duration)
                            })
                            .unwrap_or(0);

                        Some(Track {
                            id: format!("yt_{}", video_id),
                            title,
                            artist,
                            album: "YouTube Music".to_string(),
                            duration_ms,
                            source_type: SourceType::YouTube,
                            source_id: video_id.clone(),
                            file_path: None,
                            artwork_path: None,
                            artwork_url,
                            genre: Some("Music".to_string()),
                            permalink_url: Some(format!(
                                "https://music.youtube.com/watch?v={}",
                                video_id
                            )),
                            availability: TrackAvailability::Playable,
                            is_favorite: false,
                            play_count: 0,
                            added_at: Utc::now().timestamp(),
                            last_played_at: None,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        PaginatedTracks {
            items,
            next_href,
            total: None,
        }
    }

    async fn fetch_durations(&self, api_key: &str, ids: &[String]) -> HashMap<String, u64> {
        let mut map = HashMap::new();
        if ids.is_empty() {
            return map;
        }
        let url = format!(
            "{}/videos?part=contentDetails&id={}&key={}",
            YT_API_BASE,
            ids.join(","),
            url::form_urlencoded::byte_serialize(api_key.as_bytes()).collect::<String>()
        );
        if let Ok(resp) = self.http.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<Value>().await {
                    if let Some(arr) = json.get("items").and_then(|v| v.as_array()) {
                        for it in arr {
                            if let (Some(id), Some(dur)) = (
                                it.get("id").and_then(|v| v.as_str()),
                                it.get("contentDetails")
                                    .and_then(|c| c.get("duration"))
                                    .and_then(|v| v.as_str()),
                            ) {
                                map.insert(id.to_string(), Self::parse_iso8601_duration(dur));
                            }
                        }
                    }
                }
            }
        }
        map
    }
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

impl MusicProvider for YouTubeMusicProvider {
    fn name(&self) -> &'static str {
        "youtube"
    }

    fn search_tracks<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
        next_href: Option<&'a str>,
    ) -> BoxFuture<'a, PaginatedTracks> {
        let q = query.to_string();
        let page_token = next_href.map(|s| s.trim_start_matches("yt_page:").to_string());
        Box::pin(async move {
            let settings = self.db.get_settings();
            if !settings.enable_online_music {
                return Ok(PaginatedTracks {
                    items: vec![],
                    next_href: None,
                    total: Some(0),
                });
            }

            // 1. Direct official YouTube Data API v3 if user configured a free API key
            let api_key = settings.youtube_api_key.trim().to_string();
            if !api_key.is_empty() {
                let mut url = format!(
                    "{}/search?part=snippet&type=video&videoCategoryId=10&maxResults={}&q={}&key={}",
                    YT_API_BASE,
                    limit.clamp(1, 25),
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    url::form_urlencoded::byte_serialize(api_key.as_bytes()).collect::<String>(),
                );
                if let Some(ref pt) = page_token {
                    url.push_str("&pageToken=");
                    url.push_str(
                        &url::form_urlencoded::byte_serialize(pt.as_bytes()).collect::<String>(),
                    );
                }

                if let Ok(resp) = self.http.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            let ids: Vec<String> = json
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
                            let durations = self.fetch_durations(&api_key, &ids).await;
                            return Ok(Self::map_items(&json, &durations));
                        }
                    }
                }
            }

            // 2. Fallback to OsaMusiz Backend Server YouTube Data API v3 proxy
            if let Some(base) = self.backend_base() {
                let mut url = format!(
                    "{}/api/v1/youtube/search?q={}&limit={}",
                    base,
                    url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>(),
                    limit.clamp(1, 25),
                );
                if let Some(ref pt) = page_token {
                    url.push_str("&page_token=");
                    url.push_str(
                        &url::form_urlencoded::byte_serialize(pt.as_bytes()).collect::<String>(),
                    );
                }
                if let Ok(resp) = self.http.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            return Ok(Self::map_items(&json, &HashMap::new()));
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

    fn search_artists<'a>(&'a self, _query: &'a str, _limit: usize) -> BoxFuture<'a, Vec<Artist>> {
        Box::pin(async move { Ok(vec![]) })
    }

    fn search_albums<'a>(&'a self, _query: &'a str, _limit: usize) -> BoxFuture<'a, Vec<Album>> {
        Box::pin(async move { Ok(vec![]) })
    }

    fn search_playlists<'a>(&'a self, _query: &'a str, _limit: usize) -> BoxFuture<'a, Vec<Playlist>> {
        Box::pin(async move { Ok(vec![]) })
    }

    fn get_track<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Option<Track>> {
        Box::pin(async move { Ok(None) })
    }

    fn get_artist<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Option<Artist>> {
        Box::pin(async move { Ok(None) })
    }

    fn get_album<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Option<Album>> {
        Box::pin(async move { Ok(None) })
    }

    fn get_playback_source<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, PlaybackSource> {
        let url = track
            .permalink_url
            .clone()
            .unwrap_or_else(|| format!("https://music.youtube.com/watch?v={}", track.source_id));
        Box::pin(async move { Ok(PlaybackSource::WidgetOnly { permalink_url: url }) })
    }
}
