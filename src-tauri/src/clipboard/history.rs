use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageFormat};
use serde::Serialize;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const MAX_HISTORY_ITEMS: usize = 20;
pub(super) const MAX_TEXT_BYTES: usize = 256 * 1024;
pub const MAX_TOTAL_IMAGE_BYTES: usize = 32 * 1024 * 1024;

const MAX_HTML_BYTES: usize = 512 * 1024;
const MAX_RAW_CF_HTML_BYTES: usize = 1024 * 1024;
const DETAIL_IMAGE_MAX_SIDE: u32 = 960;
const DETAIL_IMAGE_DIRECT_MAX_BYTES: usize = 2 * 1024 * 1024;
const DETAIL_TEXT_MAX_CHARS: usize = 32_768;
const PREVIEW_MAX_CHARS: usize = 360;
const SELF_WRITE_ECHO_WINDOW_MS: u64 = 1_500;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardKind {
    Text,
    Url,
    Image,
}

#[derive(Debug, Clone)]
enum StoredPayload {
    Text {
        plain: String,
        html: Option<String>,
        line_count: usize,
        char_count: usize,
    },
    Url {
        url: String,
        host: String,
        html: Option<String>,
    },
    Image {
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
        thumbnail: String,
    },
}

#[derive(Debug, Clone)]
struct ClipboardEntry {
    id: u64,
    hash: u64,
    copied_at_ms: u64,
    payload: StoredPayload,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItemSummary {
    pub id: u64,
    pub kind: ClipboardKind,
    pub preview: String,
    pub char_count: usize,
    pub line_count: usize,
    pub has_rich_html: bool,
    pub url_host: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub image_bytes: Option<usize>,
    pub thumbnail: Option<String>,
    pub copied_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardSnapshot {
    pub items: Vec<ClipboardItemSummary>,
    pub paused: bool,
    pub capacity: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItemDetail {
    pub id: u64,
    pub kind: ClipboardKind,
    pub full_text: Option<String>,
    pub truncated: bool,
    pub image_data_url: Option<String>,
}

pub(super) enum DetailSource {
    Text {
        id: u64,
        plain: String,
    },
    Url {
        id: u64,
        url: String,
    },
    Image {
        id: u64,
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
        thumbnail: String,
    },
}

#[derive(Debug, Clone)]
pub(super) enum CopyPayload {
    PlainText(String),
    RichHtml { html: String, plain: String },
    ImagePng(Vec<u8>),
}

struct PendingSelfWrite {
    hash: u64,
    recorded_at: Instant,
}

pub struct ClipboardHistory {
    entries: VecDeque<ClipboardEntry>,
    next_id: u64,
    max_items: usize,
    max_total_image_bytes: usize,
    pending_self_write: Option<PendingSelfWrite>,
}

impl ClipboardHistory {
    pub fn new(max_items: usize, max_total_image_bytes: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_items),
            next_id: 1,
            max_items: max_items.max(1),
            max_total_image_bytes,
            pending_self_write: None,
        }
    }

    pub fn record_self_write(&mut self, hash: u64, now: Instant) {
        self.pending_self_write = Some(PendingSelfWrite {
            hash,
            recorded_at: now,
        });
    }

    pub fn consume_if_self_write(&mut self, hash: u64, now: Instant) -> bool {
        let Some(pending) = &self.pending_self_write else {
            return false;
        };
        if now.duration_since(pending.recorded_at)
            > Duration::from_millis(SELF_WRITE_ECHO_WINDOW_MS)
        {
            self.pending_self_write = None;
            return false;
        }
        if pending.hash == hash {
            self.pending_self_write = None;
            return true;
        }
        false
    }

    pub fn push_text(
        &mut self,
        plain: String,
        html: Option<String>,
        copied_at_ms: u64,
    ) -> Option<u64> {
        if plain.is_empty() || plain.len() > MAX_TEXT_BYTES || plain.trim().is_empty() {
            return None;
        }
        let clean_html = html.filter(|fragment| {
            let trimmed = fragment.trim();
            !trimmed.is_empty()
                && fragment.len() <= MAX_HTML_BYTES
                && trimmed.contains('<')
                && trimmed.contains('>')
        });
        let trimmed = plain.trim();
        let (kind_tag, payload) = if let Some(host) = extract_http_url_host(trimmed) {
            (
                2u8,
                StoredPayload::Url {
                    url: trimmed.to_string(),
                    host,
                    html: clean_html,
                },
            )
        } else {
            let line_count = plain.lines().count().max(1);
            let char_count = plain.chars().count();
            (
                1u8,
                StoredPayload::Text {
                    plain,
                    html: clean_html,
                    line_count,
                    char_count,
                },
            )
        };
        let hash = match &payload {
            StoredPayload::Text { plain, .. } => hash_typed_bytes(kind_tag, plain.as_bytes()),
            StoredPayload::Url { url, .. } => hash_typed_bytes(kind_tag, url.as_bytes()),
            StoredPayload::Image { .. } => unreachable!(),
        };
        Some(self.upsert(hash, payload, copied_at_ms))
    }

    pub fn push_encoded_image(
        &mut self,
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
        thumbnail: String,
        copied_at_ms: u64,
    ) -> Option<u64> {
        if png_bytes.is_empty() || png_bytes.len() > self.max_total_image_bytes {
            return None;
        }
        let hash = hash_typed_bytes(3u8, &png_bytes);
        let payload = StoredPayload::Image {
            png_bytes,
            width,
            height,
            thumbnail,
        };
        Some(self.upsert(hash, payload, copied_at_ms))
    }

    fn upsert(&mut self, hash: u64, payload: StoredPayload, copied_at_ms: u64) -> u64 {
        if let Some(pos) = self.entries.iter().position(|entry| entry.hash == hash)
            && let Some(mut existing) = self.entries.remove(pos)
        {
            existing.copied_at_ms = copied_at_ms;
            match (&mut existing.payload, payload) {
                (
                    StoredPayload::Text { html: old_html, .. },
                    StoredPayload::Text { html: new_html, .. },
                )
                | (
                    StoredPayload::Url { html: old_html, .. },
                    StoredPayload::Url { html: new_html, .. },
                ) if new_html.is_some() => {
                    *old_html = new_html;
                }
                _ => {}
            }
            let id = existing.id;
            self.entries.push_front(existing);
            return id;
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push_front(ClipboardEntry {
            id,
            hash,
            copied_at_ms,
            payload,
        });
        self.enforce_limits();
        id
    }

    fn enforce_limits(&mut self) {
        while self.entries.len() > self.max_items {
            self.entries.pop_back();
        }
        while self.total_image_bytes() > self.max_total_image_bytes {
            let Some(oldest_image_idx) = self
                .entries
                .iter()
                .rposition(|entry| matches!(entry.payload, StoredPayload::Image { .. }))
            else {
                break;
            };
            if oldest_image_idx == 0 {
                break;
            }
            self.entries.remove(oldest_image_idx);
        }
    }

    fn total_image_bytes(&self) -> usize {
        self.entries
            .iter()
            .map(|entry| match &entry.payload {
                StoredPayload::Image { png_bytes, .. } => png_bytes.len(),
                _ => 0,
            })
            .sum()
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let Some(pos) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        self.entries.remove(pos);
        true
    }

    pub fn clear(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        self.entries.clear();
        true
    }

    pub(super) fn prepare_copy(
        &mut self,
        id: u64,
        plain_text: bool,
        copied_at_ms: u64,
    ) -> Option<(CopyPayload, u64)> {
        let pos = self.entries.iter().position(|entry| entry.id == id)?;
        let mut entry = self.entries.remove(pos)?;
        entry.copied_at_ms = copied_at_ms;
        let hash = entry.hash;
        let copy_payload = match &entry.payload {
            StoredPayload::Text { plain, html, .. } => {
                if !plain_text {
                    if let Some(fragment) = html {
                        CopyPayload::RichHtml {
                            html: fragment.clone(),
                            plain: plain.clone(),
                        }
                    } else {
                        CopyPayload::PlainText(plain.clone())
                    }
                } else {
                    CopyPayload::PlainText(plain.clone())
                }
            }
            StoredPayload::Url { url, html, .. } => {
                if !plain_text {
                    if let Some(fragment) = html {
                        CopyPayload::RichHtml {
                            html: fragment.clone(),
                            plain: url.clone(),
                        }
                    } else {
                        CopyPayload::PlainText(url.clone())
                    }
                } else {
                    CopyPayload::PlainText(url.clone())
                }
            }
            StoredPayload::Image { png_bytes, .. } => CopyPayload::ImagePng(png_bytes.clone()),
        };
        self.entries.push_front(entry);
        Some((copy_payload, hash))
    }

    pub(super) fn find_url(&self, id: u64) -> Option<String> {
        self.entries.iter().find_map(|entry| {
            if entry.id != id {
                return None;
            }
            match &entry.payload {
                StoredPayload::Url { url, .. } => Some(url.clone()),
                _ => None,
            }
        })
    }

    pub fn summaries(&self) -> Vec<ClipboardItemSummary> {
        self.entries.iter().map(summarize_entry).collect()
    }

    pub(super) fn detail_source(&self, id: u64) -> Option<DetailSource> {
        let entry = self.entries.iter().find(|entry| entry.id == id)?;
        Some(match &entry.payload {
            StoredPayload::Text { plain, .. } => DetailSource::Text {
                id: entry.id,
                plain: plain.clone(),
            },
            StoredPayload::Url { url, .. } => DetailSource::Url {
                id: entry.id,
                url: url.clone(),
            },
            StoredPayload::Image {
                png_bytes,
                width,
                height,
                thumbnail,
            } => DetailSource::Image {
                id: entry.id,
                png_bytes: png_bytes.clone(),
                width: *width,
                height: *height,
                thumbnail: thumbnail.clone(),
            },
        })
    }
}

pub(super) fn build_item_detail(source: DetailSource) -> ClipboardItemDetail {
    match source {
        DetailSource::Text { id, plain } => {
            let (text, truncated) = truncate_detail_text(&plain, DETAIL_TEXT_MAX_CHARS);
            ClipboardItemDetail {
                id,
                kind: ClipboardKind::Text,
                full_text: Some(text),
                truncated,
                image_data_url: None,
            }
        }
        DetailSource::Url { id, url } => ClipboardItemDetail {
            id,
            kind: ClipboardKind::Url,
            full_text: Some(url),
            truncated: false,
            image_data_url: None,
        },
        DetailSource::Image {
            id,
            png_bytes,
            width,
            height,
            thumbnail,
        } => {
            let image_data_url =
                encode_detail_image(&png_bytes, width, height).unwrap_or(thumbnail);
            ClipboardItemDetail {
                id,
                kind: ClipboardKind::Image,
                full_text: None,
                truncated: false,
                image_data_url: Some(image_data_url),
            }
        }
    }
}

fn truncate_detail_text(text: &str, max_chars: usize) -> (String, bool) {
    let mut iter = text.char_indices();
    match iter.nth(max_chars) {
        Some((byte_idx, _)) => (text[..byte_idx].to_string(), true),
        None => (text.to_string(), false),
    }
}

fn encode_detail_image(png_bytes: &[u8], width: u32, height: u32) -> Option<String> {
    if width <= DETAIL_IMAGE_MAX_SIDE
        && height <= DETAIL_IMAGE_MAX_SIDE
        && png_bytes.len() <= DETAIL_IMAGE_DIRECT_MAX_BYTES
    {
        return Some(format!(
            "data:image/png;base64,{}",
            BASE64_STANDARD.encode(png_bytes)
        ));
    }

    let decoded = image::load_from_memory_with_format(png_bytes, ImageFormat::Png).ok()?;
    let preview = decoded
        .thumbnail(DETAIL_IMAGE_MAX_SIDE, DETAIL_IMAGE_MAX_SIDE)
        .to_rgba8();

    let mut out_png = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut out_png, CompressionType::Fast, PngFilterType::Sub);
    encoder
        .write_image(
            preview.as_raw(),
            preview.width(),
            preview.height(),
            ExtendedColorType::Rgba8,
        )
        .ok()?;

    Some(format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(&out_png)
    ))
}

fn summarize_entry(entry: &ClipboardEntry) -> ClipboardItemSummary {
    match &entry.payload {
        StoredPayload::Text {
            plain,
            html,
            line_count,
            char_count,
        } => ClipboardItemSummary {
            id: entry.id,
            kind: ClipboardKind::Text,
            preview: build_single_line_preview(plain, PREVIEW_MAX_CHARS),
            char_count: *char_count,
            line_count: *line_count,
            has_rich_html: html.is_some(),
            url_host: None,
            image_width: None,
            image_height: None,
            image_bytes: None,
            thumbnail: None,
            copied_at_ms: entry.copied_at_ms,
        },
        StoredPayload::Url { url, host, html } => ClipboardItemSummary {
            id: entry.id,
            kind: ClipboardKind::Url,
            preview: build_single_line_preview(url, PREVIEW_MAX_CHARS),
            char_count: url.chars().count(),
            line_count: 1,
            has_rich_html: html.is_some(),
            url_host: Some(host.clone()),
            image_width: None,
            image_height: None,
            image_bytes: None,
            thumbnail: None,
            copied_at_ms: entry.copied_at_ms,
        },
        StoredPayload::Image {
            png_bytes,
            width,
            height,
            thumbnail,
        } => ClipboardItemSummary {
            id: entry.id,
            kind: ClipboardKind::Image,
            preview: format!("{width}x{height} image"),
            char_count: 0,
            line_count: 0,
            has_rich_html: false,
            url_host: None,
            image_width: Some(*width),
            image_height: Some(*height),
            image_bytes: Some(png_bytes.len()),
            thumbnail: Some(thumbnail.clone()),
            copied_at_ms: entry.copied_at_ms,
        },
    }
}

pub fn hash_typed_bytes(kind_tag: u8, bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    hash ^= u64::from(kind_tag);
    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn build_single_line_preview(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    let mut count = 0usize;
    let mut truncated = false;

    for ch in text.trim().chars() {
        let normalized = if ch.is_whitespace() { ' ' } else { ch };
        if normalized == ' ' {
            if prev_space {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        if count >= max_chars {
            truncated = true;
            break;
        }
        out.push(normalized);
        count += 1;
    }

    if truncated {
        let trimmed = out.trim_end();
        let mut final_str = trimmed.to_string();
        final_str.push('…');
        final_str
    } else {
        out
    }
}

pub fn extract_http_url_host(candidate: &str) -> Option<String> {
    if candidate.is_empty() || candidate.len() > 2048 || candidate.chars().any(char::is_whitespace)
    {
        return None;
    }

    let rest = candidate
        .strip_prefix("https://")
        .or_else(|| candidate.strip_prefix("http://"))?;

    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }

    let host_port = authority.rsplit('@').next()?;
    if host_port.is_empty() {
        return None;
    }

    let host = if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        &host_port[1..end]
    } else {
        host_port.split(':').next()?
    };

    if host.is_empty() {
        return None;
    }

    let is_localhost = host.eq_ignore_ascii_case("localhost");
    let has_dot = host.contains('.') && !host.starts_with('.') && !host.ends_with('.');
    let is_ipv6 = host.contains(':');
    if !is_localhost && !has_dot && !is_ipv6 {
        return None;
    }

    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return None;
    }

    let display = host.strip_prefix("www.").unwrap_or(host);
    Some(display.to_ascii_lowercase())
}

pub fn extract_cf_html_fragment(raw_bytes: &[u8]) -> Option<String> {
    if raw_bytes.is_empty() || raw_bytes.len() > MAX_RAW_CF_HTML_BYTES {
        return None;
    }
    let nul_end = raw_bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_bytes.len());
    let payload = &raw_bytes[..nul_end];
    let header_scan_len = payload.len().min(1024);
    let header_text = String::from_utf8_lossy(&payload[..header_scan_len]);

    let mut start_fragment: Option<usize> = None;
    let mut end_fragment: Option<usize> = None;
    let mut start_html: Option<usize> = None;
    let mut end_html: Option<usize> = None;

    for line in header_text.lines() {
        if let Some(val) = line.strip_prefix("StartFragment:") {
            start_fragment = val.trim().parse::<usize>().ok();
        } else if let Some(val) = line.strip_prefix("EndFragment:") {
            end_fragment = val.trim().parse::<usize>().ok();
        } else if let Some(val) = line.strip_prefix("StartHTML:") {
            start_html = val.trim().parse::<usize>().ok();
        } else if let Some(val) = line.strip_prefix("EndHTML:") {
            end_html = val.trim().parse::<usize>().ok();
        }
    }

    let (start, end) = match (start_fragment, end_fragment) {
        (Some(s), Some(e)) if s < e && e <= payload.len() => (s, e),
        _ => match (start_html, end_html) {
            (Some(s), Some(e)) if s < e && e <= payload.len() => (s, e),
            _ => return None,
        },
    };

    if end - start > MAX_HTML_BYTES {
        return None;
    }

    let fragment = std::str::from_utf8(&payload[start..end]).ok()?.trim();
    if fragment.is_empty() || !fragment.contains('<') || !fragment.contains('>') {
        return None;
    }

    Some(fragment.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_fifo_capacity_limit() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        for idx in 0..25 {
            history.push_text(format!("snippet-{idx}"), None, idx as u64);
        }
        let summaries = history.summaries();
        assert_eq!(summaries.len(), 20);
        assert_eq!(summaries[0].preview, "snippet-24");
        assert_eq!(summaries[19].preview, "snippet-5");
    }

    #[test]
    fn deduplicates_and_promotes_existing_entry_to_front() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let first_id = history.push_text(String::from("alpha"), None, 100).unwrap();
        history.push_text(String::from("beta"), None, 200).unwrap();
        let promoted_id = history
            .push_text(
                String::from("alpha"),
                Some(String::from("<b>alpha</b>")),
                300,
            )
            .unwrap();

        assert_eq!(first_id, promoted_id);
        let summaries = history.summaries();
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].id, first_id);
        assert_eq!(summaries[0].copied_at_ms, 300);
        assert!(summaries[0].has_rich_html);
    }

    #[test]
    fn classifies_http_and_https_urls_and_rejects_unsafe_or_multiline() {
        assert_eq!(
            extract_http_url_host("https://www.github.com/tauri-apps/tauri"),
            Some(String::from("github.com"))
        );
        assert_eq!(
            extract_http_url_host("http://localhost:1420/dashboard"),
            Some(String::from("localhost"))
        );
        assert_eq!(extract_http_url_host("javascript:alert(1)"), None);
        assert_eq!(extract_http_url_host("file:///C:/Windows/System32"), None);
        assert_eq!(
            extract_http_url_host("https://example.com\nsecond line"),
            None
        );
        assert_eq!(extract_http_url_host("https://notadomain"), None);
    }

    #[test]
    fn builds_utf8_safe_single_line_preview() {
        let sample = "  hello\n\tworld   🚀🔥✨  ";
        assert_eq!(build_single_line_preview(sample, 100), "hello world 🚀🔥✨");

        let truncated = build_single_line_preview("🦀🚀✨🔥💎", 3);
        assert_eq!(truncated, "🦀🚀✨…");
    }

    #[test]
    fn extracts_cf_html_fragment_safely() {
        let fragment = "<b>Hello Rust</b>";
        let prefix = "<html><body><!--StartFragment-->";
        let suffix = "<!--EndFragment--></body></html>";
        let header_placeholder = "Version:0.9\r\nStartHTML:00000000\r\nEndHTML:00000000\r\nStartFragment:00000000\r\nEndFragment:00000000\r\n";
        let start_html = header_placeholder.len();
        let start_frag = start_html + prefix.len();
        let end_frag = start_frag + fragment.len();
        let end_html = end_frag + suffix.len();
        let raw = format!(
            "Version:0.9\r\nStartHTML:{start_html:08}\r\nEndHTML:{end_html:08}\r\nStartFragment:{start_frag:08}\r\nEndFragment:{end_frag:08}\r\n{prefix}{fragment}{suffix}\0"
        );

        assert_eq!(
            extract_cf_html_fragment(raw.as_bytes()),
            Some(String::from("<b>Hello Rust</b>"))
        );
        assert_eq!(
            extract_cf_html_fragment(b"plain text without headers"),
            None
        );
        assert_eq!(
            extract_cf_html_fragment(b"StartFragment:999\r\nEndFragment:1000\r\nshort"),
            None
        );
    }

    #[test]
    fn evicts_oldest_images_when_byte_budget_exceeded() {
        let mut history = ClipboardHistory::new(20, 100);
        let first = history
            .push_encoded_image(
                vec![1; 60],
                10,
                10,
                String::from("data:image/png;base64,a"),
                1,
            )
            .unwrap();
        let second = history
            .push_encoded_image(
                vec![2; 60],
                20,
                20,
                String::from("data:image/png;base64,b"),
                2,
            )
            .unwrap();

        let summaries = history.summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, second);
        assert_ne!(summaries[0].id, first);
    }

    #[test]
    fn suppresses_self_write_echo_within_window() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let hash = hash_typed_bytes(1, b"hello");
        let now = Instant::now();
        history.record_self_write(hash, now);

        assert!(history.consume_if_self_write(hash, now + Duration::from_millis(100)));
        assert!(!history.consume_if_self_write(hash, now + Duration::from_millis(200)));
    }

    #[test]
    fn prepares_rich_and_plain_copy_modes() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let id = history
            .push_text(
                String::from("const x = 1;"),
                Some(String::from("<code>const x = 1;</code>")),
                10,
            )
            .unwrap();

        let (rich, _) = history.prepare_copy(id, false, 20).unwrap();
        assert!(matches!(rich, CopyPayload::RichHtml { .. }));

        let (plain, _) = history.prepare_copy(id, true, 30).unwrap();
        assert!(matches!(plain, CopyPayload::PlainText(ref s) if s == "const x = 1;"));
    }

    #[test]
    fn builds_full_detail_for_text_url_and_image() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let text_id = history
            .push_text(String::from("line 1\nline 2\nline 3"), None, 10)
            .unwrap();
        let url_id = history
            .push_text(String::from("https://github.com/Xuerns/Noku"), None, 20)
            .unwrap();
        let img_id = history
            .push_encoded_image(
                vec![1, 2, 3, 4],
                120,
                40,
                String::from("data:image/png;base64,thumb"),
                30,
            )
            .unwrap();

        let text_detail = build_item_detail(history.detail_source(text_id).unwrap());
        assert_eq!(text_detail.kind, ClipboardKind::Text);
        assert_eq!(
            text_detail.full_text.as_deref(),
            Some("line 1\nline 2\nline 3")
        );
        assert!(!text_detail.truncated);

        let url_detail = build_item_detail(history.detail_source(url_id).unwrap());
        assert_eq!(url_detail.kind, ClipboardKind::Url);
        assert_eq!(
            url_detail.full_text.as_deref(),
            Some("https://github.com/Xuerns/Noku")
        );

        let img_detail = build_item_detail(history.detail_source(img_id).unwrap());
        assert_eq!(img_detail.kind, ClipboardKind::Image);
        assert!(
            img_detail
                .image_data_url
                .as_deref()
                .is_some_and(|url| url.starts_with("data:image/png;base64,"))
        );
    }

    #[test]
    fn truncates_detail_text_at_char_boundary() {
        let (out, truncated) = truncate_detail_text("abcdef", 4);
        assert_eq!(out, "abcd");
        assert!(truncated);

        let (exact, exact_truncated) = truncate_detail_text("abcd", 4);
        assert_eq!(exact, "abcd");
        assert!(!exact_truncated);
    }
}
