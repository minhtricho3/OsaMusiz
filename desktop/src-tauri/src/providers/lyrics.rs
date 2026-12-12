use crate::models::{LyricLine, LyricsData, Track};
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use reqwest::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Parses standard LRC `[mm:ss.xx] text` and Enhanced LRC `[mm:ss.xx] <mm:ss.xx> word`
/// (stripping inline word tags into clean readable text while preserving exact timestamps).
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut rest = trimmed;
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    timestamps.push(ms);
                }
                rest = &rest[end + 1..];
            } else {
                break;
            }
        }
        // Strip enhanced LRC inline <mm:ss.xx> word tags if present
        let cleaned = strip_inline_word_tags(rest).trim().to_string();
        if !timestamps.is_empty() && !cleaned.is_empty() {
            for ts in timestamps {
                lines.push(LyricLine {
                    time_ms: ts,
                    text: cleaned.clone(),
                });
            }
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn strip_inline_word_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' && in_tag {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let mut parts = tag.split(':');
    let mins: u64 = parts.next()?.trim().parse().ok()?;
    let sec_part = parts.next()?.trim();
    let (secs, ms) = if let Some((s, frac)) = sec_part.split_once('.') {
        let secs: u64 = s.parse().ok()?;
        let frac_ms: u64 = match frac.len() {
            1 => frac.parse::<u64>().ok()? * 100,
            2 => frac.parse::<u64>().ok()? * 10,
            _ => frac[..3].parse::<u64>().ok()?,
        };
        (secs, frac_ms)
    } else {
        (sec_part.parse::<u64>().ok()?, 0)
    };
    Some(mins * 60_000 + secs * 1000 + ms)
}

fn clean_noise(raw: &str) -> String {
    let mut s = raw.to_string();
    for noise in [
        "(Official MV)",
        "(Official Music Video)",
        "(Official Video)",
        "(Official Audio)",
        "(M/V)",
        "[MV Official]",
        "[Official MV]",
        "| Lyrics Video",
        "| Lyric Video",
        "| Official MV",
        "(Lyrics)",
        "(Lyric Video)",
        "(Audio)",
        "Official MV",
        "Official Video",
        "Official Audio",
        "4K",
        "HD",
    ] {
        s = s.replace(noise, " ");
        s = s.replace(&noise.to_lowercase(), " ");
    }
    // Trim trailing pipe/bracket fragments
    if let Some((left, _)) = s.split_once('|') {
        s = left.to_string();
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Smartly extracts (title, artist) even from YouTube-style titles like "Đen - Vị nhà (M/V)".
fn extract_title_artist(track: &Track) -> (String, String) {
    let cleaned_title = clean_noise(&track.title);
    let cleaned_artist = track
        .artist
        .replace("Official", "")
        .replace("official", "")
        .replace("VEVO", "")
        .replace(" - Topic", "")
        .trim()
        .to_string();

    if let Some((left, right)) = cleaned_title.split_once(" - ") {
        let l = left.trim();
        let r = right.trim();
        if !l.is_empty() && !r.is_empty() {
            return (r.to_string(), l.to_string());
        }
    }
    (cleaned_title, cleaned_artist)
}

fn lyrics_cache_path(track_id: &str) -> PathBuf {
    let base = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("OsaMusiz")
        .join("lyrics_cache");
    let _ = std::fs::create_dir_all(&base);
    let mut hasher = Sha256::new();
    hasher.update(track_id.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    base.join(format!("{}.json", &hash[..20]))
}

fn read_cached_lyrics(track_id: &str) -> Option<LyricsData> {
    let path = lyrics_cache_path(track_id);
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<LyricsData>(&raw).ok()
}

fn write_cached_lyrics(data: &LyricsData) {
    let path = lyrics_cache_path(&data.track_id);
    if let Ok(json) = serde_json::to_string(data) {
        let _ = std::fs::write(path, json);
    }
}

fn pick_best_lrclib(items: &[Value], target_duration_ms: u64, track_id: &str) -> Option<LyricsData> {
    let target_secs = (target_duration_ms / 1000) as f64;
    let best = items
        .iter()
        .max_by_key(|it| {
            let has_synced = it
                .get("syncedLyrics")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let has_plain = it
                .get("plainLyrics")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let mut score: i64 = 0;
            if has_synced {
                score += 1000;
            } else if has_plain {
                score += 200;
            }
            if target_secs > 10.0 {
                if let Some(dur) = it.get("duration").and_then(|v| v.as_f64()) {
                    let diff = (dur - target_secs).abs();
                    if diff < 3.0 {
                        score += 300;
                    } else if diff < 10.0 {
                        score += 150;
                    } else if diff > 45.0 {
                        score -= 200;
                    }
                }
            }
            score
        })?;

    if let Some(synced_str) = best
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        let synced = parse_lrc(synced_str);
        if !synced.is_empty() {
            return Some(LyricsData {
                track_id: track_id.to_string(),
                synced,
                plain: None,
                source: "LRCLIB (Synced)".to_string(),
            });
        }
    }

    if let Some(plain_str) = best
        .get("plainLyrics")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        return Some(LyricsData {
            track_id: track_id.to_string(),
            synced: vec![],
            plain: Some(plain_str.trim().to_string()),
            source: "LRCLIB".to_string(),
        });
    }

    None
}

/// Multi-stage lyrics loader with local cache & smart title/artist matching:
/// 1. Local `.lrc` sidecar file
/// 2. Embedded audio metadata tags
/// 3. Local disk lyrics cache (0ms instant load, works offline!)
/// 4. Smart multi-query LRCLIB lookup (exact match -> artist+title -> clean title)
pub async fn load_track_lyrics(track: &Track) -> Option<LyricsData> {
    if let Some(ref file_path) = track.file_path {
        let p = Path::new(file_path);
        let lrc_path = p.with_extension("lrc");
        if lrc_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&lrc_path) {
                let synced = parse_lrc(&content);
                if !synced.is_empty() {
                    return Some(LyricsData {
                        track_id: track.id.clone(),
                        synced,
                        plain: None,
                        source: "Local .lrc file".to_string(),
                    });
                }
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    return Some(LyricsData {
                        track_id: track.id.clone(),
                        synced: vec![],
                        plain: Some(trimmed.to_string()),
                        source: "Local .lrc file".to_string(),
                    });
                }
            }
        }

        if let Ok(probe) = Probe::open(p) {
            if let Ok(tagged) = probe.options(ParseOptions::new()).read() {
                if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                    if let Some(lyrics_text) = tag.get_string(&ItemKey::Lyrics) {
                        let synced = parse_lrc(lyrics_text);
                        if !synced.is_empty() {
                            return Some(LyricsData {
                                track_id: track.id.clone(),
                                synced,
                                plain: None,
                                source: "Embedded metadata".to_string(),
                            });
                        }
                        let trimmed = lyrics_text.trim();
                        if !trimmed.is_empty() {
                            return Some(LyricsData {
                                track_id: track.id.clone(),
                                synced: vec![],
                                plain: Some(trimmed.to_string()),
                                source: "Embedded metadata".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    // Check fast local disk cache first
    if let Some(cached) = read_cached_lyrics(&track.id) {
        return Some(cached);
    }

    let (title, artist) = extract_title_artist(track);
    if title.is_empty() {
        return None;
    }

    let client = Client::builder()
        .user_agent("OsaMusiz/1.0 (https://github.com/minhtricho3/OsaMusiz)")
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;

    // Strategy 1: LRCLIB structured search (track_name + artist_name)
    let mut queries = Vec::new();
    if !artist.is_empty() {
        queries.push(format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            url::form_urlencoded::byte_serialize(title.as_bytes()).collect::<String>(),
            url::form_urlencoded::byte_serialize(artist.as_bytes()).collect::<String>(),
        ));
    }
    // Strategy 2: Clean title search
    queries.push(format!(
        "https://lrclib.net/api/search?q={}",
        url::form_urlencoded::byte_serialize(title.as_bytes()).collect::<String>()
    ));
    // Strategy 3: Combined artist + title fallback
    if !artist.is_empty() {
        let combined = format!("{} {}", artist, title);
        queries.push(format!(
            "https://lrclib.net/api/search?q={}",
            url::form_urlencoded::byte_serialize(combined.as_bytes()).collect::<String>()
        ));
    }

    for url in queries {
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(items) = resp.json::<Vec<Value>>().await {
                    if let Some(data) = pick_best_lrclib(&items, track.duration_ms, &track.id) {
                        write_cached_lyrics(&data);
                        return Some(data);
                    }
                }
            }
        }
    }

    None
}
