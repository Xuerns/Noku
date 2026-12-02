export type WallpaperFitMode = "fill" | "fit" | "stretch" | "center";

export type WallpaperSort = "newest" | "name";

export interface WallpaperItem {
  path: string;
  fileName: string;
  format: string;
  sizeBytes: number;
  modifiedMs: number;
  width: number;
  height: number;
  thumbnail: string | null;
}

export interface WallpaperPageResponse {
  directory: string | null;
  directoryName: string | null;
  totalItems: number;
  page: number;
  pageSize: number;
  totalPages: number;
  activePath: string | null;
  fitMode: WallpaperFitMode;
  items: WallpaperItem[];
}

export interface WallpaperPreviewResponse {
  path: string;
  width: number;
  height: number;
  preview: string;
}

export interface WallpaperApplyResult {
  activePath: string;
  fitMode: WallpaperFitMode;
}

export const WALLPAPER_PAGE_SIZE = 6;

export const WALLPAPER_FIT_MODES: readonly { id: WallpaperFitMode; label: string }[] = [
  { id: "fill", label: "Fill" },
  { id: "fit", label: "Fit" },
  { id: "stretch", label: "Stretch" },
  { id: "center", label: "Center" },
];

export const WALLPAPER_SORTS: readonly { id: WallpaperSort; label: string }[] = [
  { id: "newest", label: "Newest" },
  { id: "name", label: "Name" },
];

export function formatWallpaperSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const digits = idx === 0 ? 0 : value >= 100 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[idx]}`;
}

export function formatWallpaperDimensions(width: number, height: number): string {
  if (width <= 0 || height <= 0) {
    return "Unknown";
  }
  return `${width} × ${height}`;
}

export function getDisplayStem(fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  if (dot <= 0) {
    return fileName;
  }
  return fileName.slice(0, dot);
}
