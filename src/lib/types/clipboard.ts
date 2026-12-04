import { formatBytes } from "$lib/types/converter";

export type ClipboardKind = "text" | "url" | "image";

export type ClipboardFilter = "all" | ClipboardKind;

export interface ClipboardFilterOption {
  id: ClipboardFilter;
  label: string;
}

export const CLIPBOARD_FILTERS: readonly ClipboardFilterOption[] = [
  { id: "all", label: "All" },
  { id: "text", label: "Text" },
  { id: "url", label: "URL" },
  { id: "image", label: "Image" },
];

export interface ClipboardItemSummary {
  id: number;
  kind: ClipboardKind;
  preview: string;
  charCount: number;
  lineCount: number;
  hasRichHtml: boolean;
  urlHost: string | null;
  imageWidth: number | null;
  imageHeight: number | null;
  imageBytes: number | null;
  thumbnail: string | null;
  copiedAtMs: number;
}

export interface ClipboardSnapshot {
  items: ClipboardItemSummary[];
  paused: boolean;
  capacity: number;
}

export interface ClipboardItemDetail {
  id: number;
  kind: ClipboardKind;
  fullText: string | null;
  truncated: boolean;
  imageDataUrl: string | null;
}

export function formatRelativeAge(copiedAtMs: number, nowMs: number): string {
  const diffSec = Math.max(0, Math.floor((nowMs - copiedAtMs) / 1000));
  if (diffSec < 10) {
    return "now";
  }
  if (diffSec < 60) {
    return `${diffSec}s`;
  }
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) {
    return `${diffMin}m`;
  }
  const diffHour = Math.floor(diffMin / 60);
  if (diffHour < 24) {
    return `${diffHour}h`;
  }
  const diffDay = Math.floor(diffHour / 24);
  return `${diffDay}d`;
}

export function formatClipboardMeta(item: ClipboardItemSummary): string {
  if (item.kind === "image") {
    const dims =
      item.imageWidth && item.imageHeight
        ? `${item.imageWidth}×${item.imageHeight}`
        : "Image";
    const size = item.imageBytes ? formatBytes(item.imageBytes) : "";
    return size ? `${dims} · ${size}` : dims;
  }
  if (item.kind === "url") {
    const parts = [item.urlHost ?? "URL"];
    if (item.hasRichHtml) {
      parts.push("Rich");
    }
    return parts.join(" · ");
  }
  const parts: string[] = [];
  if (item.lineCount > 1) {
    parts.push(`${item.lineCount}L`);
  }
  parts.push(`${item.charCount}ch`);
  if (item.hasRichHtml) {
    parts.push("Rich");
  }
  return parts.join(" · ");
}

export function formatClipboardDetailMeta(item: ClipboardItemSummary): string {
  if (item.kind === "image") {
    const dims =
      item.imageWidth && item.imageHeight
        ? `${item.imageWidth} × ${item.imageHeight} px`
        : "Image";
    const size = item.imageBytes ? formatBytes(item.imageBytes) : "";
    return size ? `${dims} · ${size}` : dims;
  }
  if (item.kind === "url") {
    return item.urlHost ?? "URL";
  }
  const lineLabel = item.lineCount === 1 ? "1 line" : `${item.lineCount} lines`;
  const charLabel = item.charCount === 1 ? "1 char" : `${item.charCount} chars`;
  return item.hasRichHtml
    ? `${lineLabel} · ${charLabel} · Rich`
    : `${lineLabel} · ${charLabel}`;
}
