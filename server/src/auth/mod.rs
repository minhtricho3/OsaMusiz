use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use tokio::sync::RwLock;

const SC_TOKEN_URL: &str = "https://secure.soundcloud.com/oauth/token";

struct CachedToken {
    access_token: String,
    expires_at: i64,
}

/// Manages official SoundCloud OAuth Client Credentials tokens server-side.
/// Client Secret stays strictly on the backend and is never sent to desktop clients.
pub struct SoundCloudAuthManager {
    client_id: String,
    client_secret: String,
    http: Client,
    token: RwLock<Option<CachedToken>>,
}

impl SoundCloudAuthManager {
    pub fn new(client_id: String, client_secret: String, http: Client) -> Self {
        Self {
            client_id,
            client_secret,
            http,
            token: RwLock::new(None),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.client_id.trim().is_empty()
            && !self.client_secret.trim().is_empty()
            && !self.client_id.contains("your_soundcloud")
    }

    pub async fn get_access_token(&self) -> Result<String, String> {
        if !self.is_configured() {
            return Err(
                "SoundCloud server credentials are not configured. Set SOUNDCLOUD_CLIENT_ID and SOUNDCLOUD_CLIENT_SECRET in server/.env."
                    .to_string(),
            );
        }

        let now = Utc::now().timestamp();
        {
            let guard = self.token.read().await;
            if let Some(ref t) = *guard {
                if t.expires_at > now + 60 {
                    return Ok(t.access_token.clone());
                }
            }
        }

        let resp = self
            .http
            .post(SC_TOKEN_URL)
            .basic_auth(&self.client_id, Some(&self.client_secret))
            .form(&[("grant_type", "client_credentials")])
            .send()
            .await
            .map_err(|e| format!("Failed to reach SoundCloud OAuth endpoint: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("SoundCloud OAuth rejected request: {}", resp.status()));
        }

        let json: Value = resp
            .json()
            .await
            .map_err(|e| format!("Invalid OAuth JSON response: {e}"))?;
        let access_token = json
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Missing access_token in OAuth response".to_string())?
            .to_string();
        let expires_in = json
            .get("expires_in")
            .and_then(|v| v.as_i64())
            .unwrap_or(3600);

        let mut guard = self.token.write().await;
        *guard = Some(CachedToken {
            access_token: access_token.clone(),
            expires_at: now + expires_in,
        });

        Ok(access_token)
    }
}
