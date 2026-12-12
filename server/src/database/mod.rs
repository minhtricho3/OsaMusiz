use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Utc;
use hmac::{Hmac, Mac};
use parking_lot::Mutex;
use pbkdf2::pbkdf2;
use rand::{Rng, RngCore};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;

const PBKDF2_ROUNDS: u32 = 100_000;
const BASE32_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPublic {
    pub id: String,
    pub username: String,
    pub email: String,
    pub created_at: i64,
    pub totp_enabled: bool,
}

pub struct ServerDatabase {
    conn: Mutex<Connection>,
}

impl ServerDatabase {
    pub fn open(path: &str) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("Failed to open server DB: {e}"))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL UNIQUE COLLATE NOCASE,
                email TEXT NOT NULL UNIQUE COLLATE NOCASE,
                password_hash TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                totp_secret TEXT,
                totp_enabled INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL,
                FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS user_sync_data (
                user_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                payload TEXT NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (user_id, kind),
                FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS email_verifications (
                user_id TEXT PRIMARY KEY,
                new_email TEXT NOT NULL,
                code TEXT NOT NULL,
                expires_at INTEGER NOT NULL,
                FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize server schema: {e}"))?;

        // Safe migration for existing databases created before 2FA columns existed
        let _ = conn.execute("ALTER TABLE users ADD COLUMN totp_secret TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE users ADD COLUMN totp_enabled INTEGER NOT NULL DEFAULT 0",
            [],
        );

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn hash_password(password: &str) -> String {
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        let mut out = [0u8; 32];
        let _ = pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, PBKDF2_ROUNDS, &mut out);
        format!(
            "pbkdf2_sha256${}${}${}",
            PBKDF2_ROUNDS,
            STANDARD.encode(salt),
            STANDARD.encode(out)
        )
    }

    fn verify_password(password: &str, stored: &str) -> bool {
        let parts: Vec<&str> = stored.split('$').collect();
        if parts.len() != 4 || parts[0] != "pbkdf2_sha256" {
            return false;
        }
        let Ok(rounds) = parts[1].parse::<u32>() else {
            return false;
        };
        let Ok(salt) = STANDARD.decode(parts[2]) else {
            return false;
        };
        let Ok(expected) = STANDARD.decode(parts[3]) else {
            return false;
        };
        let mut computed = vec![0u8; expected.len()];
        let _ = pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, rounds, &mut computed);
        if computed.len() != expected.len() {
            return false;
        }
        let mut diff = 0u8;
        for (a, b) in computed.iter().zip(expected.iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }

    pub fn register(
        &self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<(String, UserPublic), String> {
        let username = username.trim();
        let email = email.trim().to_lowercase();
        if username.len() < 3 || username.len() > 32 {
            return Err("Username must be between 3 and 32 characters".to_string());
        }
        if !email.contains('@') || email.len() < 5 {
            return Err("Please enter a valid email address".to_string());
        }
        if password.len() < 6 {
            return Err("Password must be at least 6 characters".to_string());
        }

        let id = uuid::Uuid::new_v4().to_string();
        let hash = Self::hash_password(password);
        let now = Utc::now().timestamp();

        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO users (id, username, email, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, username, email, hash, now],
        )
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                "Username or email is already registered".to_string()
            } else {
                format!("Registration failed: {msg}")
            }
        })?;
        drop(conn);

        let token = self.create_session(&id)?;
        Ok((
            token,
            UserPublic {
                id,
                username: username.to_string(),
                email,
                created_at: now,
                totp_enabled: false,
            },
        ))
    }

    pub fn login(
        &self,
        identifier: &str,
        password: &str,
        totp_code: Option<&str>,
    ) -> Result<(String, UserPublic), LoginError> {
        let ident = identifier.trim();
        if ident.is_empty() || password.is_empty() {
            return Err(LoginError::Invalid(
                "Username/email and password are required".to_string(),
            ));
        }

        let conn = self.conn.lock();
        let row: Option<(String, String, String, String, i64, Option<String>, i64)> = conn
            .query_row(
                "SELECT id, username, email, password_hash, created_at, totp_secret, totp_enabled
                 FROM users WHERE email = ?1 OR username = ?1",
                params![ident],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| LoginError::Invalid(e.to_string()))?;
        drop(conn);

        let Some((id, username, email, hash, created_at, totp_secret, totp_enabled_i)) = row else {
            return Err(LoginError::Invalid(
                "Invalid username/email or password".to_string(),
            ));
        };
        if !Self::verify_password(password, &hash) {
            return Err(LoginError::Invalid(
                "Invalid username/email or password".to_string(),
            ));
        }

        let totp_enabled = totp_enabled_i != 0;
        if totp_enabled {
            let Some(code) = totp_code.filter(|c| !c.trim().is_empty()) else {
                return Err(LoginError::Requires2FA);
            };
            let secret = totp_secret.as_deref().unwrap_or("");
            if !verify_totp(secret, code.trim()) {
                return Err(LoginError::Invalid("Invalid 2FA verification code".to_string()));
            }
        }

        let token = self
            .create_session(&id)
            .map_err(LoginError::Invalid)?;
        Ok((
            token,
            UserPublic {
                id,
                username,
                email,
                created_at,
                totp_enabled,
            },
        ))
    }

    pub fn login_or_register_google(
        &self,
        email: &str,
        display_name: &str,
    ) -> Result<(String, UserPublic), String> {
        let email_norm = email.trim().to_lowercase();
        if email_norm.is_empty() {
            return Err("Google account did not provide an email address".to_string());
        }

        let existing: Option<(String, String, String, i64, i64)> = {
            let conn = self.conn.lock();
            conn.query_row(
                "SELECT id, username, email, created_at, totp_enabled FROM users WHERE email = ?1",
                params![email_norm],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?
        };

        if let Some((id, username, email, created_at, totp_i)) = existing {
            let token = self.create_session(&id)?;
            return Ok((
                token,
                UserPublic {
                    id,
                    username,
                    email,
                    created_at,
                    totp_enabled: totp_i != 0,
                },
            ));
        }

        let base_name: String = display_name
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
            .take(20)
            .collect();
        let fallback_prefix = email_norm
            .split('@')
            .next()
            .unwrap_or("user")
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .take(18)
            .collect::<String>();
        let mut candidate = if base_name.len() >= 3 {
            base_name
        } else if fallback_prefix.len() >= 3 {
            fallback_prefix
        } else {
            "osamusiz_user".to_string()
        };

        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();
        let mut random_pw = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut random_pw);
        let hash = Self::hash_password(&STANDARD.encode(random_pw));

        {
            let conn = self.conn.lock();
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM users WHERE username = ?1",
                    params![candidate],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if exists > 0 {
                candidate = format!("{}_{}", candidate, &id[..4]);
            }
            conn.execute(
                "INSERT INTO users (id, username, email, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, candidate, email_norm, hash, now],
            )
            .map_err(|e| format!("Failed to create Google account: {e}"))?;
        }

        let token = self.create_session(&id)?;
        Ok((
            token,
            UserPublic {
                id,
                username: candidate,
                email: email_norm,
                created_at: now,
                totp_enabled: false,
            },
        ))
    }

    pub fn change_username(&self, user_id: &str, new_username: &str) -> Result<UserPublic, String> {
        let name = new_username.trim();
        if name.len() < 3 || name.len() > 32 {
            return Err("Username must be between 3 and 32 characters".to_string());
        }
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE users SET username = ?1 WHERE id = ?2",
            params![name, user_id],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "Username is already taken".to_string()
            } else {
                e.to_string()
            }
        })?;
        drop(conn);
        self.get_user_by_id(user_id)
            .ok_or_else(|| "User not found".to_string())
    }

    pub fn change_password(
        &self,
        user_id: &str,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), String> {
        if new_password.len() < 6 {
            return Err("New password must be at least 6 characters".to_string());
        }
        let conn = self.conn.lock();
        let stored: String = conn
            .query_row(
                "SELECT password_hash FROM users WHERE id = ?1",
                params![user_id],
                |r| r.get(0),
            )
            .map_err(|_| "User not found".to_string())?;
        if !Self::verify_password(current_password, &stored) {
            return Err("Current password is incorrect".to_string());
        }
        let next_hash = Self::hash_password(new_password);
        conn.execute(
            "UPDATE users SET password_hash = ?1 WHERE id = ?2",
            params![next_hash, user_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Email Change Verification (SMTP) ---

    pub fn create_email_verification(
        &self,
        user_id: &str,
        new_email: &str,
        password: &str,
    ) -> Result<String, String> {
        let email = new_email.trim().to_lowercase();
        if !email.contains('@') || email.len() < 5 {
            return Err("Please enter a valid new email address".to_string());
        }
        let conn = self.conn.lock();
        let stored: String = conn
            .query_row(
                "SELECT password_hash FROM users WHERE id = ?1",
                params![user_id],
                |r| r.get(0),
            )
            .map_err(|_| "User not found".to_string())?;
        if !Self::verify_password(password, &stored) {
            return Err("Password is incorrect".to_string());
        }
        let taken: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE email = ?1 AND id != ?2",
                params![email, user_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if taken > 0 {
            return Err("This email is already in use by another account".to_string());
        }

        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
        let expires_at = Utc::now().timestamp() + 15 * 60; // 15 minutes
        conn.execute(
            "INSERT INTO email_verifications (user_id, new_email, code, expires_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(user_id) DO UPDATE SET new_email = excluded.new_email, code = excluded.code, expires_at = excluded.expires_at",
            params![user_id, email, code, expires_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(code)
    }

    pub fn confirm_email_verification(
        &self,
        user_id: &str,
        code: &str,
    ) -> Result<UserPublic, String> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        let row: Option<(String, String, i64)> = conn
            .query_row(
                "SELECT new_email, code, expires_at FROM email_verifications WHERE user_id = ?1",
                params![user_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((new_email, expected_code, expires_at)) = row else {
            return Err("No pending email change request found".to_string());
        };
        if now > expires_at {
            let _ = conn.execute(
                "DELETE FROM email_verifications WHERE user_id = ?1",
                params![user_id],
            );
            return Err("Verification code expired. Please request a new one.".to_string());
        }
        if expected_code != code.trim() {
            return Err("Invalid verification code".to_string());
        }

        conn.execute(
            "UPDATE users SET email = ?1 WHERE id = ?2",
            params![new_email, user_id],
        )
        .map_err(|e| e.to_string())?;
        let _ = conn.execute(
            "DELETE FROM email_verifications WHERE user_id = ?1",
            params![user_id],
        );
        drop(conn);

        self.get_user_by_id(user_id)
            .ok_or_else(|| "User not found".to_string())
    }

    // --- 2FA (TOTP) ---

    pub fn setup_2fa(&self, user_id: &str) -> Result<(String, String), String> {
        let user = self
            .get_user_by_id(user_id)
            .ok_or_else(|| "User not found".to_string())?;
        let mut raw = [0u8; 20];
        rand::thread_rng().fill_bytes(&mut raw);
        let secret = base32_encode(&raw);

        let conn = self.conn.lock();
        conn.execute(
            "UPDATE users SET totp_secret = ?1 WHERE id = ?2",
            params![secret, user_id],
        )
        .map_err(|e| e.to_string())?;

        let otpauth = format!(
            "otpauth://totp/OsaMusiz:{}?secret={}&issuer=OsaMusiz",
            url::form_urlencoded::byte_serialize(user.username.as_bytes()).collect::<String>(),
            secret
        );
        Ok((secret, otpauth))
    }

    pub fn enable_2fa(&self, user_id: &str, code: &str) -> Result<UserPublic, String> {
        let conn = self.conn.lock();
        let secret: Option<String> = conn
            .query_row(
                "SELECT totp_secret FROM users WHERE id = ?1",
                params![user_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        let Some(sec) = secret else {
            return Err("Please start 2FA setup first".to_string());
        };
        if !verify_totp(&sec, code.trim()) {
            return Err("Invalid 6-digit authenticator code".to_string());
        }
        conn.execute(
            "UPDATE users SET totp_enabled = 1 WHERE id = ?1",
            params![user_id],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        self.get_user_by_id(user_id)
            .ok_or_else(|| "User not found".to_string())
    }

    pub fn disable_2fa(&self, user_id: &str, code: &str) -> Result<UserPublic, String> {
        let conn = self.conn.lock();
        let secret: Option<String> = conn
            .query_row(
                "SELECT totp_secret FROM users WHERE id = ?1",
                params![user_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        if let Some(sec) = secret {
            if !verify_totp(&sec, code.trim()) {
                return Err("Invalid 6-digit authenticator code".to_string());
            }
        }
        conn.execute(
            "UPDATE users SET totp_enabled = 0, totp_secret = NULL WHERE id = ?1",
            params![user_id],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        self.get_user_by_id(user_id)
            .ok_or_else(|| "User not found".to_string())
    }

    // --- Sessions & Sync ---

    fn create_session(&self, user_id: &str) -> Result<String, String> {
        let mut token_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut token_bytes);
        let token = STANDARD.encode(token_bytes);
        let now = Utc::now().timestamp();
        let expires_at = now + 30 * 24 * 3600;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, user_id, now, expires_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(token)
    }

    pub fn get_user_by_id(&self, user_id: &str) -> Option<UserPublic> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, username, email, created_at, totp_enabled FROM users WHERE id = ?1",
            params![user_id],
            |r| {
                Ok(UserPublic {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    email: r.get(2)?,
                    created_at: r.get(3)?,
                    totp_enabled: r.get::<_, i64>(4)? != 0,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn verify_session(&self, token: &str) -> Option<UserPublic> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT u.id, u.username, u.email, u.created_at, u.totp_enabled
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token = ?1 AND s.expires_at > ?2",
            params![token, now],
            |r| {
                Ok(UserPublic {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    email: r.get(2)?,
                    created_at: r.get(3)?,
                    totp_enabled: r.get::<_, i64>(4)? != 0,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn revoke_session(&self, token: &str) {
        let conn = self.conn.lock();
        let _ = conn.execute("DELETE FROM sessions WHERE token = ?1", params![token]);
    }

    pub fn save_sync_data(&self, user_id: &str, kind: &str, payload: &str) -> Result<i64, String> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO user_sync_data (user_id, kind, payload, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(user_id, kind) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
            params![user_id, kind, payload, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(now)
    }

    pub fn load_sync_data(&self, user_id: &str, kind: &str) -> Option<(String, i64)> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT payload, updated_at FROM user_sync_data WHERE user_id = ?1 AND kind = ?2",
            params![user_id, kind],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .unwrap_or(None)
    }
}

pub enum LoginError {
    Requires2FA,
    Invalid(String),
}

// --- Pure-Rust RFC 6238 TOTP (Google Authenticator / Authy compatible) ---

fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut bits = 0u32;
    let mut value = 0u32;
    for &b in data {
        value = (value << 8) | (b as u32);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((value >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((value << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut bits = 0u32;
    let mut value = 0u32;
    for c in input.trim().to_uppercase().bytes() {
        if c == b'=' || c == b' ' {
            continue;
        }
        let idx = BASE32_ALPHABET.iter().position(|&x| x == c)? as u32;
        value = (value << 5) | idx;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((value >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn totp_at(secret_bytes: &[u8], step: u64) -> String {
    let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(secret_bytes).expect("HMAC accepts any key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = (hash[19] & 0x0f) as usize;
    let bin_code = (((hash[offset] & 0x7f) as u32) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | (hash[offset + 3] as u32);
    format!("{:06}", bin_code % 1_000_000)
}

fn verify_totp(secret_b32: &str, code: &str) -> bool {
    let Some(secret_bytes) = base32_decode(secret_b32) else {
        return false;
    };
    let step = (Utc::now().timestamp() / 30) as u64;
    // Allow +-1 time window (30s clock skew)
    for delta in [-1i64, 0, 1] {
        let s = (step as i64 + delta).max(0) as u64;
        if totp_at(&secret_bytes, s) == code {
            return true;
        }
    }
    false
}
