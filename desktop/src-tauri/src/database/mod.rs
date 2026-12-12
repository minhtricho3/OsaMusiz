use crate::models::{
    Album, AppSettings, Artist, Playlist, SourceType, Track, TrackAvailability, WatchedFolder,
};
use chrono::Utc;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

pub struct Database {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
    pub artwork_dir: PathBuf,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OsaMusiz");
        std::fs::create_dir_all(&base).map_err(|e| format!("Failed to create data dir: {e}"))?;
        let artwork_dir = base.join("artwork_cache");
        std::fs::create_dir_all(&artwork_dir)
            .map_err(|e| format!("Failed to create artwork cache dir: {e}"))?;

        let db_path = base.join("osamusiz.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Failed to open SQLite database: {e}"))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA cache_size = -4000;

            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                source_type TEXT NOT NULL DEFAULT 'local',
                source_id TEXT NOT NULL,
                file_path TEXT UNIQUE,
                artwork_path TEXT,
                artwork_url TEXT,
                genre TEXT,
                permalink_url TEXT,
                availability TEXT NOT NULL DEFAULT 'PLAYABLE',
                is_favorite INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL,
                last_played_at INTEGER
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_source ON tracks(source_type);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
            CREATE INDEX IF NOT EXISTS idx_tracks_favorite ON tracks(is_favorite);
            CREATE INDEX IF NOT EXISTS idx_tracks_last_played ON tracks(last_played_at DESC);

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                artwork_path TEXT,
                artwork_url TEXT,
                source_type TEXT NOT NULL DEFAULT 'local',
                permalink_url TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL,
                track_id TEXT NOT NULL,
                position INTEGER NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id),
                FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS watched_folders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                last_scanned_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS recent_searches (
                query TEXT PRIMARY KEY,
                searched_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS oauth_tokens (
                provider TEXT PRIMARY KEY,
                access_token TEXT NOT NULL,
                refresh_token TEXT,
                expires_at INTEGER,
                username TEXT,
                avatar_url TEXT,
                mode TEXT NOT NULL DEFAULT 'pkce'
            );

            CREATE TABLE IF NOT EXISTS resume_state (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                track_id TEXT,
                position_ms INTEGER NOT NULL DEFAULT 0,
                volume REAL NOT NULL DEFAULT 0.8
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize database schema: {e}"))?;

        Ok(Self {
            conn: Mutex::new(conn),
            data_dir: base,
            artwork_dir,
        })
    }

    fn row_to_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
        let source_type_str: String = row.get(5)?;
        let availability_str: String = row.get(12)?;
        let is_fav: i64 = row.get(13)?;
        Ok(Track {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            album: row.get(3)?,
            duration_ms: row.get::<_, i64>(4)? as u64,
            source_type: SourceType::from_str(&source_type_str),
            source_id: row.get(6)?,
            file_path: row.get(7)?,
            artwork_path: row.get(8)?,
            artwork_url: row.get(9)?,
            genre: row.get(10)?,
            permalink_url: row.get(11)?,
            availability: TrackAvailability::from_str(&availability_str),
            is_favorite: is_fav != 0,
            play_count: row.get::<_, i64>(14)? as u64,
            added_at: row.get(15)?,
            last_played_at: row.get(16)?,
        })
    }

    const TRACK_COLS: &'static str = "id, title, artist, album, duration_ms, source_type, source_id, file_path, artwork_path, artwork_url, genre, permalink_url, availability, is_favorite, play_count, added_at, last_played_at";

    pub fn upsert_track(&self, track: &Track) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO tracks (
                id, title, artist, album, duration_ms, source_type, source_id,
                file_path, artwork_path, artwork_url, genre, permalink_url,
                availability, is_favorite, play_count, added_at, last_played_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                artist = excluded.artist,
                album = excluded.album,
                duration_ms = excluded.duration_ms,
                artwork_path = COALESCE(excluded.artwork_path, tracks.artwork_path),
                artwork_url = COALESCE(excluded.artwork_url, tracks.artwork_url),
                genre = COALESCE(excluded.genre, tracks.genre),
                permalink_url = COALESCE(excluded.permalink_url, tracks.permalink_url),
                availability = excluded.availability",
            params![
                track.id,
                track.title,
                track.artist,
                track.album,
                track.duration_ms as i64,
                track.source_type.as_str(),
                track.source_id,
                track.file_path,
                track.artwork_path,
                track.artwork_url,
                track.genre,
                track.permalink_url,
                track.availability.as_str(),
                if track.is_favorite { 1 } else { 0 },
                track.play_count as i64,
                track.added_at,
                track.last_played_at,
            ],
        )
        .map_err(|e| format!("Failed to upsert track: {e}"))?;
        Ok(())
    }

    pub fn delete_track_by_path(&self, file_path: &str) -> Result<usize, String> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM tracks WHERE file_path = ?1", params![file_path])
            .map_err(|e| format!("Failed to delete track by path: {e}"))
    }

    pub fn get_track(&self, id: &str) -> Result<Option<Track>, String> {
        let conn = self.conn.lock();
        let sql = format!("SELECT {} FROM tracks WHERE id = ?1", Self::TRACK_COLS);
        conn.query_row(&sql, params![id], Self::row_to_track)
            .optional()
            .map_err(|e| format!("Failed to get track: {e}"))
    }

    pub fn get_all_tracks(&self, source_filter: Option<&str>, limit: usize, offset: usize) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock();
        let (sql, has_filter) = if source_filter.is_some() {
            (
                format!(
                    "SELECT {} FROM tracks WHERE source_type = ?1 ORDER BY added_at DESC LIMIT ?2 OFFSET ?3",
                    Self::TRACK_COLS
                ),
                true,
            )
        } else {
            (
                format!(
                    "SELECT {} FROM tracks ORDER BY added_at DESC LIMIT ?1 OFFSET ?2",
                    Self::TRACK_COLS
                ),
                false,
            )
        };
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = if has_filter {
            stmt.query_map(
                params![source_filter.unwrap(), limit as i64, offset as i64],
                Self::row_to_track,
            )
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
        } else {
            stmt.query_map(params![limit as i64, offset as i64], Self::row_to_track)
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
        };
        rows.map_err(|e| e.to_string())
    }

    pub fn count_tracks(&self) -> Result<u64, String> {
        let conn = self.conn.lock();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        Ok(count as u64)
    }

    pub fn search_local_tracks(&self, query: &str, limit: usize, offset: usize) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock();
        let pattern = format!("%{}%", query.trim());
        let sql = format!(
            "SELECT {} FROM tracks
             WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1 OR COALESCE(genre, '') LIKE ?1
             ORDER BY play_count DESC, title ASC
             LIMIT ?2 OFFSET ?3",
            Self::TRACK_COLS
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![pattern, limit as i64, offset as i64], Self::row_to_track)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn get_favorites(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock();
        let sql = format!(
            "SELECT {} FROM tracks WHERE is_favorite = 1 ORDER BY last_played_at DESC, added_at DESC",
            Self::TRACK_COLS
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], Self::row_to_track)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn toggle_favorite(&self, track: &Track) -> Result<bool, String> {
        // Ensure track exists in DB (e.g. if favoriting a SoundCloud track)
        if self.get_track(&track.id)?.is_none() {
            self.upsert_track(track)?;
        }
        let conn = self.conn.lock();
        let current: i64 = conn
            .query_row(
                "SELECT is_favorite FROM tracks WHERE id = ?1",
                params![track.id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let next = if current == 0 { 1 } else { 0 };
        conn.execute(
            "UPDATE tracks SET is_favorite = ?1 WHERE id = ?2",
            params![next, track.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(next != 0)
    }

    pub fn record_play(&self, track: &Track) -> Result<(), String> {
        if self.get_track(&track.id)?.is_none() {
            self.upsert_track(track)?;
        }
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played_at = ?1 WHERE id = ?2",
            params![now, track.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_recently_played(&self, limit: usize) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock();
        let sql = format!(
            "SELECT {} FROM tracks WHERE last_played_at IS NOT NULL ORDER BY last_played_at DESC LIMIT ?1",
            Self::TRACK_COLS
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64], Self::row_to_track)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn get_most_played(&self, limit: usize) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock();
        let sql = format!(
            "SELECT {} FROM tracks ORDER BY play_count DESC, is_favorite DESC, added_at DESC LIMIT ?1",
            Self::TRACK_COLS
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64], Self::row_to_track)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn get_albums(&self) -> Result<Vec<Album>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT album, artist, MAX(artwork_path), MAX(artwork_url), COUNT(*), SUM(duration_ms), source_type
                 FROM tracks
                 GROUP BY album, artist
                 ORDER BY album ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let title: String = row.get(0)?;
                let artist: String = row.get(1)?;
                let src: String = row.get(6)?;
                Ok(Album {
                    id: format!("album::{}::{}", artist, title),
                    title,
                    artist,
                    artwork_path: row.get(2)?,
                    artwork_url: row.get(3)?,
                    track_count: row.get::<_, i64>(4)? as u64,
                    total_duration_ms: row.get::<_, i64>(5)? as u64,
                    source_type: SourceType::from_str(&src),
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn get_artists(&self) -> Result<Vec<Artist>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT artist, MAX(artwork_url), COUNT(*), source_type
                 FROM tracks
                 GROUP BY artist
                 ORDER BY artist ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let name: String = row.get(0)?;
                let src: String = row.get(3)?;
                Ok(Artist {
                    id: format!("artist::{}", name),
                    name,
                    artwork_url: row.get(1)?,
                    track_count: row.get::<_, i64>(2)? as u64,
                    source_type: SourceType::from_str(&src),
                    permalink_url: None,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    // --- Playlists ---

    pub fn create_playlist(&self, name: &str, description: Option<String>) -> Result<Playlist, String> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO playlists (id, name, description, source_type, created_at) VALUES (?1, ?2, ?3, 'local', ?4)",
            params![id, name.trim(), description, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(Playlist {
            id,
            name: name.trim().to_string(),
            description,
            artwork_path: None,
            artwork_url: None,
            track_count: 0,
            source_type: SourceType::Local,
            permalink_url: None,
            created_at: now,
        })
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_playlists(&self) -> Result<Vec<Playlist>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.name, p.description,
                        COALESCE(p.artwork_path, (SELECT t.artwork_path FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id WHERE pt.playlist_id = p.id AND t.artwork_path IS NOT NULL LIMIT 1)),
                        COALESCE(p.artwork_url, (SELECT t.artwork_url FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id WHERE pt.playlist_id = p.id AND t.artwork_url IS NOT NULL LIMIT 1)),
                        (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id),
                        p.source_type, p.permalink_url, p.created_at
                 FROM playlists p
                 ORDER BY p.created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let src: String = row.get(6)?;
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    artwork_path: row.get(3)?,
                    artwork_url: row.get(4)?,
                    track_count: row.get::<_, i64>(5)? as u64,
                    source_type: SourceType::from_str(&src),
                    permalink_url: row.get(7)?,
                    created_at: row.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn add_track_to_playlist(&self, playlist_id: &str, track: &Track) -> Result<(), String> {
        if self.get_track(&track.id)?.is_none() {
            self.upsert_track(track)?;
        }
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        let pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, added_at) VALUES (?1, ?2, ?3, ?4)",
            params![playlist_id, track.id, pos, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn remove_track_from_playlist(&self, playlist_id: &str, track_id: &str) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist_id, track_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock();
        let sql = format!(
            "SELECT t.id, t.title, t.artist, t.album, t.duration_ms, t.source_type, t.source_id,
                    t.file_path, t.artwork_path, t.artwork_url, t.genre, t.permalink_url,
                    t.availability, t.is_favorite, t.play_count, t.added_at, t.last_played_at
             FROM playlist_tracks pt
             JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1
             ORDER BY pt.position ASC"
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![playlist_id], Self::row_to_track)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    // --- Watched Folders ---

    pub fn add_watched_folder(&self, path: &str) -> Result<(), String> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO watched_folders (path, last_scanned_at) VALUES (?1, ?2)
             ON CONFLICT(path) DO UPDATE SET last_scanned_at = excluded.last_scanned_at",
            params![path, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn remove_watched_folder(&self, path: &str) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM watched_folders WHERE path = ?1", params![path])
            .map_err(|e| e.to_string())?;
        let prefix = format!("{}%", path);
        conn.execute(
            "DELETE FROM tracks WHERE source_type = 'local' AND file_path LIKE ?1",
            params![prefix],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_watched_folders(&self) -> Result<Vec<WatchedFolder>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT id, path, last_scanned_at FROM watched_folders ORDER BY id ASC")
            .map_err(|e| e.to_string())?;
        let folders: Vec<(i64, String, Option<i64>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut out = Vec::with_capacity(folders.len());
        for (id, path, last_scanned_at) in folders {
            let prefix = format!("{}%", path);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM tracks WHERE source_type = 'local' AND file_path LIKE ?1",
                    params![prefix],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            out.push(WatchedFolder {
                id,
                path,
                track_count: count as u64,
                last_scanned_at,
            });
        }
        Ok(out)
    }

    pub fn get_existing_local_paths(&self, folder: &str) -> Result<Vec<String>, String> {
        let conn = self.conn.lock();
        let prefix = format!("{}%", folder);
        let mut stmt = conn
            .prepare("SELECT file_path FROM tracks WHERE source_type = 'local' AND file_path LIKE ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![prefix], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    // --- Recent Searches ---

    pub fn add_recent_search(&self, query: &str) -> Result<(), String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(());
        }
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO recent_searches (query, searched_at) VALUES (?1, ?2)
             ON CONFLICT(query) DO UPDATE SET searched_at = excluded.searched_at",
            params![q, now],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM recent_searches WHERE query NOT IN (SELECT query FROM recent_searches ORDER BY searched_at DESC LIMIT 12)",
            [],
        )
        .ok();
        Ok(())
    }

    pub fn get_recent_searches(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT query FROM recent_searches ORDER BY searched_at DESC LIMIT 12")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>();
        rows.map_err(|e| e.to_string())
    }

    pub fn clear_recent_searches(&self) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM recent_searches", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Settings ---

    pub fn get_settings(&self) -> AppSettings {
        let conn = self.conn.lock();
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        match val {
            Some(s) => serde_json::from_str(&s).unwrap_or_default(),
            None => AppSettings::default(),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- OAuth Tokens ---

    pub fn save_oauth_token(
        &self,
        provider: &str,
        access_token: &str,
        refresh_token: Option<&str>,
        expires_at: Option<i64>,
        username: Option<&str>,
        avatar_url: Option<&str>,
        mode: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO oauth_tokens (provider, access_token, refresh_token, expires_at, username, avatar_url, mode)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(provider) DO UPDATE SET
               access_token = excluded.access_token,
               refresh_token = COALESCE(excluded.refresh_token, oauth_tokens.refresh_token),
               expires_at = excluded.expires_at,
               username = COALESCE(excluded.username, oauth_tokens.username),
               avatar_url = COALESCE(excluded.avatar_url, oauth_tokens.avatar_url),
               mode = excluded.mode",
            params![provider, access_token, refresh_token, expires_at, username, avatar_url, mode],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_oauth_token(
        &self,
        provider: &str,
    ) -> Result<Option<(String, Option<String>, Option<i64>, Option<String>, Option<String>, String)>, String> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT access_token, refresh_token, expires_at, username, avatar_url, mode FROM oauth_tokens WHERE provider = ?1",
            params![provider],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn delete_oauth_token(&self, provider: &str) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM oauth_tokens WHERE provider = ?1", params![provider])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Resume Playback ---

    pub fn save_resume_state(&self, track_id: Option<&str>, position_ms: u64, volume: f32) {
        let conn = self.conn.lock();
        let _ = conn.execute(
            "INSERT INTO resume_state (id, track_id, position_ms, volume) VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET track_id = excluded.track_id, position_ms = excluded.position_ms, volume = excluded.volume",
            params![track_id, position_ms as i64, volume],
        );
    }

    pub fn get_resume_state(&self) -> Option<(Option<String>, u64, f32)> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT track_id, position_ms, volume FROM resume_state WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64, r.get::<_, f32>(2)?)),
        )
        .optional()
        .unwrap_or(None)
    }

    // --- Artwork Cache Maintenance ---

    pub fn clear_artwork_cache(&self) -> Result<u64, String> {
        let mut freed = 0u64;
        if let Ok(entries) = std::fs::read_dir(&self.artwork_dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    freed += meta.len();
                }
                let _ = std::fs::remove_file(entry.path());
            }
        }
        let conn = self.conn.lock();
        let _ = conn.execute("UPDATE tracks SET artwork_path = NULL WHERE source_type = 'local'", []);
        Ok(freed)
    }

    pub fn enforce_artwork_cache_limit(&self, limit_mb: u64) {
        let limit_bytes = limit_mb.saturating_mul(1024 * 1024);
        let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
        let mut total = 0u64;
        if let Ok(entries) = std::fs::read_dir(&self.artwork_dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        let len = meta.len();
                        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                        total += len;
                        files.push((entry.path(), len, modified));
                    }
                }
            }
        }
        if total > limit_bytes {
            files.sort_by_key(|f| f.2);
            for (path, len, _) in files {
                if total <= limit_bytes {
                    break;
                }
                if std::fs::remove_file(&path).is_ok() {
                    total = total.saturating_sub(len);
                }
            }
        }
    }

    pub fn artwork_path_for_hash(&self, hash: &str, ext: &str) -> PathBuf {
        self.artwork_dir.join(format!("{hash}.{ext}"))
    }

    pub fn cache_size_bytes(&self) -> u64 {
        let mut total = 0u64;
        if let Ok(entries) = std::fs::read_dir(&self.artwork_dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            }
        }
        total
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("osamusiz.db")
    }
}

pub fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().to_string()
}
