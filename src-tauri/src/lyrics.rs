use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::State;

const LRCLIB_GET_URL: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH_URL: &str = "https://lrclib.net/api/search";
const MAX_CACHE_ENTRIES: usize = 128;
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const REQUEST_TIMEOUT_SECS: u64 = 5;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResponse {
    pub found: bool,
    pub instrumental: bool,
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub plain_lines: Vec<String>,
}

impl LyricsResponse {
    fn empty() -> Self {
        Self {
            found: false,
            instrumental: false,
            synced: false,
            lines: Vec::new(),
            plain_lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsQuery {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    duration: Option<f64>,
    instrumental: Option<bool>,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

pub struct LyricsCache {
    client: Client,
    entries: Mutex<HashMap<String, LyricsResponse>>,
}

impl LyricsCache {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .user_agent("Noku/0.1.0 (https://github.com/noku)")
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            client,
            entries: Mutex::new(HashMap::new()),
        }
    }

    fn get(&self, key: &str) -> Option<LyricsResponse> {
        self.entries
            .lock()
            .ok()
            .and_then(|guard| guard.get(key).cloned())
    }

    fn insert(&self, key: String, value: LyricsResponse) {
        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.clear();
            }
            guard.insert(key, value);
        }
    }
}

fn cache_key(query: &LyricsQuery) -> String {
    let dur_sec = query.duration_ms / 1000;
    format!(
        "{}|{}|{}",
        query.artist.trim().to_ascii_lowercase(),
        query.title.trim().to_ascii_lowercase(),
        dur_sec
    )
}

pub fn parse_lrc_timestamp(raw: &str) -> Option<u64> {
    let (min_str, rest) = raw.split_once(':')?;
    let minutes: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_str) = match rest.split_once('.') {
        Some((s, f)) => (s, f),
        None => (rest, "0"),
    };
    let seconds: u64 = sec_str.trim().parse().ok()?;
    if seconds >= 60 {
        return None;
    }
    let frac_digits: String = frac_str
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .take(3)
        .collect();
    let millis: u64 = match frac_digits.len() {
        0 => 0,
        1 => frac_digits.parse::<u64>().ok()? * 100,
        2 => frac_digits.parse::<u64>().ok()? * 10,
        _ => frac_digits.parse::<u64>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1000 + millis)
}

pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();

    for raw_line in lrc.lines() {
        let mut cursor = raw_line.trim();
        let mut timestamps = Vec::new();

        while let Some(after_open) = cursor.strip_prefix('[') {
            let Some((tag, remainder)) = after_open.split_once(']') else {
                break;
            };
            if let Some(time_ms) = parse_lrc_timestamp(tag) {
                timestamps.push(time_ms);
            }
            cursor = remainder.trim_start();
        }

        if timestamps.is_empty() {
            continue;
        }

        let text = cursor.trim().to_string();
        for time_ms in timestamps {
            lines.push(LyricLine {
                time_ms,
                text: text.clone(),
            });
        }
    }

    lines.sort_by_key(|line| line.time_ms);
    lines
}

fn parse_plain_lines(plain: &str) -> Vec<String> {
    plain
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

fn record_to_response(record: LrcLibRecord) -> LyricsResponse {
    if record.instrumental.unwrap_or(false) {
        return LyricsResponse {
            found: true,
            instrumental: true,
            synced: false,
            lines: Vec::new(),
            plain_lines: Vec::new(),
        };
    }

    let synced_lines = record
        .synced_lyrics
        .as_deref()
        .map(parse_lrc)
        .unwrap_or_default();
    let plain_lines = record
        .plain_lyrics
        .as_deref()
        .map(parse_plain_lines)
        .unwrap_or_default();

    let has_synced = synced_lines.iter().any(|l| !l.text.is_empty());
    let found = has_synced || !plain_lines.is_empty();

    LyricsResponse {
        found,
        instrumental: false,
        synced: has_synced,
        lines: synced_lines,
        plain_lines,
    }
}

async fn read_bounded_bytes(response: reqwest::Response) -> Result<Vec<u8>, String> {
    if let Some(len) = response.content_length()
        && len as usize > MAX_RESPONSE_BYTES
    {
        return Err(String::from("Lyrics response exceeded size limit"));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|err| format!("Failed to read lyrics body: {err}"))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(String::from("Lyrics response exceeded size limit"));
    }
    Ok(bytes.to_vec())
}

async fn fetch_exact_record(client: &Client, query: &LyricsQuery) -> Option<LrcLibRecord> {
    let mut params: Vec<(&str, String)> = vec![
        ("track_name", query.title.trim().to_string()),
        ("artist_name", query.artist.trim().to_string()),
    ];
    let album = query.album.trim();
    if !album.is_empty() {
        params.push(("album_name", album.to_string()));
    }
    if query.duration_ms > 0 {
        params.push(("duration", (query.duration_ms / 1000).to_string()));
    }

    let response = client
        .get(LRCLIB_GET_URL)
        .query(&params)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = read_bounded_bytes(response).await.ok()?;
    serde_json::from_slice::<LrcLibRecord>(&bytes).ok()
}

async fn fetch_search_record(client: &Client, query: &LyricsQuery) -> Option<LrcLibRecord> {
    let mut params: Vec<(&str, String)> = vec![("track_name", query.title.trim().to_string())];
    let artist = query.artist.trim();
    if !artist.is_empty() {
        params.push(("artist_name", artist.to_string()));
    }

    let response = client
        .get(LRCLIB_SEARCH_URL)
        .query(&params)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = read_bounded_bytes(response).await.ok()?;
    let candidates = serde_json::from_slice::<Vec<LrcLibRecord>>(&bytes).ok()?;

    let target_sec = (query.duration_ms as f64) / 1000.0;
    candidates.into_iter().min_by(|a, b| {
        let a_synced = a
            .synced_lyrics
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());
        let b_synced = b
            .synced_lyrics
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());
        let synced_ord = b_synced.cmp(&a_synced);
        if synced_ord != std::cmp::Ordering::Equal {
            return synced_ord;
        }
        let a_diff = a
            .duration
            .map(|d| (d - target_sec).abs())
            .unwrap_or(f64::MAX);
        let b_diff = b
            .duration
            .map(|d| (d - target_sec).abs())
            .unwrap_or(f64::MAX);
        a_diff
            .partial_cmp(&b_diff)
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

#[tauri::command]
pub async fn get_track_lyrics(
    cache: State<'_, LyricsCache>,
    query: LyricsQuery,
) -> Result<LyricsResponse, String> {
    if query.title.trim().is_empty() {
        return Ok(LyricsResponse::empty());
    }

    let key = cache_key(&query);
    if let Some(cached) = cache.get(&key) {
        return Ok(cached);
    }

    let exact = fetch_exact_record(&cache.client, &query).await;
    let exact_has_synced = exact
        .as_ref()
        .and_then(|r| r.synced_lyrics.as_deref())
        .is_some_and(|s| !s.trim().is_empty());

    let record = if exact_has_synced {
        exact
    } else {
        match fetch_search_record(&cache.client, &query).await {
            Some(searched)
                if searched
                    .synced_lyrics
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty()) =>
            {
                Some(searched)
            }
            Some(searched) => exact.or(Some(searched)),
            None => exact,
        }
    };

    let result = record
        .map(record_to_response)
        .unwrap_or_else(LyricsResponse::empty);

    cache.insert(key, result.clone());
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_timestamps_and_multi_tag_lines() {
        assert_eq!(parse_lrc_timestamp("00:05.50"), Some(5_500));
        assert_eq!(parse_lrc_timestamp("01:02.125"), Some(62_125));
        assert_eq!(parse_lrc_timestamp("02:10"), Some(130_000));
        assert_eq!(parse_lrc_timestamp("00:75.00"), None);

        let sample = "[ar:Artist]\n[00:10.00][00:30.50] Chorus line\n[00:05.25] First line\n";
        let parsed = parse_lrc(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].time_ms, 5_250);
        assert_eq!(parsed[0].text, "First line");
        assert_eq!(parsed[1].time_ms, 10_000);
        assert_eq!(parsed[1].text, "Chorus line");
        assert_eq!(parsed[2].time_ms, 30_500);
        assert_eq!(parsed[2].text, "Chorus line");
    }

    #[test]
    fn maps_instrumental_and_plain_records() {
        let instrumental = record_to_response(LrcLibRecord {
            duration: Some(180.0),
            instrumental: Some(true),
            synced_lyrics: None,
            plain_lyrics: None,
        });
        assert!(instrumental.found);
        assert!(instrumental.instrumental);
        assert!(!instrumental.synced);

        let plain = record_to_response(LrcLibRecord {
            duration: Some(180.0),
            instrumental: Some(false),
            synced_lyrics: None,
            plain_lyrics: Some(String::from("Line one\n\nLine two")),
        });
        assert!(plain.found);
        assert!(!plain.synced);
        assert_eq!(plain.plain_lines, vec!["Line one", "Line two"]);
    }
}
