use serde::Serialize;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub active: bool,
    pub is_playing: bool,
    pub status: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub thumbnail: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub last_updated_ms: u64,
    pub can_play_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            active: false,
            is_playing: false,
            status: String::from("closed"),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source_app: String::new(),
            thumbnail: None,
            position_ms: 0,
            duration_ms: 0,
            last_updated_ms: 0,
            can_play_pause: false,
            can_next: false,
            can_previous: false,
            can_seek: false,
        }
    }
}

pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
    Seek(u64),
}

enum WorkerMessage {
    SessionChanged,
    RefreshMetadata,
    RefreshState,
    Command(MediaCommand),
}

pub struct MediaController {
    state: Arc<Mutex<MediaState>>,
    tx: Mutex<Option<Sender<WorkerMessage>>>,
}

impl MediaController {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(MediaState::default())),
            tx: Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> MediaState {
        self.state
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn start(&self, app: AppHandle) {
        let (tx, rx) = mpsc::channel();
        if let Ok(mut guard) = self.tx.lock() {
            *guard = Some(tx.clone());
        }
        let shared_state = Arc::clone(&self.state);
        std::thread::Builder::new()
            .name(String::from("noku-media-worker"))
            .spawn(move || {
                run_worker(app, shared_state, tx, rx);
            })
            .ok();
    }

    pub fn send_command(&self, command: MediaCommand) -> Result<(), String> {
        let guard = self
            .tx
            .lock()
            .map_err(|_| String::from("Failed to lock media controller"))?;
        let Some(tx) = guard.as_ref() else {
            return Err(String::from("Media worker is not running"));
        };
        tx.send(WorkerMessage::Command(command))
            .map_err(|_| String::from("Failed to dispatch media command"))
    }
}

#[tauri::command]
pub fn get_media_state(controller: State<'_, MediaController>) -> MediaState {
    controller.snapshot()
}

#[tauri::command]
pub fn media_toggle_play_pause(controller: State<'_, MediaController>) -> Result<(), String> {
    controller.send_command(MediaCommand::TogglePlayPause)
}

#[tauri::command]
pub fn media_next(controller: State<'_, MediaController>) -> Result<(), String> {
    controller.send_command(MediaCommand::Next)
}

#[tauri::command]
pub fn media_previous(controller: State<'_, MediaController>) -> Result<(), String> {
    controller.send_command(MediaCommand::Previous)
}

#[tauri::command]
pub fn media_seek(
    controller: State<'_, MediaController>,
    position_ms: u64,
) -> Result<(), String> {
    controller.send_command(MediaCommand::Seek(position_ms))
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn normalize_source_app(aumid: &str) -> String {
    let trimmed = aumid.trim();
    if trimmed.is_empty() {
        return String::from("Media");
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("spotify") {
        return String::from("Spotify");
    }
    if lower.contains("chrome") {
        return String::from("Chrome");
    }
    if lower.contains("msedge") || lower.contains("microsoftedge") {
        return String::from("Edge");
    }
    if lower.contains("firefox") || lower.contains("mozilla") {
        return String::from("Firefox");
    }
    if lower.contains("brave") {
        return String::from("Brave");
    }
    if lower.contains("opera") {
        return String::from("Opera");
    }
    if lower.contains("vivaldi") {
        return String::from("Vivaldi");
    }
    if lower.contains("applemusic") {
        return String::from("Apple Music");
    }
    if lower.contains("tidal") {
        return String::from("TIDAL");
    }
    if lower.contains("vlc") {
        return String::from("VLC");
    }
    if lower.contains("foobar") {
        return String::from("foobar2000");
    }
    if lower.contains("zunemusic") || lower.contains("mediaplayer") {
        return String::from("Media Player");
    }

    let segment = trimmed
        .rsplit(['\\', '/', '!'])
        .next()
        .unwrap_or(trimmed);
    let cleaned = segment
        .strip_suffix(".exe")
        .or_else(|| segment.strip_suffix(".EXE"))
        .unwrap_or(segment);
    let short = cleaned.split('_').next().unwrap_or(cleaned).trim();
    if short.is_empty() {
        String::from("Media")
    } else {
        short.to_string()
    }
}

pub fn detect_image_mime(content_type: &str, bytes: &[u8]) -> &'static str {
    let lower = content_type.trim().to_ascii_lowercase();
    if lower.contains("jpeg") || lower.contains("jpg") {
        return "image/jpeg";
    }
    if lower.contains("png") {
        return "image/png";
    }
    if lower.contains("webp") {
        return "image/webp";
    }
    if lower.contains("bmp") {
        return "image/bmp";
    }

    if bytes.len() >= 8 && bytes[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return "image/png";
    }
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return "image/jpeg";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp";
    }
    "image/png"
}

pub fn compute_position_ms(
    raw_position_100ns: i64,
    raw_duration_100ns: i64,
    last_updated_win_100ns: i64,
    now_unix_millis: u64,
    is_playing: bool,
) -> (u64, u64) {
    const WINDOWS_TO_UNIX_EPOCH_100NS: i64 = 116_444_736_000_000_000;

    let duration_ms = if raw_duration_100ns > 0 {
        (raw_duration_100ns / 10_000) as u64
    } else {
        0
    };

    let mut position_ms = if raw_position_100ns > 0 {
        (raw_position_100ns / 10_000) as u64
    } else {
        0
    };

    if is_playing && last_updated_win_100ns > WINDOWS_TO_UNIX_EPOCH_100NS {
        let updated_unix_ms =
            ((last_updated_win_100ns - WINDOWS_TO_UNIX_EPOCH_100NS) / 10_000) as u64;
        if now_unix_millis > updated_unix_ms {
            let delta = now_unix_millis - updated_unix_ms;
            if delta < 86_400_000 {
                position_ms = position_ms.saturating_add(delta);
            }
        }
    }

    if duration_ms > 0 && position_ms > duration_ms {
        position_ms = duration_ms;
    }

    (position_ms, duration_ms)
}

#[cfg(not(windows))]
fn run_worker(
    _app: AppHandle,
    _shared_state: Arc<Mutex<MediaState>>,
    _tx: Sender<WorkerMessage>,
    rx: Receiver<WorkerMessage>,
) {
    while rx.recv().is_ok() {}
}

#[cfg(windows)]
fn run_worker(
    app: AppHandle,
    shared_state: Arc<Mutex<MediaState>>,
    tx: Sender<WorkerMessage>,
    rx: Receiver<WorkerMessage>,
) {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Control::{
        CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
        PlaybackInfoChangedEventArgs, TimelinePropertiesChangedEventArgs,
    };
    use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference, InputStreamOptions};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    const MAX_THUMBNAIL_BYTES: u32 = 2 * 1024 * 1024;

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let _com_guard = ComGuard(com_ok);

    let Ok(request) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return;
    };
    let Ok(manager) = request.join() else {
        return;
    };

    let tx_session = tx.clone();
    let _manager_token = manager
        .CurrentSessionChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_session.send(WorkerMessage::SessionChanged);
            Ok(())
        }))
        .ok();

    struct TrackedSession {
        session: GlobalSystemMediaTransportControlsSession,
        source_id: String,
        media_token: Option<i64>,
        playback_token: Option<i64>,
        timeline_token: Option<i64>,
    }

    impl TrackedSession {
        fn detach(self) {
            if let Some(token) = self.media_token {
                let _ = self.session.RemoveMediaPropertiesChanged(token);
            }
            if let Some(token) = self.playback_token {
                let _ = self.session.RemovePlaybackInfoChanged(token);
            }
            if let Some(token) = self.timeline_token {
                let _ = self.session.RemoveTimelinePropertiesChanged(token);
            }
        }
    }

    struct ThumbnailCache {
        key: String,
        data_url: Option<String>,
    }

    let mut thumb_cache = ThumbnailCache {
        key: String::new(),
        data_url: None,
    };

    let pick_session = |mgr: &GlobalSystemMediaTransportControlsSessionManager|
     -> Option<GlobalSystemMediaTransportControlsSession> {
        let is_usable = |s: &GlobalSystemMediaTransportControlsSession| -> Option<bool> {
            let info = s.GetPlaybackInfo().ok()?;
            let status = info.PlaybackStatus().ok()?;
            match status {
                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => Some(true),
                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused
                | GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing
                | GlobalSystemMediaTransportControlsSessionPlaybackStatus::Opened => Some(false),
                _ => None,
            }
        };

        if let Ok(current) = mgr.GetCurrentSession() {
            if is_usable(&current).is_some() {
                return Some(current);
            }
        }

        let sessions = mgr.GetSessions().ok()?;
        let count = sessions.Size().ok()?;
        let mut paused_fallback = None;
        for idx in 0..count {
            let Ok(candidate) = sessions.GetAt(idx) else {
                continue;
            };
            match is_usable(&candidate) {
                Some(true) => return Some(candidate),
                Some(false) if paused_fallback.is_none() => paused_fallback = Some(candidate),
                _ => {}
            }
        }
        paused_fallback
    };

    let attach_session = |session: GlobalSystemMediaTransportControlsSession,
                          tx_ref: &Sender<WorkerMessage>|
     -> TrackedSession {
        let source_id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();

        let tx_meta = tx_ref.clone();
        let media_token = session
            .MediaPropertiesChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                MediaPropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx_meta.send(WorkerMessage::RefreshMetadata);
                Ok(())
            }))
            .ok();

        let tx_play = tx_ref.clone();
        let playback_token = session
            .PlaybackInfoChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                PlaybackInfoChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx_play.send(WorkerMessage::RefreshState);
                Ok(())
            }))
            .ok();

        let tx_time = tx_ref.clone();
        let timeline_token = session
            .TimelinePropertiesChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSession,
                TimelinePropertiesChangedEventArgs,
            >::new(move |_, _| {
                let _ = tx_time.send(WorkerMessage::RefreshState);
                Ok(())
            }))
            .ok();

        TrackedSession {
            session,
            source_id,
            media_token,
            playback_token,
            timeline_token,
        }
    };

    let read_thumbnail = |thumb_ref: IRandomAccessStreamReference| -> Option<String> {
        let stream = thumb_ref.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > MAX_THUMBNAIL_BYTES as u64 {
            return None;
        }
        let content_type = stream
            .ContentType()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        let _ = reader.SetInputStreamOptions(InputStreamOptions::ReadAhead);
        let loaded = reader.LoadAsync(size as u32).ok()?.join().ok()?;
        if loaded == 0 {
            return None;
        }
        let mut bytes = vec![0u8; loaded as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        let mime = detect_image_mime(&content_type, &bytes);
        Some(format!("data:{mime};base64,{}", STANDARD.encode(&bytes)))
    };

    let build_state = |tracked: Option<&TrackedSession>,
                       cache: &mut ThumbnailCache,
                       force_thumbnail: bool|
     -> MediaState {
        let Some(active_session) = tracked else {
            cache.key.clear();
            cache.data_url = None;
            return MediaState::default();
        };

        let Ok(playback_info) = active_session.session.GetPlaybackInfo() else {
            return MediaState::default();
        };
        let Ok(playback_status) = playback_info.PlaybackStatus() else {
            return MediaState::default();
        };

        let (is_playing, status) = match playback_status {
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => {
                (true, String::from("playing"))
            }
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => {
                (false, String::from("paused"))
            }
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing
            | GlobalSystemMediaTransportControlsSessionPlaybackStatus::Opened => {
                (false, String::from("paused"))
            }
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped => {
                return MediaState::default();
            }
            _ => return MediaState::default(),
        };

        let props = active_session
            .session
            .TryGetMediaPropertiesAsync()
            .ok()
            .and_then(|op| op.join().ok());

        let (title, artist, album, thumb_ref) = match props {
            Some(p) => (
                p.Title().map(|s| s.to_string()).unwrap_or_default(),
                p.Artist().map(|s| s.to_string()).unwrap_or_default(),
                p.AlbumTitle().map(|s| s.to_string()).unwrap_or_default(),
                p.Thumbnail().ok(),
            ),
            None => (String::new(), String::new(), String::new(), None),
        };

        if title.trim().is_empty() && artist.trim().is_empty() {
            return MediaState::default();
        }

        let cache_key = format!(
            "{}|{}|{}|{}",
            active_session.source_id, title, artist, album
        );
        if cache.key != cache_key || force_thumbnail {
            let next_thumb = thumb_ref.and_then(read_thumbnail);
            if cache.key != cache_key || next_thumb.is_some() {
                cache.key = cache_key;
                cache.data_url = next_thumb;
            }
        }

        let controls = playback_info.Controls().ok();
        let can_play_pause = controls
            .as_ref()
            .and_then(|c| c.IsPlayPauseToggleEnabled().ok())
            .unwrap_or(true);
        let can_next = controls
            .as_ref()
            .and_then(|c| c.IsNextEnabled().ok())
            .unwrap_or(false);
        let can_previous = controls
            .as_ref()
            .and_then(|c| c.IsPreviousEnabled().ok())
            .unwrap_or(false);
        let can_seek = controls
            .as_ref()
            .and_then(|c| c.IsPlaybackPositionEnabled().ok())
            .unwrap_or(false);

        let now_ms = now_unix_ms();
        let (position_ms, duration_ms) = active_session
            .session
            .GetTimelineProperties()
            .ok()
            .map(|timeline| {
                let raw_pos = timeline.Position().map(|t| t.Duration).unwrap_or(0);
                let raw_end = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
                let raw_updated = timeline
                    .LastUpdatedTime()
                    .map(|t| t.UniversalTime)
                    .unwrap_or(0);
                compute_position_ms(raw_pos, raw_end, raw_updated, now_ms, is_playing)
            })
            .unwrap_or((0, 0));

        MediaState {
            active: true,
            is_playing,
            status,
            title,
            artist,
            album,
            source_app: normalize_source_app(&active_session.source_id),
            thumbnail: cache.data_url.clone(),
            position_ms,
            duration_ms,
            last_updated_ms: now_ms,
            can_play_pause,
            can_next,
            can_previous,
            can_seek: can_seek && duration_ms > 0,
        }
    };

    let publish_state = |next: MediaState, last_emitted: &mut Option<MediaState>| {
        let changed = match last_emitted {
            Some(prev) => {
                prev.active != next.active
                    || prev.is_playing != next.is_playing
                    || prev.status != next.status
                    || prev.title != next.title
                    || prev.artist != next.artist
                    || prev.album != next.album
                    || prev.source_app != next.source_app
                    || prev.thumbnail != next.thumbnail
                    || prev.duration_ms != next.duration_ms
                    || prev.can_play_pause != next.can_play_pause
                    || prev.can_next != next.can_next
                    || prev.can_previous != next.can_previous
                    || prev.can_seek != next.can_seek
                    || prev.position_ms.abs_diff(next.position_ms) >= 1200
            }
            None => true,
        };

        if let Ok(mut guard) = shared_state.lock() {
            *guard = next.clone();
        }
        if changed {
            let _ = app.emit("media-state", &next);
            *last_emitted = Some(next);
        }
    };

    let mut tracked: Option<TrackedSession> =
        pick_session(&manager).map(|s| attach_session(s, &tx));
    let mut last_emitted: Option<MediaState> = None;

    let initial = build_state(tracked.as_ref(), &mut thumb_cache, true);
    publish_state(initial, &mut last_emitted);

    loop {
        let timeout = if tracked.is_some() {
            Duration::from_millis(1000)
        } else {
            Duration::from_millis(2500)
        };

        let msg = match rx.recv_timeout(timeout) {
            Ok(m) => Some(m),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };

        let mut recheck_session = msg.is_none();
        let mut force_thumb = false;

        let mut pending = Vec::new();
        if let Some(first) = msg {
            pending.push(first);
        }
        while let Ok(more) = rx.try_recv() {
            pending.push(more);
        }

        for item in pending {
            match item {
                WorkerMessage::SessionChanged => {
                    recheck_session = true;
                    force_thumb = true;
                }
                WorkerMessage::RefreshMetadata => {
                    force_thumb = true;
                }
                WorkerMessage::RefreshState => {}
                WorkerMessage::Command(cmd) => {
                    if let Some(active_session) = tracked.as_ref() {
                        match cmd {
                            MediaCommand::TogglePlayPause => {
                                if let Ok(op) = active_session.session.TryTogglePlayPauseAsync() {
                                    let _ = op.join();
                                }
                            }
                            MediaCommand::Next => {
                                if let Ok(op) = active_session.session.TrySkipNextAsync() {
                                    let _ = op.join();
                                }
                            }
                            MediaCommand::Previous => {
                                if let Ok(op) = active_session.session.TrySkipPreviousAsync() {
                                    let _ = op.join();
                                }
                            }
                            MediaCommand::Seek(pos_ms) => {
                                let pos_100ns = (pos_ms as i64).saturating_mul(10_000);
                                if let Ok(op) = active_session
                                    .session
                                    .TryChangePlaybackPositionAsync(pos_100ns)
                                {
                                    let _ = op.join();
                                }
                            }
                        }
                    }
                }
            }
        }

        if recheck_session {
            let next_session = pick_session(&manager);
            let next_id = next_session
                .as_ref()
                .and_then(|s| s.SourceAppUserModelId().ok())
                .map(|s| s.to_string());
            let current_id = tracked.as_ref().map(|t| t.source_id.clone());

            let should_replace = match (&next_session, &tracked) {
                (None, Some(_)) => true,
                (Some(_), None) => true,
                (Some(_), Some(_)) => next_id != current_id,
                (None, None) => false,
            };

            if should_replace {
                if let Some(old) = tracked.take() {
                    old.detach();
                }
                if let Some(new_sess) = next_session {
                    tracked = Some(attach_session(new_sess, &tx));
                    force_thumb = true;
                }
            }
        }

        let next_state = build_state(tracked.as_ref(), &mut thumb_cache, force_thumb);
        publish_state(next_state, &mut last_emitted);
    }

    if let Some(old) = tracked {
        old.detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{compute_position_ms, detect_image_mime, normalize_source_app};

    #[test]
    fn normalizes_known_aumids() {
        assert_eq!(normalize_source_app("Spotify.exe"), "Spotify");
        assert_eq!(
            normalize_source_app("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(normalize_source_app("Chrome"), "Chrome");
        assert_eq!(normalize_source_app("MSEdge"), "Edge");
        assert_eq!(normalize_source_app("vlc.exe"), "VLC");
        assert_eq!(normalize_source_app(""), "Media");
    }

    #[test]
    fn detects_image_mime_types() {
        assert_eq!(detect_image_mime("image/jpeg", &[]), "image/jpeg");
        assert_eq!(
            detect_image_mime("", &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
            "image/png"
        );
        assert_eq!(detect_image_mime("", &[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
        assert_eq!(
            detect_image_mime("", b"RIFF\x00\x00\x00\x00WEBP"),
            "image/webp"
        );
    }

    #[test]
    fn computes_and_clamps_timeline_position() {
        let base_unix_ms: u64 = 1_700_000_000_000;
        let win_100ns = (base_unix_ms as i64) * 10_000 + 116_444_736_000_000_000;

        let (pos_playing, dur) = compute_position_ms(
            30_000 * 10_000,
            180_000 * 10_000,
            win_100ns,
            base_unix_ms + 5_000,
            true,
        );
        assert_eq!(pos_playing, 35_000);
        assert_eq!(dur, 180_000);

        let (pos_paused, _) = compute_position_ms(
            30_000 * 10_000,
            180_000 * 10_000,
            win_100ns,
            base_unix_ms + 5_000,
            false,
        );
        assert_eq!(pos_paused, 30_000);

        let (pos_clamped, _) = compute_position_ms(
            178_000 * 10_000,
            180_000 * 10_000,
            win_100ns,
            base_unix_ms + 10_000,
            true,
        );
        assert_eq!(pos_clamped, 180_000);
    }
}
