//! NetEase Cloud Music timestamped lyric lookup with a provider-specific cache.

use super::{cache, client, parser::parse_lrc, LyricsData};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct SearchResponse {
    result: Option<SearchResult>,
}

#[derive(Deserialize)]
struct SearchResult {
    songs: Vec<Song>,
}

#[derive(Deserialize)]
struct Song {
    id: u64,
    name: String,
    artists: Vec<Artist>,
    duration: Option<u64>,
}

#[derive(Deserialize)]
struct Artist {
    name: String,
}

#[derive(Deserialize)]
struct LyricResponse {
    lrc: Option<Lrc>,
}

#[derive(Deserialize)]
struct Lrc {
    lyric: String,
}

fn candidate_score(song: &Song, title: &str, artist: &str, duration_sec: f64) -> Option<i32> {
    let (song_title, _) = client::sanitize_metadata(&song.name, "");
    if !song_title.eq_ignore_ascii_case(title) {
        return None;
    }

    let artist_lower = artist.to_lowercase();
    let artist_matches = artist.is_empty()
        || song.artists.iter().any(|a| {
            let name = a.name.to_lowercase();
            !name.is_empty() && (artist_lower.contains(&name) || name.contains(&artist_lower))
        });
    if !artist_matches {
        return None;
    }

    let mut score = 10;
    if let Some(ms) = song.duration {
        if (1.0..=7200.0).contains(&duration_sec) {
            let difference = (ms as f64 / 1000.0 - duration_sec).abs();
            if difference > 12.0 {
                return None;
            }
            score += (12.0 - difference).round() as i32;
        }
    }
    Some(score)
}

/// Looks up synced lyrics in NetEase, caching misses separately from LRCLIB.
pub fn fetch_lyrics_with_cache(
    title: &str,
    artist: &str,
    duration_sec: f64,
    dir: &Path,
    now_secs: u64,
) -> Option<LyricsData> {
    let (title, artist) = client::sanitize_metadata(title, artist);
    if title.is_empty() {
        return None;
    }
    if let Some(cached) = cache::load_from_cache(dir, &title, &artist, now_secs) {
        return cached;
    }

    let result = fetch_remote(&title, &artist, duration_sec);
    cache::save_to_cache(dir, &title, &artist, result.as_ref(), now_secs);
    result
}

fn fetch_remote(title: &str, artist: &str, duration_sec: f64) -> Option<LyricsData> {
    let agent = client::http_agent();
    let query = format!("{title} {artist}");
    let url = format!(
        "https://music.163.com/api/search/get?s={}&type=1&limit=10",
        client::url_encode(query.trim())
    );
    let mut response = agent.get(&url).call().ok()?;
    let search: SearchResponse = response.body_mut().read_json().ok()?;
    let mut candidates: Vec<(i32, Song)> = search
        .result?
        .songs
        .into_iter()
        .filter_map(|song| {
            candidate_score(&song, title, artist, duration_sec).map(|score| (score, song))
        })
        .collect();
    candidates.sort_by_key(|a| std::cmp::Reverse(a.0));

    for (_, song) in candidates.into_iter().take(5) {
        let url = format!(
            "https://music.163.com/api/song/lyric?id={}&lv=1&kv=1&tv=-1",
            song.id
        );
        let Some(mut response) = agent.get(&url).call().ok() else {
            continue;
        };
        let Ok(payload) = response.body_mut().read_json::<LyricResponse>() else {
            continue;
        };
        let Some(lrc) = payload.lrc else {
            continue;
        };
        let lines = parse_lrc(&lrc.lyric);
        if !lines.is_empty() {
            return Some(LyricsData { lines });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_song_and_duration() {
        let song = Song {
            id: 1,
            name: "Elements (feat. ZVC)".to_string(),
            artists: vec![Artist {
                name: "John Michael Howell".to_string(),
            }],
            duration: Some(160_816),
        };
        assert!(candidate_score(&song, "Elements", "John Michael Howell and ZVC", 160.0).is_some());
        assert!(candidate_score(&song, "Other Song", "John Michael Howell", 160.0).is_none());
        assert!(candidate_score(&song, "Elements", "Other Artist", 160.0).is_none());
        assert!(candidate_score(&song, "Elements", "John Michael Howell", 190.0).is_none());
    }
}
