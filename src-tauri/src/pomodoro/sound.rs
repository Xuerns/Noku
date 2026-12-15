use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const MAX_CUSTOM_SOUND_BYTES: u64 = 10 * 1024 * 1024;
pub const SUPPORTED_AUDIO_EXTENSIONS: &[&str] = &["mp3", "wav", "ogg", "m4a"];

const CUSTOM_SOUND_STEM: &str = "pomodoro-alert";
const MAX_DISPLAY_NAME_CHARS: usize = 80;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedCustomSound {
    pub file_name: String,
    pub extension: String,
    pub size_bytes: u64,
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|_| String::from("Unable to locate the Pomodoro config directory"))
}

fn sound_path_for(dir: &Path, ext: &str) -> PathBuf {
    dir.join(format!("{CUSTOM_SOUND_STEM}.{ext}"))
}

pub fn validate_extension(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .ok_or_else(|| String::from("Unsupported audio format. Use MP3, WAV, OGG, or M4A."))?;

    if SUPPORTED_AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        Ok(ext)
    } else {
        Err(String::from(
            "Unsupported audio format. Use MP3, WAV, OGG, or M4A.",
        ))
    }
}

pub fn validate_magic_bytes(ext: &str, bytes: &[u8]) -> Result<(), String> {
    let valid = match ext {
        "mp3" => {
            bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
        }
        "wav" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "ogg" => bytes.len() >= 4 && &bytes[0..4] == b"OggS",
        "m4a" => bytes.len() >= 12 && &bytes[4..8] == b"ftyp",
        _ => false,
    };

    if valid {
        Ok(())
    } else {
        Err(String::from(
            "Selected file is not a valid MP3, WAV, OGG, or M4A audio file.",
        ))
    }
}

pub fn sanitize_display_name(path: &Path) -> String {
    let raw = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("custom-alert");
    let cleaned: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_DISPLAY_NAME_CHARS)
        .collect();
    if cleaned.trim().is_empty() {
        String::from("custom-alert")
    } else {
        cleaned
    }
}

pub fn store_custom_sound(app: &AppHandle, source: &Path) -> Result<PickedCustomSound, String> {
    let ext = validate_extension(source)?;
    let metadata = fs::metadata(source)
        .map_err(|_| String::from("Unable to read the selected audio file."))?;
    if !metadata.is_file() {
        return Err(String::from("Selected path is not a regular file."));
    }
    let size_bytes = metadata.len();
    if size_bytes == 0 {
        return Err(String::from("Selected audio file is empty."));
    }
    if size_bytes > MAX_CUSTOM_SOUND_BYTES {
        return Err(String::from("Audio file must be 10 MB or smaller."));
    }

    let bytes =
        fs::read(source).map_err(|_| String::from("Failed to read the selected audio file."))?;
    if bytes.is_empty() || (bytes.len() as u64) > MAX_CUSTOM_SOUND_BYTES {
        return Err(String::from("Audio file must be 10 MB or smaller."));
    }
    validate_magic_bytes(&ext, &bytes)?;

    let dir = config_dir(app)?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Failed to prepare Pomodoro audio directory: {error}"))?;

    let target = sound_path_for(&dir, &ext);
    let temp = dir.join(format!("{CUSTOM_SOUND_STEM}.{ext}.tmp"));
    fs::write(&temp, &bytes)
        .map_err(|error| format!("Failed to store custom alert audio: {error}"))?;
    fs::rename(&temp, &target)
        .map_err(|error| format!("Failed to finalize custom alert audio: {error}"))?;

    for other in SUPPORTED_AUDIO_EXTENSIONS {
        if *other != ext {
            let stale = sound_path_for(&dir, other);
            if stale.exists() {
                let _ = fs::remove_file(stale);
            }
        }
    }

    Ok(PickedCustomSound {
        file_name: sanitize_display_name(source),
        extension: ext,
        size_bytes: bytes.len() as u64,
    })
}

pub fn read_custom_sound(app: &AppHandle) -> Result<Vec<u8>, String> {
    let dir = config_dir(app)?;
    for ext in SUPPORTED_AUDIO_EXTENSIONS {
        let candidate = sound_path_for(&dir, ext);
        if candidate.is_file() {
            let metadata = fs::metadata(&candidate)
                .map_err(|_| String::from("Unable to inspect stored custom alert audio."))?;
            if metadata.len() == 0 || metadata.len() > MAX_CUSTOM_SOUND_BYTES {
                return Err(String::from(
                    "Stored custom alert audio exceeds size limits.",
                ));
            }
            return fs::read(&candidate)
                .map_err(|_| String::from("Failed to read stored custom alert audio."));
        }
    }
    Err(String::from("No custom alert audio is stored."))
}

pub fn remove_custom_sound(app: &AppHandle) -> Result<(), String> {
    let dir = config_dir(app)?;
    for ext in SUPPORTED_AUDIO_EXTENSIONS {
        let candidate = sound_path_for(&dir, ext);
        if candidate.exists() {
            let _ = fs::remove_file(candidate);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_supported_extensions_case_insensitively() {
        assert_eq!(
            validate_extension(Path::new("song.MP3")).as_deref(),
            Ok("mp3")
        );
        assert_eq!(
            validate_extension(Path::new("bell.wav")).as_deref(),
            Ok("wav")
        );
        assert_eq!(
            validate_extension(Path::new("clip.OGG")).as_deref(),
            Ok("ogg")
        );
        assert_eq!(
            validate_extension(Path::new("tone.m4a")).as_deref(),
            Ok("m4a")
        );
        assert!(validate_extension(Path::new("doc.txt")).is_err());
        assert!(validate_extension(Path::new("video.mp4")).is_err());
        assert!(validate_extension(Path::new("lossless.flac")).is_err());
    }

    #[test]
    fn validates_magic_bytes_per_format() {
        assert!(validate_magic_bytes("mp3", b"ID3\x03\x00\x00\x00").is_ok());
        assert!(validate_magic_bytes("mp3", &[0xFF, 0xFB, 0x90, 0x00]).is_ok());
        assert!(validate_magic_bytes("mp3", b"plain text pretending to be mp3").is_err());

        assert!(validate_magic_bytes("wav", b"RIFF\x24\x00\x00\x00WAVEfmt ").is_ok());
        assert!(validate_magic_bytes("wav", b"RIFF\x24\x00\x00\x00AVI ").is_err());

        assert!(validate_magic_bytes("ogg", b"OggS\x00\x02").is_ok());
        assert!(validate_magic_bytes("ogg", b"NotOgg").is_err());

        assert!(validate_magic_bytes("m4a", b"\x00\x00\x00\x20ftypM4A ").is_ok());
        assert!(validate_magic_bytes("m4a", b"random bytes here").is_err());
    }

    #[test]
    fn sanitizes_display_name() {
        assert_eq!(
            sanitize_display_name(Path::new("C:\\Users\\demo\\Music\\my_song.mp3")),
            "my_song.mp3"
        );
    }
}
