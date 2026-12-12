use crate::models::{LyricLine, LyricsData, Track};
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use std::path::Path;

/// Parses standard LRC format `[mm:ss.xx] lyric text` into timestamped lines.
pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Handle one or more [mm:ss.xx] tags at start of line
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
        let text = rest.trim().to_string();
        if !timestamps.is_empty() && !text.is_empty() {
            for ts in timestamps {
                lines.push(LyricLine {
                    time_ms: ts,
                    text: text.clone(),
                });
            }
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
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

/// Loads authentic lyrics from a local `.lrc` sidecar file or embedded audio file tags.
/// Never fabricates or returns mock lyrics.
pub fn load_track_lyrics(track: &Track) -> Option<LyricsData> {
    if let Some(ref file_path) = track.file_path {
        let p = Path::new(file_path);
        // 1. Check for sidecar .lrc file next to the audio file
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

        // 2. Check embedded lyrics inside audio metadata tags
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
    None
}
