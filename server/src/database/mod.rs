use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Utc;
use hmac::Hmac;
use parking_lot::Mutex;
use pbkdf2::pbkdf2;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

const PBKDF2_ROUNDS: u32 = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPublic {
    pub id: String,
    pub username: String,
    pub email: String,
    pub created_at: i64,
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
                created_at INTEGER NOT NULL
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
            ",
        )
        .map_err(|e| format!("Failed to initialize server schema: {e}"))?;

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
        // Constant-time comparison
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
            },
        ))
    }

    pub fn login(&self, identifier: &str, password: &str) -> Result<(String, UserPublic), String> {
        let ident = identifier.trim();
        if ident.is_empty() || password.is_empty() {
            return Err("Username/email and password are required".to_string());
        }

        let conn = self.conn.lock();
        let row: Option<(String, String, String, String, i64)> = conn
            .query_row(
                "SELECT id, username, email, password_hash, created_at FROM users WHERE email = ?1 OR username = ?1",
                params![ident],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        drop(conn);

        let Some((id, username, email, hash, created_at)) = row else {
            return Err("Invalid username/email or password".to_string());
        };
        if !Self::verify_password(password, &hash) {
            return Err("Invalid username/email or password".to_string());
        }

        let token = self.create_session(&id)?;
        Ok((
            token,
            UserPublic {
                id,
                username,
                email,
                created_at,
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

        // 1. Check if account already exists by email
        let existing: Option<(String, String, String, i64)> = {
            let conn = self.conn.lock();
            conn.query_row(
                "SELECT id, username, email, created_at FROM users WHERE email = ?1",
                params![email_norm],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?
        };

        if let Some((id, username, email, created_at)) = existing {
            let token = self.create_session(&id)?;
            return Ok((
                token,
                UserPublic {
                    id,
                    username,
                    email,
                    created_at,
                },
            ));
        }

        // 2. Auto-create account for new Google user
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

        // Ensure unique username if taken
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
            },
        ))
    }

    fn create_session(&self, user_id: &str) -> Result<String, String> {
        let mut token_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut token_bytes);
        let token = STANDARD.encode(token_bytes);
        let now = Utc::now().timestamp();
        let expires_at = now + 30 * 24 * 3600; // 30 days
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, user_id, now, expires_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(token)
    }

    pub fn verify_session(&self, token: &str) -> Option<UserPublic> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT u.id, u.username, u.email, u.created_at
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
