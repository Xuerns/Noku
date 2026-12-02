export type TargetFormat =
  | "png"
  | "jpg"
  | "webp"
  | "avif"
  | "ico"
  | "bmp"
  | "tiff"
  | "gif";

export interface TargetFormatOption {
  id: TargetFormat;
  label: string;
  supportsQuality: boolean;
}

export type ResizePreset = "original" | "max1920" | "max1280" | "half";

export interface ResizePresetOption {
  id: ResizePreset;
  label: string;
}

export const RESIZE_PRESETS: readonly ResizePresetOption[] = [
  { id: "original", label: "Orig" },
  { id: "max1920", label: "1920" },
  { id: "max1280", label: "1280" },
  { id: "half", label: "50%" },
];

export const TARGET_FORMATS: readonly TargetFormatOption[] = [
  { id: "webp", label: "WebP", supportsQuality: true },
  { id: "png", label: "PNG", supportsQuality: false },
  { id: "jpg", label: "JPG", supportsQuality: true },
  { id: "avif", label: "AVIF", supportsQuality: true },
  { id: "ico", label: "ICO", supportsQuality: false },
  { id: "bmp", label: "BMP", supportsQuality: false },
  { id: "tiff", label: "TIFF", supportsQuality: false },
  { id: "gif", label: "GIF", supportsQuality: false },
];

export const SUPPORTED_INPUT_EXTENSIONS: readonly string[] = [
  "png",
  "jpg",
  "jpeg",
  "webp",
  "gif",
  "bmp",
  "ico",
  "tiff",
  "tif",
  "tga",
  "qoi",
  "pnm",
  "ppm",
  "pgm",
  "pbm",
  "svg",
];

export interface InspectedImage {
  id: string;
  path: string;
  fileName: string;
  sourceFormat: string;
  width: number;
  height: number;
  sizeBytes: number;
  thumbnail: string | null;
}

export interface SkippedFile {
  path: string;
  fileName: string;
  reason: string;
}

export interface InspectResult {
  items: InspectedImage[];
  skipped: SkippedFile[];
}

export interface ConvertedItemResult {
  sourcePath: string;
  outputPath: string | null;
  fileName: string;
  outputFileName: string | null;
  sourceBytes: number;
  outputBytes: number;
  error: string | null;
}

export interface ConvertBatchSummary {
  results: ConvertedItemResult[];
  succeeded: number;
  failed: number;
  totalSourceBytes: number;
  totalOutputBytes: number;
  targetFormat: TargetFormat;
  targetLabel: string;
  primaryOutputPath: string | null;
  outputFolderName: string | null;
}

export interface ConvertProgressEvent {
  completed: number;
  total: number;
  currentFile: string;
}

export interface SavedNotice {
  id: number;
  title: string;
  detail: string;
  compactText: string;
  primaryOutputPath: string | null;
  failedCount: number;
  durationMs: number;
}

export type ConverterStatus = "idle" | "inspecting" | "ready" | "converting";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  const decimals = unitIndex === 0 ? 0 : value >= 100 ? 0 : 1;
  return `${value.toFixed(decimals)} ${units[unitIndex]}`;
}

export function formatSavingsDelta(sourceBytes: number, outputBytes: number): string {
  if (sourceBytes <= 0 || outputBytes <= 0) {
    return "";
  }
  const delta = Math.round(((outputBytes - sourceBytes) / sourceBytes) * 100);
  if (delta === 0) {
    return "0%";
  }
  return delta > 0 ? `+${delta}%` : `${delta}%`;
}

export function isTargetFormat(value: string | null): value is TargetFormat {
  return TARGET_FORMATS.some((format) => format.id === value);
}

export function isResizePreset(value: string | null): value is ResizePreset {
  return RESIZE_PRESETS.some((preset) => preset.id === value);
}

export function computeResizedDimensions(
  width: number,
  height: number,
  preset: ResizePreset
): { width: number; height: number } {
  if (width <= 0 || height <= 0 || preset === "original") {
    return { width, height };
  }
  if (preset === "half") {
    return {
      width: Math.max(1, Math.floor(width / 2)),
      height: Math.max(1, Math.floor(height / 2)),
    };
  }
  const maxSide = preset === "max1920" ? 1920 : 1280;
  if (width <= maxSide && height <= maxSide) {
    return { width, height };
  }
  const ratio = Math.min(maxSide / width, maxSide / height);
  return {
    width: Math.max(1, Math.round(width * ratio)),
    height: Math.max(1, Math.round(height * ratio)),
  };
}

export function supportsQualityForFormat(format: TargetFormat): boolean {
  return (
    TARGET_FORMATS.find((item) => item.id === format)?.supportsQuality ?? false
  );
}
