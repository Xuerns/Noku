import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  formatBytes,
  formatSavingsDelta,
  isResizePreset,
  isTargetFormat,
  TARGET_FORMATS,
  type ConvertBatchSummary,
  type ConverterStatus,
  type ConvertProgressEvent,
  type InspectedImage,
  type InspectResult,
  type ResizePreset,
  type SavedNotice,
  type TargetFormat,
} from "$lib/types/converter";

const FORMAT_STORAGE_KEY = "noku.converter.target_format";
const QUALITY_STORAGE_KEY = "noku.converter.quality";
const RESIZE_STORAGE_KEY = "noku.converter.resize_preset";
const TOAST_DURATION_MS = 5000;

function readStoredFormat(): TargetFormat {
  if (typeof window === "undefined") {
    return "webp";
  }
  try {
    const raw = window.localStorage.getItem(FORMAT_STORAGE_KEY);
    if (isTargetFormat(raw)) {
      return raw;
    }
  } catch {}
  return "webp";
}

function readStoredQuality(): number {
  if (typeof window === "undefined") {
    return 85;
  }
  try {
    const raw = Number(window.localStorage.getItem(QUALITY_STORAGE_KEY));
    if (Number.isFinite(raw) && raw >= 1 && raw <= 100) {
      return Math.round(raw);
    }
  } catch {}
  return 85;
}

function readStoredResizePreset(): ResizePreset {
  if (typeof window === "undefined") {
    return "original";
  }
  try {
    const raw = window.localStorage.getItem(RESIZE_STORAGE_KEY);
    if (isResizePreset(raw)) {
      return raw;
    }
  } catch {}
  return "original";
}

function buildSavedNotice(id: number, summary: ConvertBatchSummary): SavedNotice {
  const folder = summary.outputFolderName ?? "source folder";
  const singleOutputName =
    summary.succeeded === 1
      ? summary.results.find((item) => item.outputFileName)?.outputFileName ?? null
      : null;

  const title = singleOutputName
    ? `Saved ${singleOutputName}`
    : `Saved ${summary.succeeded} ${summary.targetLabel} files`;

  const sizeComparison =
    summary.totalSourceBytes > 0 && summary.totalOutputBytes > 0
      ? `${formatBytes(summary.totalSourceBytes)} -> ${formatBytes(summary.totalOutputBytes)} (${formatSavingsDelta(summary.totalSourceBytes, summary.totalOutputBytes)})`
      : "";

  const locationText = `in ${folder}`;
  const detail = sizeComparison ? `${locationText} · ${sizeComparison}` : locationText;
  const compactText =
    summary.succeeded === 1
      ? `Saved ${summary.targetLabel} in ${folder}`
      : `Saved ${summary.succeeded} ${summary.targetLabel} files`;

  return {
    id,
    title,
    detail,
    compactText,
    primaryOutputPath: summary.primaryOutputPath,
    failedCount: summary.failed,
    durationMs: TOAST_DURATION_MS,
  };
}

export function createConverterController(
  isTauriRuntime: boolean,
  onFilesAccepted?: () => void
) {
  let isDraggingOver = $state(false);
  let status = $state<ConverterStatus>("idle");
  let items = $state<InspectedImage[]>([]);
  let skippedCount = $state(0);
  let targetFormat = $state<TargetFormat>(readStoredFormat());
  let quality = $state<number>(readStoredQuality());
  let resizePreset = $state<ResizePreset>(readStoredResizePreset());
  let progress = $state<ConvertProgressEvent>({
    completed: 0,
    total: 0,
    currentFile: "",
  });
  let errorMessage = $state<string | null>(null);
  let errorKind = $state<"rejected" | "failed" | null>(null);
  let savedNotice = $state<SavedNotice | null>(null);

  let noticeCounter = 0;
  let noticeTimer: number | undefined;
  let noticePaused = false;
  let noticeStartedAt = 0;
  let noticeRemainingMs = TOAST_DURATION_MS;
  let pendingAutoClear = false;
  let dialogOpen = $state(false);

  function clearNoticeTimer() {
    if (noticeTimer !== undefined) {
      window.clearTimeout(noticeTimer);
      noticeTimer = undefined;
    }
  }

  function finishSavedNotice() {
    clearNoticeTimer();
    savedNotice = null;
    if (pendingAutoClear) {
      pendingAutoClear = false;
      clearQueue();
    }
  }

  function scheduleNoticeDismiss(delayMs: number) {
    clearNoticeTimer();
    if (noticePaused || !savedNotice) {
      return;
    }
    const safeDelay = Math.max(150, delayMs);
    noticeStartedAt = Date.now();
    noticeRemainingMs = safeDelay;
    noticeTimer = window.setTimeout(() => {
      finishSavedNotice();
    }, safeDelay);
  }

  function showSavedNotice(summary: ConvertBatchSummary, autoClearQueue: boolean) {
    noticeCounter += 1;
    savedNotice = buildSavedNotice(noticeCounter, summary);
    pendingAutoClear = autoClearQueue;
    noticePaused = false;
    scheduleNoticeDismiss(TOAST_DURATION_MS);
  }

  function dismissSavedNotice() {
    finishSavedNotice();
  }

  function pauseSavedNotice() {
    if (noticePaused || !savedNotice) {
      return;
    }
    noticePaused = true;
    const elapsed = Math.max(0, Date.now() - noticeStartedAt);
    noticeRemainingMs = Math.max(150, noticeRemainingMs - elapsed);
    clearNoticeTimer();
  }

  function resumeSavedNotice() {
    if (!noticePaused || !savedNotice) {
      return;
    }
    noticePaused = false;
    scheduleNoticeDismiss(noticeRemainingMs);
  }

  function setTargetFormat(next: TargetFormat) {
    pendingAutoClear = false;
    targetFormat = next;
    errorMessage = null;
    errorKind = null;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(FORMAT_STORAGE_KEY, next);
    } catch {}
  }

  function setQuality(next: number) {
    pendingAutoClear = false;
    const clamped = Math.min(100, Math.max(10, Math.round(next)));
    quality = clamped;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(QUALITY_STORAGE_KEY, String(clamped));
    } catch {}
  }

  function setResizePreset(next: ResizePreset) {
    pendingAutoClear = false;
    resizePreset = next;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(RESIZE_STORAGE_KEY, next);
    } catch {}
  }

  function mergeInspectedItems(incoming: InspectedImage[], replace: boolean) {
    if (replace) {
      items = incoming;
      return;
    }
    const existingIds = new Set(items.map((item) => item.id));
    const uniqueIncoming = incoming.filter((item) => !existingIds.has(item.id));
    items = [...items, ...uniqueIncoming];
  }

  async function ingestPaths(paths: string[], replace = false) {
    if (paths.length === 0) {
      return;
    }
    const shouldReplace = replace || pendingAutoClear;
    pendingAutoClear = false;
    errorMessage = null;
    errorKind = null;
    status = "inspecting";

    try {
      const result = await invoke<InspectResult>("inspect_images", { paths });
      skippedCount = result.skipped.length;
      if (result.items.length > 0) {
        mergeInspectedItems(result.items, shouldReplace);
        status = "ready";
        onFilesAccepted?.();
      } else {
        status = items.length > 0 ? "ready" : "idle";
        errorMessage =
          result.skipped[0]?.reason ?? "No supported image files found";
        errorKind = "rejected";
      }
    } catch (err) {
      status = items.length > 0 ? "ready" : "idle";
      errorMessage =
        err instanceof Error ? err.message : "Failed to inspect dropped files";
      errorKind = "rejected";
    }
  }

  async function ingestBrowserFiles(fileList: FileList | File[], replace = false) {
    const files = Array.from(fileList);
    if (files.length === 0) {
      return;
    }

    const shouldReplace = replace || pendingAutoClear;
    pendingAutoClear = false;
    errorMessage = null;
    errorKind = null;
    status = "inspecting";
    const parsed: InspectedImage[] = [];
    let skipped = 0;

    for (const file of files) {
      if (!file.type.startsWith("image/") && !file.name.toLowerCase().endsWith(".svg")) {
        skipped += 1;
        continue;
      }
      const dataUrl = await new Promise<string | null>((resolve) => {
        const reader = new FileReader();
        reader.onload = () =>
          resolve(typeof reader.result === "string" ? reader.result : null);
        reader.onerror = () => resolve(null);
        reader.readAsDataURL(file);
      });

      const dimensions = await new Promise<{ width: number; height: number }>(
        (resolve) => {
          if (!dataUrl) {
            resolve({ width: 0, height: 0 });
            return;
          }
          const img = new Image();
          img.onload = () =>
            resolve({ width: img.naturalWidth, height: img.naturalHeight });
          img.onerror = () => resolve({ width: 0, height: 0 });
          img.src = dataUrl;
        }
      );

      const ext = file.name.split(".").pop()?.toUpperCase() ?? "IMG";
      parsed.push({
        id: `${file.name}:${file.size}:${file.lastModified}`,
        path: file.name,
        fileName: file.name,
        sourceFormat: ext === "JPEG" ? "JPG" : ext,
        width: dimensions.width,
        height: dimensions.height,
        sizeBytes: file.size,
        thumbnail: dataUrl,
      });
    }

    skippedCount = skipped;
    if (parsed.length > 0) {
      mergeInspectedItems(parsed, shouldReplace);
      status = "ready";
      onFilesAccepted?.();
    } else {
      status = items.length > 0 ? "ready" : "idle";
      errorMessage = "No supported image files found";
      errorKind = "rejected";
    }
  }

  async function pickFiles(replace = false) {
    if (!isTauriRuntime) {
      return;
    }
    dialogOpen = true;
    try {
      const paths = await invoke<string[]>("pick_image_files");
      if (paths.length === 0) {
        return;
      }
      await ingestPaths(paths, replace);
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to open file dialog";
      errorKind = "failed";
    } finally {
      dialogOpen = false;
    }
  }

  async function convert() {
    if (items.length === 0 || status === "converting") {
      return;
    }

    pendingAutoClear = false;
    errorMessage = null;
    errorKind = null;
    status = "converting";
    progress = {
      completed: 0,
      total: items.length,
      currentFile: items[0]?.fileName ?? "",
    };

    if (!isTauriRuntime) {
      const total = items.length;
      for (let i = 0; i < total; i += 1) {
        await new Promise((resolve) => window.setTimeout(resolve, 260));
        progress = {
          completed: i + 1,
          total,
          currentFile: items[i].fileName,
        };
      }
      const totalSource = items.reduce((sum, item) => sum + item.sizeBytes, 0);
      const totalOutput = Math.max(1024, Math.round(totalSource * 0.42));
      const formatLabel =
        TARGET_FORMATS.find((f) => f.id === targetFormat)?.label ??
        targetFormat.toUpperCase();
      const firstStem = items[0].fileName.replace(/\.[^.]+$/, "");
      showSavedNotice(
        {
          results: items.map((item) => ({
            sourcePath: item.path,
            outputPath: `${item.path}.${targetFormat}`,
            fileName: item.fileName,
            outputFileName: `${item.fileName.replace(/\.[^.]+$/, "")}.${targetFormat}`,
            sourceBytes: item.sizeBytes,
            outputBytes: Math.max(512, Math.round(item.sizeBytes * 0.42)),
            error: null,
          })),
          succeeded: total,
          failed: 0,
          totalSourceBytes: totalSource,
          totalOutputBytes: totalOutput,
          targetFormat,
          targetLabel: formatLabel,
          primaryOutputPath: `${firstStem}.${targetFormat}`,
          outputFolderName: "Preview",
        },
        true
      );
      status = items.length > 0 ? "ready" : "idle";
      return;
    }

    try {
      const summary = await invoke<ConvertBatchSummary>("convert_images", {
        request: {
          paths: items.map((item) => item.path),
          targetFormat,
          quality,
          resizePreset,
        },
      });

      if (summary.failed === 0 && summary.succeeded > 0) {
        showSavedNotice(summary, true);
      } else if (summary.succeeded > 0) {
        showSavedNotice(summary, false);
      }

      if (summary.failed > 0 && summary.succeeded === 0) {
        errorMessage =
          summary.results.find((r) => r.error)?.error ?? "Conversion failed";
        errorKind = "failed";
      } else if (summary.failed > 0) {
        const failedPaths = new Set(
          summary.results
            .filter((r) => r.error !== null)
            .map((r) => r.sourcePath)
        );
        items = items.filter((item) => failedPaths.has(item.path));
        errorMessage = `${summary.failed} file${summary.failed === 1 ? "" : "s"} failed to convert`;
        errorKind = "failed";
      }
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Image conversion failed";
      errorKind = "failed";
    } finally {
      status = items.length > 0 ? "ready" : "idle";
    }
  }

  async function revealOutput(path: string | null) {
    if (!path || !isTauriRuntime) {
      return;
    }
    await invoke("reveal_converted_file", { path }).catch(() => {});
  }

  async function copyOutput(path: string | null): Promise<boolean> {
    if (!path) {
      return false;
    }
    if (!isTauriRuntime) {
      return true;
    }
    try {
      await invoke("copy_converted_image", { path });
      return true;
    } catch {
      return false;
    }
  }

  function removeItem(id: string) {
    pendingAutoClear = false;
    items = items.filter((item) => item.id !== id);
    if (items.length === 0) {
      status = "idle";
      skippedCount = 0;
      errorMessage = null;
      errorKind = null;
    }
  }

  function clearQueue() {
    pendingAutoClear = false;
    items = [];
    skippedCount = 0;
    errorMessage = null;
    errorKind = null;
    status = "idle";
    if (isTauriRuntime) {
      invoke("clear_authorized_inputs").catch(() => {});
    }
  }

  function setDraggingOver(active: boolean) {
    isDraggingOver = active;
  }

  function mount(): () => void {
    let disposed = false;
    const unlisteners: (() => void)[] = [];

    const handleStorage = (event: StorageEvent) => {
      if (event.key === FORMAT_STORAGE_KEY) {
        targetFormat = readStoredFormat();
      } else if (event.key === QUALITY_STORAGE_KEY) {
        quality = readStoredQuality();
      } else if (event.key === RESIZE_STORAGE_KEY) {
        resizePreset = readStoredResizePreset();
      }
    };
    if (typeof window !== "undefined") {
      window.addEventListener("storage", handleStorage);
    }

    if (isTauriRuntime) {
      const currentWindow = getCurrentWebviewWindow();

      currentWindow
        .listen<boolean>("dock-drag-state", (event) => {
          if (!disposed) {
            isDraggingOver = event.payload;
          }
        })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlisteners.push(unlisten);
          }
        })
        .catch(() => {});

      currentWindow
        .listen<string[]>("dock-files-dropped", (event) => {
          if (!disposed) {
            isDraggingOver = false;
            ingestPaths(event.payload, false);
          }
        })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlisteners.push(unlisten);
          }
        })
        .catch(() => {});

      currentWindow
        .listen<ConvertProgressEvent>("convert-progress", (event) => {
          if (!disposed) {
            progress = event.payload;
          }
        })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlisteners.push(unlisten);
          }
        })
        .catch(() => {});
    }

    return () => {
      disposed = true;
      clearNoticeTimer();
      if (typeof window !== "undefined") {
        window.removeEventListener("storage", handleStorage);
      }
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }

  return {
    get needsPin() {
      return status === "converting" || status === "inspecting" || dialogOpen;
    },
    get isDraggingOver() {
      return isDraggingOver;
    },
    get status() {
      return status;
    },
    get items() {
      return items;
    },
    get skippedCount() {
      return skippedCount;
    },
    get targetFormat() {
      return targetFormat;
    },
    get quality() {
      return quality;
    },
    get resizePreset() {
      return resizePreset;
    },
    get progress() {
      return progress;
    },
    get errorMessage() {
      return errorMessage;
    },
    get errorKind() {
      return errorKind;
    },
    get savedNotice() {
      return savedNotice;
    },
    mount,
    setTargetFormat,
    setQuality,
    setResizePreset,
    pickFiles,
    ingestBrowserFiles,
    convert,
    revealOutput,
    copyOutput,
    removeItem,
    clearQueue,
    setDraggingOver,
    dismissSavedNotice,
    pauseSavedNotice,
    resumeSavedNotice,
  };
}
