use crate::database::Database;
use crate::models::{
    Album, Artist, PaginatedTracks, PlaybackSource, Playlist, ScanResult, SourceType, Track,
    TrackAvailability,
};
use crate::providers::{BoxFuture, MusicProvider};
use chrono::Utc;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

const SUPPORTED_EXTS: &[&str] = &["mp3", "flac", "wav", "ogg", "aac", "m4a"];

pub struct LocalMusicProvider {
    db: Arc<Database>,
    watcher: Mutex<Option<RecommendedWatcher>>,
    watched_paths: Mutex<HashSet<PathBuf>>,
}

impl LocalMusicProvider {
    pub fn new(db: Arc<Database>) -> Arc<Self> {
        Arc::new(Self {
            db,
            watcher: Mutex::new(None),
            watched_paths: Mutex::new(HashSet::new()),
        })
    }

    pub fn is_supported_audio(path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|ext| SUPPORTED_EXTS.contains(&ext.to_lowercase().as_str()))
            .unwrap_or(false)
    }

    pub fn start_watching(self: &Arc<Self>, app: AppHandle) {
        let db = Arc::clone(&self.db);
        let provider = Arc::clone(self);
        let app_clone = app.clone();

        let watcher_res = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                let mut changed = false;
                match event.kind {
                    EventKind::Create(_) | EventKind::Modify(_) => {
                        for path in &event.paths {
                            if path.is_file() && Self::is_supported_audio(path) {
                                if let Ok(track) = provider.extract_track_metadata(path) {
                                    let _ = db.upsert_track(&track);
                                    changed = true;
                                }
                            }
                        }
                    }
                    EventKind::Remove(_) => {
                        for path in &event.paths {
                            if let Some(p_str) = path.to_str() {
                                if db.delete_track_by_path(p_str).unwrap_or(0) > 0 {
                                    changed = true;
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if changed {
                    let _ = app_clone.emit("library-updated", ());
                }
            }
        });

        if let Ok(mut watcher) = watcher_res {
            if let Ok(folders) = self.db.get_watched_folders() {
                let mut watched = self.watched_paths.lock();
                for f in folders {
                    let p = PathBuf::from(&f.path);
                    if p.exists() && watcher.watch(&p, RecursiveMode::Recursive).is_ok() {
                        watched.insert(p);
                    }
                }
            }
            *self.watcher.lock() = Some(watcher);
        }
    }

    pub fn watch_folder(&self, folder: &Path) {
        let mut w_guard = self.watcher.lock();
        let mut paths = self.watched_paths.lock();
        if !paths.contains(folder) && folder.exists() {
            if let Some(ref mut watcher) = *w_guard {
                if watcher.watch(folder, RecursiveMode::Recursive).is_ok() {
                    paths.insert(folder.to_path_buf());
                }
            }
        }
    }

    pub fn unwatch_folder(&self, folder: &Path) {
        let mut w_guard = self.watcher.lock();
        let mut paths = self.watched_paths.lock();
        if paths.remove(folder) {
            if let Some(ref mut watcher) = *w_guard {
                let _ = watcher.unwatch(folder);
            }
        }
    }

    pub fn scan_folder(&self, folder_path: &str) -> Result<ScanResult, String> {
        let root = Path::new(folder_path);
        if !root.exists() || !root.is_dir() {
            return Err(format!("Folder does not exist: {}", folder_path));
        }

        self.db.add_watched_folder(folder_path)?;
        self.watch_folder(root);

        let existing: HashSet<String> = self
            .db
            .get_existing_local_paths(folder_path)?
            .into_iter()
            .collect();
        let mut seen: HashSet<String> = HashSet::new();
        let mut added = 0u64;
        let mut updated = 0u64;

        for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
            let path = entry.path();
            if !path.is_file() || !Self::is_supported_audio(path) {
                continue;
            }
            let path_str = path.to_string_lossy().to_string();
            seen.insert(path_str.clone());
            match self.extract_track_metadata(path) {
                Ok(track) => {
                    if existing.contains(&path_str) {
                        updated += 1;
                    } else {
                        added += 1;
                    }
                    let _ = self.db.upsert_track(&track);
                }
                Err(_) => continue,
            }
        }

        // Remove deleted files that no longer exist on disk
        let mut removed = 0u64;
        for old_path in existing {
            if !seen.contains(&old_path) {
                if self.db.delete_track_by_path(&old_path).unwrap_or(0) > 0 {
                    removed += 1;
                }
            }
        }

        let settings = self.db.get_settings();
        self.db
            .enforce_artwork_cache_limit(settings.artwork_cache_limit_mb);
        let total = self.db.count_tracks().unwrap_or(0);

        Ok(ScanResult {
            folder: folder_path.to_string(),
            added,
            updated,
            removed,
            total_in_library: total,
        })
    }

    pub fn extract_track_metadata(&self, path: &Path) -> Result<Track, String> {
        let path_str = path.to_string_lossy().to_string();
        let mut hasher = Sha256::new();
        hasher.update(path_str.as_bytes());
        let id = format!("local_{:x}", hasher.finalize());

        let fallback_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Track")
            .to_string();

        let mut title = fallback_title;
        let mut artist = "Unknown Artist".to_string();
        let mut album = "Unknown Album".to_string();
        let mut genre: Option<String> = None;
        let mut duration_ms = 0u64;
        let mut artwork_path: Option<String> = None;

        if let Ok(probe) = Probe::open(path) {
            if let Ok(tagged_file) = probe.options(ParseOptions::new()).read() {
                duration_ms = tagged_file.properties().duration().as_millis() as u64;
                if let Some(tag) = tagged_file
                    .primary_tag()
                    .or_else(|| tagged_file.first_tag())
                {
                    if let Some(t) = tag.title() {
                        let s = t.trim();
                        if !s.is_empty() {
                            title = s.to_string();
                        }
                    }
                    if let Some(a) = tag.artist() {
                        let s = a.trim();
                        if !s.is_empty() {
                            artist = s.to_string();
                        }
                    }
                    if let Some(al) = tag.album() {
                        let s = al.trim();
                        if !s.is_empty() {
                            album = s.to_string();
                        }
                    }
                    if let Some(g) = tag.genre() {
                        let s = g.trim();
                        if !s.is_empty() {
                            genre = Some(s.to_string());
                        }
                    }
                    if let Some(pic) = tag.pictures().first() {
                        let data = pic.data();
                        if !data.is_empty() {
                            let mut pic_hasher = Sha256::new();
                            pic_hasher.update(data);
                            let pic_hash = format!("{:x}", pic_hasher.finalize());
                            let ext = match pic.mime_type() {
                                Some(lofty::picture::MimeType::Png) => "png",
                                Some(lofty::picture::MimeType::Webp) => "webp",
                                _ => "jpg",
                            };
                            let target = self.db.artwork_path_for_hash(&pic_hash[..16], ext);
                            if !target.exists() {
                                let _ = std::fs::write(&target, data);
                            }
                            artwork_path = Some(target.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }

        Ok(Track {
            id: id.clone(),
            title,
            artist,
            album,
            duration_ms,
            source_type: SourceType::Local,
            source_id: id,
            file_path: Some(path_str),
            artwork_path,
            artwork_url: None,
            genre,
            permalink_url: None,
            availability: TrackAvailability::Playable,
            is_favorite: false,
            play_count: 0,
            added_at: Utc::now().timestamp(),
            last_played_at: None,
        })
    }
}

impl MusicProvider for LocalMusicProvider {
    fn name(&self) -> &'static str {
        "local"
    }

    fn search_tracks<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
        next_href: Option<&'a str>,
    ) -> BoxFuture<'a, PaginatedTracks> {
        let offset = next_href
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let db = Arc::clone(&self.db);
        let q = query.to_string();
        Box::pin(async move {
            let items = db.search_local_tracks(&q, limit, offset)?;
            let next = if items.len() == limit {
                Some((offset + limit).to_string())
            } else {
                None
            };
            Ok(PaginatedTracks {
                items,
                next_href: next,
                total: None,
            })
        })
    }

    fn search_artists<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Artist>> {
        let db = Arc::clone(&self.db);
        let q = query.to_lowercase();
        Box::pin(async move {
            let all = db.get_artists()?;
            Ok(all
                .into_iter()
                .filter(|a| a.name.to_lowercase().contains(&q))
                .take(limit)
                .collect())
        })
    }

    fn search_albums<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Album>> {
        let db = Arc::clone(&self.db);
        let q = query.to_lowercase();
        Box::pin(async move {
            let all = db.get_albums()?;
            Ok(all
                .into_iter()
                .filter(|a| {
                    a.title.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q)
                })
                .take(limit)
                .collect())
        })
    }

    fn search_playlists<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Playlist>> {
        let db = Arc::clone(&self.db);
        let q = query.to_lowercase();
        Box::pin(async move {
            let all = db.get_playlists()?;
            Ok(all
                .into_iter()
                .filter(|p| p.name.to_lowercase().contains(&q))
                .take(limit)
                .collect())
        })
    }

    fn get_track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Track>> {
        let db = Arc::clone(&self.db);
        let id = id.to_string();
        Box::pin(async move { db.get_track(&id) })
    }

    fn get_artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Artist>> {
        let db = Arc::clone(&self.db);
        let id = id.to_string();
        Box::pin(async move { Ok(db.get_artists()?.into_iter().find(|a| a.id == id)) })
    }

    fn get_album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Album>> {
        let db = Arc::clone(&self.db);
        let id = id.to_string();
        Box::pin(async move { Ok(db.get_albums()?.into_iter().find(|a| a.id == id)) })
    }

    fn get_playback_source<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, PlaybackSource> {
        let path = track.file_path.clone();
        Box::pin(async move {
            let file_path = path.ok_or_else(|| "Local track is missing file path".to_string())?;
            if !Path::new(&file_path).exists() {
                return Err(format!("Audio file not found on disk: {}", file_path));
            }
            Ok(PlaybackSource::LocalFile(file_path))
        })
    }
}
