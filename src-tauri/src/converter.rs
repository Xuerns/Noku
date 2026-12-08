mod pipeline;

pub(crate) use pipeline::is_unc_or_network_path;

use arboard::{Clipboard, ImageData};
use pipeline::{
    ConvertBatchSummary, ConvertProgressEvent, ConvertRequest, ConvertedItemResult, InspectResult,
    SkippedFile, canonicalize_local_path, convert_single_path, decode_image_with_format,
    file_name_from_path, inspect_single_path,
};
use rayon::prelude::*;
use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_opener::OpenerExt;

const MAX_BATCH_FILES: usize = 64;
const MAX_CONVERTER_THREADS: usize = 4;
const MAX_AUTHORIZED_OUTPUTS: usize = 256;

const SUPPORTED_PICKER_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tiff", "tif", "tga", "qoi", "pnm", "ppm",
    "pgm", "pbm", "svg",
];

fn converter_pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(MAX_CONVERTER_THREADS))
            .unwrap_or(2);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|idx| format!("noku-converter-{idx}"))
            .build()
            .expect("failed to build converter thread pool")
    })
}

pub struct ConverterAccessState {
    authorized_inputs: Mutex<HashSet<PathBuf>>,
    authorized_outputs: Mutex<HashSet<PathBuf>>,
}

impl ConverterAccessState {
    pub fn new() -> Self {
        Self {
            authorized_inputs: Mutex::new(HashSet::new()),
            authorized_outputs: Mutex::new(HashSet::new()),
        }
    }

    pub fn authorize_inputs<I, P>(&self, paths: I) -> Vec<String>
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let mut accepted = Vec::new();
        let Ok(mut guard) = self.authorized_inputs.lock() else {
            return accepted;
        };
        for raw_path in paths {
            let path = raw_path.as_ref();
            let Some(canonical) = canonicalize_local_path(path) else {
                continue;
            };
            guard.insert(canonical);
            accepted.push(path.to_string_lossy().into_owned());
        }
        accepted
    }

    pub fn is_input_authorized(&self, path: &Path) -> bool {
        let Some(canonical) = canonicalize_local_path(path) else {
            return false;
        };
        self.authorized_inputs
            .lock()
            .map(|guard| guard.contains(&canonical))
            .unwrap_or(false)
    }

    pub fn authorize_output(&self, path: &Path) {
        let Some(canonical) = canonicalize_local_path(path) else {
            return;
        };
        if let Ok(mut guard) = self.authorized_outputs.lock() {
            if guard.len() >= MAX_AUTHORIZED_OUTPUTS {
                guard.clear();
            }
            guard.insert(canonical);
        }
    }

    pub fn is_output_authorized(&self, path: &Path) -> bool {
        let Some(canonical) = canonicalize_local_path(path) else {
            return false;
        };
        self.authorized_outputs
            .lock()
            .map(|guard| guard.contains(&canonical))
            .unwrap_or(false)
    }

    pub fn clear_inputs(&self) {
        if let Ok(mut guard) = self.authorized_inputs.lock() {
            guard.clear();
        }
    }
}

#[tauri::command]
pub async fn pick_image_files(
    app: AppHandle,
    access: State<'_, ConverterAccessState>,
) -> Result<Vec<String>, String> {
    let selected = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Select images to convert")
            .add_filter("Images", SUPPORTED_PICKER_EXTENSIONS)
            .blocking_pick_files()
    })
    .await
    .map_err(|err| format!("File picker task failed: {err}"))?;

    let Some(file_paths) = selected else {
        return Ok(Vec::new());
    };

    let local_paths: Vec<PathBuf> = file_paths
        .into_iter()
        .filter_map(|fp| match fp {
            FilePath::Path(path) => Some(path),
            FilePath::Url(_) => None,
        })
        .take(MAX_BATCH_FILES)
        .collect();

    Ok(access.authorize_inputs(&local_paths))
}

#[tauri::command]
pub fn clear_authorized_inputs(access: State<'_, ConverterAccessState>) {
    access.clear_inputs();
}

#[tauri::command]
pub async fn inspect_images(
    access: State<'_, ConverterAccessState>,
    paths: Vec<String>,
) -> Result<InspectResult, String> {
    if paths.len() > MAX_BATCH_FILES {
        return Err(format!(
            "Too many files selected (maximum {MAX_BATCH_FILES} per batch)"
        ));
    }

    let mut allowed = Vec::new();
    let mut skipped = Vec::new();

    for path_str in paths {
        let path = PathBuf::from(&path_str);
        if is_unc_or_network_path(&path) {
            skipped.push(SkippedFile {
                file_name: file_name_from_path(&path),
                path: path_str,
                reason: String::from("Network paths are not supported"),
            });
        } else if !access.is_input_authorized(&path) {
            skipped.push(SkippedFile {
                file_name: file_name_from_path(&path),
                path: path_str,
                reason: String::from("Path is not authorized"),
            });
        } else {
            allowed.push(path_str);
        }
    }

    let outcomes = tauri::async_runtime::spawn_blocking(move || {
        converter_pool().install(|| {
            allowed
                .par_iter()
                .map(|path| inspect_single_path(path))
                .collect::<Vec<_>>()
        })
    })
    .await
    .map_err(|err| format!("Image inspection task failed: {err}"))?;

    let mut items = Vec::new();
    for outcome in outcomes {
        match outcome {
            Ok(item) => items.push(item),
            Err(skip) => skipped.push(skip),
        }
    }

    Ok(InspectResult { items, skipped })
}

#[tauri::command]
pub async fn convert_images(
    app: AppHandle,
    window: WebviewWindow,
    access: State<'_, ConverterAccessState>,
    request: ConvertRequest,
) -> Result<ConvertBatchSummary, String> {
    let total = request.paths.len();
    if total == 0 {
        return Err(String::from("No images queued for conversion"));
    }
    if total > MAX_BATCH_FILES {
        return Err(format!(
            "Too many files queued (maximum {MAX_BATCH_FILES} per batch)"
        ));
    }

    let mut authorized_paths = Vec::with_capacity(total);
    let mut unauthorized_results = Vec::new();

    for path_str in request.paths {
        let path = PathBuf::from(&path_str);
        if is_unc_or_network_path(&path) {
            unauthorized_results.push(ConvertedItemResult {
                file_name: file_name_from_path(&path),
                source_path: path_str,
                output_path: None,
                output_file_name: None,
                source_bytes: 0,
                output_bytes: 0,
                error: Some(String::from("Network paths are not supported")),
            });
        } else if !access.is_input_authorized(&path) {
            unauthorized_results.push(ConvertedItemResult {
                file_name: file_name_from_path(&path),
                source_path: path_str,
                output_path: None,
                output_file_name: None,
                source_bytes: 0,
                output_bytes: 0,
                error: Some(String::from("Path is not authorized")),
            });
        } else {
            authorized_paths.push(path_str);
        }
    }

    let target_format = request.target_format;
    let quality = request.quality;
    let resize_preset = request.resize_preset;
    let initial_completed = unauthorized_results.len();
    let window_label = window.label().to_string();

    let mut results = tauri::async_runtime::spawn_blocking(move || {
        let completed_counter = Arc::new(AtomicUsize::new(initial_completed));
        converter_pool().install(|| {
            authorized_paths
                .par_iter()
                .map(|path| {
                    let result = convert_single_path(path, target_format, quality, resize_preset);
                    let completed = completed_counter.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = app.emit_to(
                        &window_label,
                        "convert-progress",
                        ConvertProgressEvent {
                            completed,
                            total,
                            current_file: result.file_name.clone(),
                        },
                    );
                    result
                })
                .collect::<Vec<_>>()
        })
    })
    .await
    .map_err(|err| format!("Image conversion task failed: {err}"))?;

    results.extend(unauthorized_results);

    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut total_source_bytes = 0u64;
    let mut total_output_bytes = 0u64;
    let mut primary_output_path: Option<String> = None;

    for item in &results {
        if item.error.is_none() {
            succeeded += 1;
            total_source_bytes = total_source_bytes.saturating_add(item.source_bytes);
            total_output_bytes = total_output_bytes.saturating_add(item.output_bytes);
            if let Some(out_str) = item.output_path.as_deref() {
                access.authorize_output(Path::new(out_str));
                if primary_output_path.is_none() {
                    primary_output_path = Some(out_str.to_string());
                }
            }
        } else {
            failed += 1;
        }
    }

    let output_folder_name = primary_output_path.as_deref().and_then(|out| {
        Path::new(out)
            .parent()
            .and_then(|dir| dir.file_name())
            .and_then(|name| name.to_str())
            .map(String::from)
    });

    Ok(ConvertBatchSummary {
        results,
        succeeded,
        failed,
        total_source_bytes,
        total_output_bytes,
        target_format,
        target_label: String::from(target_format.label()),
        primary_output_path,
        output_folder_name,
    })
}

#[tauri::command]
pub fn reveal_converted_file(
    app: AppHandle,
    access: State<'_, ConverterAccessState>,
    path: String,
) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if is_unc_or_network_path(&target) {
        return Err(String::from("Network paths are not supported"));
    }
    if !access.is_output_authorized(&target) {
        return Err(String::from("Output path is not authorized"));
    }
    app.opener()
        .reveal_item_in_dir(target)
        .map_err(|err| format!("Failed to reveal file in folder: {err}"))
}

#[tauri::command]
pub async fn copy_converted_image(
    access: State<'_, ConverterAccessState>,
    path: String,
) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if is_unc_or_network_path(&target) {
        return Err(String::from("Network paths are not supported"));
    }
    if !access.is_output_authorized(&target) {
        return Err(String::from("Output path is not authorized"));
    }

    tauri::async_runtime::spawn_blocking(move || {
        let (decoded, _) = decode_image_with_format(&target)?;
        let rgba = decoded.to_rgba8();
        let width = rgba.width() as usize;
        let height = rgba.height() as usize;
        let raw = rgba.into_raw();
        let mut clipboard =
            Clipboard::new().map_err(|err| format!("Failed to access clipboard: {err}"))?;
        clipboard
            .set_image(ImageData {
                width,
                height,
                bytes: Cow::Owned(raw),
            })
            .map_err(|err| format!("Failed to copy image to clipboard: {err}"))
    })
    .await
    .map_err(|err| format!("Clipboard task failed: {err}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("noku_converter_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn enforces_authorized_input_and_output_paths() {
        let dir = make_temp_dir("auth");
        let input = dir.join("input.png");
        let output = dir.join("input.webp");
        fs::write(&input, b"in").unwrap();
        fs::write(&output, b"out").unwrap();

        let access = ConverterAccessState::new();
        assert!(!access.is_input_authorized(&input));
        assert!(!access.is_output_authorized(&output));

        let accepted = access.authorize_inputs([&input]);
        assert_eq!(accepted.len(), 1);
        assert!(access.is_input_authorized(&input));
        assert!(!access.is_output_authorized(&input));

        access.authorize_output(&output);
        assert!(access.is_output_authorized(&output));

        access.clear_inputs();
        assert!(!access.is_input_authorized(&input));
        assert!(access.is_output_authorized(&output));

        let _ = fs::remove_dir_all(&dir);
    }
}
