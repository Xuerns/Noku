use base64::Engine as _;
use image::codecs::avif::AvifEncoder;
use image::codecs::bmp::BmpEncoder;
use image::codecs::gif::GifEncoder;
use image::codecs::ico::IcoEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::tiff::TiffEncoder;
use image::imageops::FilterType;
use image::{
    DynamicImage, ExtendedColorType, Frame, ImageDecoder, ImageEncoder, ImageFormat, ImageReader,
    Limits, RgbImage, RgbaImage,
};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

const THUMBNAIL_MAX_SIDE: u32 = 96;
const ICO_MAX_SIDE: u32 = 256;
const SVG_MAX_SIDE: u32 = 4096;
const MAX_COLLISION_ATTEMPTS: u32 = 9999;
const MAX_RASTER_INPUT_BYTES: u64 = 100 * 1024 * 1024;
const MAX_SVG_INPUT_BYTES: u64 = 10 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 16_384;
const MAX_DECODE_ALLOC_BYTES: u64 = 128 * 1024 * 1024;

pub fn is_unc_or_network_path(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    if raw.starts_with(r"\\?\UNC\") || raw.starts_with(r"\\?\unc\") {
        return true;
    }
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") {
        return false;
    }
    raw.starts_with(r"\\") || raw.starts_with("//")
}

pub(super) fn canonicalize_local_path(path: &Path) -> Option<PathBuf> {
    if is_unc_or_network_path(path) {
        return None;
    }
    let canonical = fs::canonicalize(path).ok()?;
    if is_unc_or_network_path(&canonical) {
        return None;
    }
    Some(canonical)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TargetFormat {
    Png,
    Jpg,
    Webp,
    Avif,
    Ico,
    Bmp,
    Tiff,
    Gif,
}

impl TargetFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
            Self::Avif => "avif",
            Self::Ico => "ico",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
            Self::Gif => "gif",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpg => "JPG",
            Self::Webp => "WebP",
            Self::Avif => "AVIF",
            Self::Ico => "ICO",
            Self::Bmp => "BMP",
            Self::Tiff => "TIFF",
            Self::Gif => "GIF",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectedImage {
    pub id: String,
    pub path: String,
    pub file_name: String,
    pub source_format: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedFile {
    pub path: String,
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectResult {
    pub items: Vec<InspectedImage>,
    pub skipped: Vec<SkippedFile>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ResizePreset {
    #[default]
    Original,
    Max1920,
    Max1280,
    Half,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub paths: Vec<String>,
    pub target_format: TargetFormat,
    pub quality: u8,
    #[serde(default)]
    pub resize_preset: ResizePreset,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertedItemResult {
    pub source_path: String,
    pub output_path: Option<String>,
    pub file_name: String,
    pub output_file_name: Option<String>,
    pub source_bytes: u64,
    pub output_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertBatchSummary {
    pub results: Vec<ConvertedItemResult>,
    pub succeeded: usize,
    pub failed: usize,
    pub total_source_bytes: u64,
    pub total_output_bytes: u64,
    pub target_format: TargetFormat,
    pub target_label: String,
    pub primary_output_path: Option<String>,
    pub output_folder_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertProgressEvent {
    pub completed: usize,
    pub total: usize,
    pub current_file: String,
}

pub(super) fn file_name_from_path(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(String::from)
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn format_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPG",
        ImageFormat::Gif => "GIF",
        ImageFormat::WebP => "WebP",
        ImageFormat::Pnm => "PNM",
        ImageFormat::Tiff => "TIFF",
        ImageFormat::Tga => "TGA",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Ico => "ICO",
        ImageFormat::Qoi => "QOI",
        ImageFormat::Avif => "AVIF",
        _ => "IMG",
    }
}

fn is_svg_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("svg"))
        .unwrap_or(false)
}

fn image_reader_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    limits
}

fn validate_file_size(path: &Path, max_bytes: u64) -> Result<u64, String> {
    let metadata = fs::metadata(path).map_err(|err| format!("File unavailable: {err}"))?;
    if !metadata.is_file() {
        return Err(String::from("Folders are not supported"));
    }
    let size = metadata.len();
    if size > max_bytes {
        let limit_mb = max_bytes / (1024 * 1024);
        return Err(format!("File exceeds maximum allowed size ({limit_mb} MB)"));
    }
    Ok(size)
}

fn decode_svg(path: &Path) -> Result<DynamicImage, String> {
    validate_file_size(path, MAX_SVG_INPUT_BYTES)?;
    let data = fs::read(path).map_err(|err| format!("Failed to read SVG: {err}"))?;
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&data, &options)
        .map_err(|err| format!("Invalid SVG file: {err}"))?;

    let size = tree.size();
    let base_w = size.width().max(1.0);
    let base_h = size.height().max(1.0);

    let scale = if base_w < 512.0 && base_h < 512.0 {
        (512.0 / base_w.max(base_h)).min(4.0)
    } else if base_w > SVG_MAX_SIDE as f32 || base_h > SVG_MAX_SIDE as f32 {
        (SVG_MAX_SIDE as f32) / base_w.max(base_h)
    } else {
        1.0
    };

    let width = (base_w * scale).round().clamp(1.0, SVG_MAX_SIDE as f32) as u32;
    let height = (base_h * scale).round().clamp(1.0, SVG_MAX_SIDE as f32) as u32;

    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| String::from("Failed to allocate SVG canvas"))?;

    let transform = tiny_skia::Transform::from_scale(width as f32 / base_w, height as f32 / base_h);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for chunk in pixmap.data().as_chunks::<4>().0 {
        let a = chunk[3];
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(chunk);
        } else {
            let alpha = a as u32;
            let r = ((chunk[0] as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
            let g = ((chunk[1] as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
            let b = ((chunk[2] as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }

    let buffer = RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| String::from("Failed to construct RGBA buffer from SVG"))?;
    Ok(DynamicImage::ImageRgba8(buffer))
}

pub(super) fn decode_image_with_format(path: &Path) -> Result<(DynamicImage, String), String> {
    if is_svg_extension(path) {
        let img = decode_svg(path)?;
        return Ok((img, String::from("SVG")));
    }

    validate_file_size(path, MAX_RASTER_INPUT_BYTES)?;

    let mut reader = ImageReader::open(path)
        .map_err(|err| format!("Failed to open file: {err}"))?
        .with_guessed_format()
        .map_err(|err| format!("Failed to inspect file format: {err}"))?;

    reader.limits(image_reader_limits());

    let detected_format = reader
        .format()
        .ok_or_else(|| String::from("Unsupported image format"))?;

    let mut decoder = reader
        .into_decoder()
        .map_err(|err| format!("Failed to decode image: {err}"))?;

    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|err| format!("Failed to read image pixels: {err}"))?;

    if let Some(orient) = orientation {
        image.apply_orientation(orient);
    }

    Ok((image, String::from(format_label(detected_format))))
}

fn composite_rgba_on_white(rgba: &RgbaImage) -> RgbImage {
    let (width, height) = rgba.dimensions();
    let mut rgb = RgbImage::new(width, height);
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let a = pixel[3] as u32;
        if a == 255 {
            rgb.put_pixel(x, y, image::Rgb([pixel[0], pixel[1], pixel[2]]));
        } else if a == 0 {
            rgb.put_pixel(x, y, image::Rgb([255, 255, 255]));
        } else {
            let inv_a = 255 - a;
            let r = ((pixel[0] as u32 * a + 255 * inv_a + 127) / 255) as u8;
            let g = ((pixel[1] as u32 * a + 255 * inv_a + 127) / 255) as u8;
            let b = ((pixel[2] as u32 * a + 255 * inv_a + 127) / 255) as u8;
            rgb.put_pixel(x, y, image::Rgb([r, g, b]));
        }
    }
    rgb
}

pub fn apply_resize_preset(image: DynamicImage, preset: ResizePreset) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    match preset {
        ResizePreset::Original => image,
        ResizePreset::Max1920 => {
            if width <= 1920 && height <= 1920 {
                image
            } else {
                image.resize(1920, 1920, FilterType::Lanczos3)
            }
        }
        ResizePreset::Max1280 => {
            if width <= 1280 && height <= 1280 {
                image
            } else {
                image.resize(1280, 1280, FilterType::Lanczos3)
            }
        }
        ResizePreset::Half => {
            let next_w = (width / 2).max(1);
            let next_h = (height / 2).max(1);
            if next_w == width && next_h == height {
                image
            } else {
                image.resize_exact(next_w, next_h, FilterType::Lanczos3)
            }
        }
    }
}

fn resize_for_ico(image: &DynamicImage) -> RgbaImage {
    if image.width() <= ICO_MAX_SIDE && image.height() <= ICO_MAX_SIDE {
        return image.to_rgba8();
    }
    image
        .resize(ICO_MAX_SIDE, ICO_MAX_SIDE, FilterType::Lanczos3)
        .to_rgba8()
}

fn encode_thumbnail_data_url(image: &DynamicImage) -> Option<String> {
    let thumb = image.thumbnail(THUMBNAIL_MAX_SIDE, THUMBNAIL_MAX_SIDE);
    let rgba = thumb.to_rgba8();
    let mut buf = Vec::new();
    let encoder = PngEncoder::new(&mut buf);
    encoder
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            ExtendedColorType::Rgba8,
        )
        .ok()?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(buf);
    Some(format!("data:image/png;base64,{encoded}"))
}

pub fn encode_image_bytes(
    image: &DynamicImage,
    target_format: TargetFormat,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let clamped_quality = quality.clamp(1, 100);
    let mut buf = Vec::new();

    match target_format {
        TargetFormat::Png => {
            let rgba = image.to_rgba8();
            let encoder = PngEncoder::new(&mut buf);
            encoder
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|err| format!("PNG encode failed: {err}"))?;
        }
        TargetFormat::Jpg => {
            let rgba = image.to_rgba8();
            let rgb = composite_rgba_on_white(&rgba);
            let encoder = JpegEncoder::new_with_quality(&mut buf, clamped_quality);
            encoder
                .write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    ExtendedColorType::Rgb8,
                )
                .map_err(|err| format!("JPEG encode failed: {err}"))?;
        }
        TargetFormat::Webp => {
            let rgba = image.to_rgba8();
            let encoder = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
            let memory = if clamped_quality >= 100 {
                encoder.encode_lossless()
            } else {
                encoder.encode(clamped_quality as f32)
            };
            buf.extend_from_slice(&memory);
        }
        TargetFormat::Avif => {
            let rgba = image.to_rgba8();
            let encoder = AvifEncoder::new_with_speed_quality(&mut buf, 6, clamped_quality);
            encoder
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|err| format!("AVIF encode failed: {err}"))?;
        }
        TargetFormat::Ico => {
            let rgba = resize_for_ico(image);
            let encoder = IcoEncoder::new(&mut buf);
            encoder
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|err| format!("ICO encode failed: {err}"))?;
        }
        TargetFormat::Bmp => {
            let rgba = image.to_rgba8();
            let rgb = composite_rgba_on_white(&rgba);
            let encoder = BmpEncoder::new(&mut buf);
            encoder
                .write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    ExtendedColorType::Rgb8,
                )
                .map_err(|err| format!("BMP encode failed: {err}"))?;
        }
        TargetFormat::Tiff => {
            let rgba = image.to_rgba8();
            let mut cursor = Cursor::new(&mut buf);
            let encoder = TiffEncoder::new(&mut cursor);
            encoder
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    ExtendedColorType::Rgba8,
                )
                .map_err(|err| format!("TIFF encode failed: {err}"))?;
        }
        TargetFormat::Gif => {
            let rgba = image.to_rgba8();
            let mut encoder = GifEncoder::new(&mut buf);
            encoder
                .encode_frame(Frame::new(rgba))
                .map_err(|err| format!("GIF encode failed: {err}"))?;
        }
    }

    Ok(buf)
}

fn write_collision_safe_file(
    source_path: &Path,
    extension: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let parent = source_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("converted");

    for index in 0..=MAX_COLLISION_ATTEMPTS {
        let candidate_name = if index == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({index}).{extension}")
        };
        let candidate_path = parent.join(candidate_name);

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate_path)
        {
            Ok(mut file) => {
                if let Err(err) = file.write_all(bytes) {
                    let _ = fs::remove_file(&candidate_path);
                    return Err(format!("Failed to write output file: {err}"));
                }
                return Ok(candidate_path);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(format!("Failed to create output file: {err}")),
        }
    }

    Err(String::from(
        "Could not allocate unique output filename in target directory",
    ))
}

pub(super) fn inspect_single_path(path_str: &str) -> Result<InspectedImage, SkippedFile> {
    let path = PathBuf::from(path_str);
    let file_name = file_name_from_path(&path);

    if is_unc_or_network_path(&path) {
        return Err(SkippedFile {
            path: path_str.to_string(),
            file_name,
            reason: String::from("Network paths are not supported"),
        });
    }

    let max_bytes = if is_svg_extension(&path) {
        MAX_SVG_INPUT_BYTES
    } else {
        MAX_RASTER_INPUT_BYTES
    };

    let size_bytes = match validate_file_size(&path, max_bytes) {
        Ok(size) => size,
        Err(reason) => {
            return Err(SkippedFile {
                path: path_str.to_string(),
                file_name,
                reason,
            });
        }
    };

    let (image, source_format) = match decode_image_with_format(&path) {
        Ok(decoded) => decoded,
        Err(reason) => {
            return Err(SkippedFile {
                path: path_str.to_string(),
                file_name,
                reason,
            });
        }
    };

    let thumbnail = encode_thumbnail_data_url(&image);
    let id = canonicalize_local_path(&path)
        .map(|canon| canon.to_string_lossy().into_owned())
        .unwrap_or_else(|| path_str.to_string());

    Ok(InspectedImage {
        id,
        path: path_str.to_string(),
        file_name,
        source_format,
        width: image.width(),
        height: image.height(),
        size_bytes,
        thumbnail,
    })
}

pub(super) fn convert_single_path(
    path_str: &str,
    target_format: TargetFormat,
    quality: u8,
    resize_preset: ResizePreset,
) -> ConvertedItemResult {
    let path = PathBuf::from(path_str);
    let file_name = file_name_from_path(&path);

    if is_unc_or_network_path(&path) {
        return ConvertedItemResult {
            source_path: path_str.to_string(),
            output_path: None,
            file_name,
            output_file_name: None,
            source_bytes: 0,
            output_bytes: 0,
            error: Some(String::from("Network paths are not supported")),
        };
    }

    let source_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);

    let decoded = match decode_image_with_format(&path) {
        Ok((image, _)) => apply_resize_preset(image, resize_preset),
        Err(err) => {
            return ConvertedItemResult {
                source_path: path_str.to_string(),
                output_path: None,
                file_name,
                output_file_name: None,
                source_bytes,
                output_bytes: 0,
                error: Some(err),
            };
        }
    };

    let encoded_bytes = match encode_image_bytes(&decoded, target_format, quality) {
        Ok(bytes) => bytes,
        Err(err) => {
            return ConvertedItemResult {
                source_path: path_str.to_string(),
                output_path: None,
                file_name,
                output_file_name: None,
                source_bytes,
                output_bytes: 0,
                error: Some(err),
            };
        }
    };

    let output_bytes = encoded_bytes.len() as u64;
    match write_collision_safe_file(&path, target_format.extension(), &encoded_bytes) {
        Ok(output_path) => {
            let output_file_name = Some(file_name_from_path(&output_path));
            ConvertedItemResult {
                source_path: path_str.to_string(),
                output_path: Some(output_path.to_string_lossy().into_owned()),
                file_name,
                output_file_name,
                source_bytes,
                output_bytes,
                error: None,
            }
        }
        Err(err) => ConvertedItemResult {
            source_path: path_str.to_string(),
            output_path: None,
            file_name,
            output_file_name: None,
            source_bytes,
            output_bytes: 0,
            error: Some(err),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn make_sample_rgba(width: u32, height: u32) -> DynamicImage {
        let mut img = RgbaImage::new(width, height);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            let alpha = if x < width / 2 { 0 } else { 255 };
            *pixel = image::Rgba([(x % 255) as u8, (y % 255) as u8, 180, alpha]);
        }
        DynamicImage::ImageRgba8(img)
    }

    #[test]
    fn converts_rgba_to_all_supported_formats() {
        let sample = make_sample_rgba(64, 48);
        let formats = [
            TargetFormat::Png,
            TargetFormat::Jpg,
            TargetFormat::Webp,
            TargetFormat::Avif,
            TargetFormat::Ico,
            TargetFormat::Bmp,
            TargetFormat::Tiff,
            TargetFormat::Gif,
        ];

        for format in formats {
            let bytes = encode_image_bytes(&sample, format, 85)
                .unwrap_or_else(|err| panic!("Failed to encode {:?}: {err}", format));
            assert!(!bytes.is_empty(), "Empty output for {:?}", format);

            if format != TargetFormat::Avif {
                let decoded = image::load_from_memory(&bytes)
                    .unwrap_or_else(|err| panic!("Failed to decode {:?}: {err}", format));
                assert_eq!(decoded.width(), 64);
                assert_eq!(decoded.height(), 48);
            }
        }
    }

    #[test]
    fn composites_transparent_pixels_onto_white_for_jpg_and_bmp() {
        let sample = make_sample_rgba(16, 16);
        let bmp_bytes = encode_image_bytes(&sample, TargetFormat::Bmp, 90).unwrap();
        let bmp_img = image::load_from_memory(&bmp_bytes).unwrap().to_rgb8();
        assert_eq!(*bmp_img.get_pixel(0, 0), image::Rgb([255, 255, 255]));

        let jpg_bytes = encode_image_bytes(&sample, TargetFormat::Jpg, 100).unwrap();
        let jpg_img = image::load_from_memory(&jpg_bytes).unwrap().to_rgb8();
        let top_left = jpg_img.get_pixel(0, 0);
        assert!(top_left[0] > 245 && top_left[1] > 245 && top_left[2] > 245);
    }

    #[test]
    fn resizes_large_images_proportionally_for_ico() {
        let large = make_sample_rgba(512, 256);
        let ico_bytes = encode_image_bytes(&large, TargetFormat::Ico, 90).unwrap();
        let decoded = image::load_from_memory(&ico_bytes).unwrap();
        assert_eq!(decoded.width(), 256);
        assert_eq!(decoded.height(), 128);
    }

    #[test]
    fn rasterizes_svg_to_png_and_webp() {
        let dir = make_temp_dir("svg");
        let svg_path = dir.join("badge.svg");
        let svg_content = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60"><rect width="120" height="60" fill="#2563eb"/></svg>"##;
        fs::write(&svg_path, svg_content).unwrap();

        let (decoded, format_name) = decode_image_with_format(&svg_path).unwrap();
        assert_eq!(format_name, "SVG");
        assert!(decoded.width() > decoded.height());

        let png = encode_image_bytes(&decoded, TargetFormat::Png, 85).unwrap();
        let webp = encode_image_bytes(&decoded, TargetFormat::Webp, 85).unwrap();
        assert!(!png.is_empty());
        assert!(!webp.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn collision_safe_writer_never_overwrites_existing_files() {
        let dir = make_temp_dir("collision");
        let source = dir.join("photo.png");
        fs::write(&source, b"source").unwrap();

        let first = write_collision_safe_file(&source, "webp", b"one").unwrap();
        let second = write_collision_safe_file(&source, "webp", b"two").unwrap();
        let third = write_collision_safe_file(&source, "webp", b"three").unwrap();

        assert_eq!(file_name_from_path(&first), "photo.webp");
        assert_eq!(file_name_from_path(&second), "photo (1).webp");
        assert_eq!(file_name_from_path(&third), "photo (2).webp");
        assert_eq!(fs::read(&first).unwrap(), b"one");
        assert_eq!(fs::read(&second).unwrap(), b"two");
        assert_eq!(fs::read(&third).unwrap(), b"three");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspect_skips_invalid_files_gracefully() {
        let dir = make_temp_dir("invalid");
        let txt_path = dir.join("notes.txt");
        fs::write(&txt_path, b"not an image").unwrap();

        let result = inspect_single_path(txt_path.to_str().unwrap());
        assert!(result.is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unc_and_network_paths() {
        assert!(is_unc_or_network_path(Path::new(
            r"\\attacker\share\img.png"
        )));
        assert!(is_unc_or_network_path(Path::new(
            r"\\?\UNC\attacker\share\img.png"
        )));
        assert!(is_unc_or_network_path(Path::new(
            "//attacker/share/img.png"
        )));
        assert!(!is_unc_or_network_path(Path::new(r"C:\Users\demo\img.png")));
        assert!(!is_unc_or_network_path(Path::new(
            r"\\?\C:\Users\demo\img.png"
        )));
    }

    #[test]
    fn rejects_oversized_files_before_decoding() {
        let dir = make_temp_dir("oversized");
        let sample_path = dir.join("big.svg");
        fs::write(&sample_path, vec![b'a'; 128]).unwrap();

        assert!(validate_file_size(&sample_path, 64).is_err());
        assert!(validate_file_size(&sample_path, 256).is_ok());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resizes_images_according_to_preset_without_upscaling() {
        let large = make_sample_rgba(3840, 2160);
        let original = apply_resize_preset(large.clone(), ResizePreset::Original);
        assert_eq!((original.width(), original.height()), (3840, 2160));

        let hd = apply_resize_preset(large.clone(), ResizePreset::Max1920);
        assert_eq!((hd.width(), hd.height()), (1920, 1080));

        let mid = apply_resize_preset(large.clone(), ResizePreset::Max1280);
        assert_eq!((mid.width(), mid.height()), (1280, 720));

        let half = apply_resize_preset(large, ResizePreset::Half);
        assert_eq!((half.width(), half.height()), (1920, 1080));

        let small = make_sample_rgba(800, 600);
        let not_upscaled = apply_resize_preset(small.clone(), ResizePreset::Max1920);
        assert_eq!((not_upscaled.width(), not_upscaled.height()), (800, 600));

        let small_half = apply_resize_preset(small, ResizePreset::Half);
        assert_eq!((small_half.width(), small_half.height()), (400, 300));
    }
}
