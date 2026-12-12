use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use parking_lot::Mutex;

const DEFAULT_DISCORD_APP_ID: &str = "1561339119617974362";

struct DiscordInner {
    client: Option<DiscordIpcClient>,
    connected: bool,
    enabled: bool,
}

pub struct DiscordRpc {
    inner: Mutex<DiscordInner>,
    app_id: String,
}

impl DiscordRpc {
    pub fn new(enabled: bool) -> Self {
        let app_id = std::env::var("OSAMUSIZ_DISCORD_CLIENT_ID")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_DISCORD_APP_ID.to_string());
        Self {
            inner: Mutex::new(DiscordInner {
                client: None,
                connected: false,
                enabled,
            }),
            app_id,
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut inner = self.inner.lock();
        inner.enabled = enabled;
        if !enabled {
            if let Some(ref mut c) = inner.client {
                let _ = c.clear_activity();
                let _ = c.close();
            }
            inner.client = None;
            inner.connected = false;
        }
    }

    pub fn update_presence(
        &self,
        title: Option<&str>,
        artist: Option<&str>,
        artwork_url: Option<&str>,
        is_playing: bool,
        position_ms: u64,
        duration_ms: u64,
    ) {
        let mut inner = self.inner.lock();
        if !inner.enabled {
            return;
        }
        if !inner.connected || inner.client.is_none() {
            if let Ok(mut client) = DiscordIpcClient::new(&self.app_id) {
                if client.connect().is_ok() {
                    inner.client = Some(client);
                    inner.connected = true;
                } else {
                    return;
                }
            } else {
                return;
            }
        }

        let Some(ref mut client) = inner.client else {
            return;
        };

        let Some(song_title) = title else {
            let _ = client.clear_activity();
            return;
        };

        let details = song_title.to_string();
        let state_text = if is_playing {
            format!("by {}", artist.unwrap_or("Unknown Artist"))
        } else {
            format!("Paused · {}", artist.unwrap_or("Unknown Artist"))
        };

        let mut act = activity::Activity::new()
            .details(&details)
            .state(&state_text)
            .activity_type(activity::ActivityType::Listening);

        let large_img = artwork_url
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            .unwrap_or("osamusiz");
        let assets = activity::Assets::new()
            .large_image(large_img)
            .large_text("OsaMusiz Desktop");
        act = act.assets(assets);

        if is_playing && duration_ms > 0 {
            let now_secs = chrono::Utc::now().timestamp();
            let start = now_secs - (position_ms / 1000) as i64;
            let end = start + (duration_ms / 1000) as i64;
            act = act.timestamps(activity::Timestamps::new().start(start).end(end));
        }

        if client.set_activity(act).is_err() {
            inner.connected = false;
            inner.client = None;
        }
    }
}
