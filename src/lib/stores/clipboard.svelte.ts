import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ClipboardFilter,
  ClipboardItemSummary,
  ClipboardSnapshot,
} from "$lib/types/clipboard";

const SCRATCHPAD_TEXT_KEY = "noku.scratchpad.text";
const SCRATCHPAD_OPEN_KEY = "noku.scratchpad.open";
const MAX_SCRATCHPAD_CHARS = 16_384;
const SCRATCHPAD_SAVE_DEBOUNCE_MS = 250;
const COPY_FEEDBACK_MS = 1500;

const PREVIEW_IMAGE_THUMB =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 96 96"><rect width="96" height="96" fill="#27272e"/><rect x="14" y="18" width="68" height="44" rx="4" fill="#3a3a45"/><circle cx="32" cy="34" r="7" fill="#d4d4dc"/><path d="M18 58 38 40 54 52 66 42 78 58Z" fill="#71717a"/><rect x="14" y="70" width="44" height="6" rx="2" fill="#52525b"/></svg>'
  );

function readStoredScratchpadText(): string {
  if (typeof window === "undefined") {
    return "";
  }
  try {
    const raw = window.localStorage.getItem(SCRATCHPAD_TEXT_KEY);
    return raw ? raw.slice(0, MAX_SCRATCHPAD_CHARS) : "";
  } catch {
    return "";
  }
}

function readStoredScratchpadOpen(): boolean {
  if (typeof window === "undefined") {
    return true;
  }
  try {
    const raw = window.localStorage.getItem(SCRATCHPAD_OPEN_KEY);
    if (raw === "false") {
      return false;
    }
  } catch {}
  return true;
}

function buildPreviewItems(nowMs: number): ClipboardItemSummary[] {
  return [
    {
      id: 101,
      kind: "text",
      preview: "cargo clippy --all-targets -- -D warnings",
      charCount: 41,
      lineCount: 1,
      hasRichHtml: true,
      urlHost: null,
      imageWidth: null,
      imageHeight: null,
      imageBytes: null,
      thumbnail: null,
      copiedAtMs: nowMs - 18_000,
    },
    {
      id: 102,
      kind: "url",
      preview: "https://tauri.app/develop/calling-rust/",
      charCount: 39,
      lineCount: 1,
      hasRichHtml: false,
      urlHost: "tauri.app",
      imageWidth: null,
      imageHeight: null,
      imageBytes: null,
      thumbnail: null,
      copiedAtMs: nowMs - 140_000,
    },
    {
      id: 103,
      kind: "image",
      preview: "1920x1080 image",
      charCount: 0,
      lineCount: 0,
      hasRichHtml: false,
      urlHost: null,
      imageWidth: 1920,
      imageHeight: 1080,
      imageBytes: 248_910,
      thumbnail: PREVIEW_IMAGE_THUMB,
      copiedAtMs: nowMs - 420_000,
    },
    {
      id: 104,
      kind: "text",
      preview: "SELECT id, title, updated_at FROM notes ORDER BY updated_at DESC LIMIT 20;",
      charCount: 74,
      lineCount: 3,
      hasRichHtml: false,
      urlHost: null,
      imageWidth: null,
      imageHeight: null,
      imageBytes: null,
      thumbnail: null,
      copiedAtMs: nowMs - 960_000,
    },
  ];
}

export function createClipboardController(isTauriRuntime: boolean) {
  let nowMs = $state(Date.now());
  let items = $state<ClipboardItemSummary[]>(
    isTauriRuntime ? [] : buildPreviewItems(Date.now())
  );
  let paused = $state(false);
  let capacity = $state(20);
  let filter = $state<ClipboardFilter>("all");
  let copiedItemId = $state<number | null>(null);
  let copyAnnouncement = $state("");
  let scratchpadOpen = $state<boolean>(readStoredScratchpadOpen());
  let scratchpadText = $state<string>(readStoredScratchpadText());
  let scratchpadFocused = $state(false);
  let scratchpadCopied = $state(false);
  let errorMessage = $state<string | null>(null);

  let copyResetTimer: number | undefined;
  let scratchpadCopyTimer: number | undefined;
  let scratchpadSaveTimer: number | undefined;
  let lastCopyAnnouncement = "";

  let filteredItems = $derived(
    filter === "all" ? items : items.filter((item) => item.kind === filter)
  );

  function persistScratchpadNow(value: string) {
    if (typeof window === "undefined") {
      return;
    }
    try {
      if (value.length === 0) {
        window.localStorage.removeItem(SCRATCHPAD_TEXT_KEY);
      } else {
        window.localStorage.setItem(SCRATCHPAD_TEXT_KEY, value);
      }
    } catch {}
  }

  function scheduleScratchpadSave(value: string) {
    if (scratchpadSaveTimer !== undefined) {
      window.clearTimeout(scratchpadSaveTimer);
    }
    scratchpadSaveTimer = window.setTimeout(() => {
      scratchpadSaveTimer = undefined;
      persistScratchpadNow(value);
    }, SCRATCHPAD_SAVE_DEBOUNCE_MS);
  }

  function applySnapshot(snapshot: ClipboardSnapshot) {
    items = snapshot.items;
    paused = snapshot.paused;
    capacity = snapshot.capacity;
  }

  function announceCopied() {
    let message = "Copied";
    if (message === lastCopyAnnouncement) {
      message = `${message}\u00A0`;
    }
    lastCopyAnnouncement = message;
    copyAnnouncement = message;
  }

  function clearAnnouncementIfIdle() {
    if (copiedItemId === null && !scratchpadCopied) {
      copyAnnouncement = "";
    }
  }

  function triggerItemCopiedFeedback(id: number) {
    copiedItemId = id;
    announceCopied();
    if (copyResetTimer !== undefined) {
      window.clearTimeout(copyResetTimer);
    }
    copyResetTimer = window.setTimeout(() => {
      copiedItemId = null;
      copyResetTimer = undefined;
      clearAnnouncementIfIdle();
    }, COPY_FEEDBACK_MS);
  }

  function triggerScratchpadCopiedFeedback() {
    scratchpadCopied = true;
    announceCopied();
    if (scratchpadCopyTimer !== undefined) {
      window.clearTimeout(scratchpadCopyTimer);
    }
    scratchpadCopyTimer = window.setTimeout(() => {
      scratchpadCopied = false;
      scratchpadCopyTimer = undefined;
      clearAnnouncementIfIdle();
    }, COPY_FEEDBACK_MS);
  }

  function setFilter(next: ClipboardFilter) {
    filter = next;
  }

  async function copyItem(id: number): Promise<boolean> {
    errorMessage = null;
    if (!isTauriRuntime) {
      const target = items.find((item) => item.id === id);
      if (!target) {
        return false;
      }
      if (target.kind !== "image" && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(target.preview).catch(() => {});
      }
      const promoted: ClipboardItemSummary = {
        ...target,
        copiedAtMs: Date.now(),
      };
      items = [promoted, ...items.filter((item) => item.id !== id)];
      nowMs = Date.now();
      triggerItemCopiedFeedback(id);
      return true;
    }

    try {
      await invoke("copy_clipboard_item", { id, plainText: false });
      triggerItemCopiedFeedback(id);
      return true;
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to copy clipboard item";
      return false;
    }
  }

  async function removeItem(id: number) {
    errorMessage = null;
    if (!isTauriRuntime) {
      items = items.filter((item) => item.id !== id);
      return;
    }
    try {
      const snapshot = await invoke<ClipboardSnapshot>("remove_clipboard_item", {
        id,
      });
      applySnapshot(snapshot);
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to remove item";
    }
  }

  async function clearHistory() {
    errorMessage = null;
    if (!isTauriRuntime) {
      items = [];
      return;
    }
    try {
      const snapshot = await invoke<ClipboardSnapshot>("clear_clipboard_history");
      applySnapshot(snapshot);
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to clear clipboard history";
    }
  }

  async function togglePaused() {
    errorMessage = null;
    const next = !paused;
    if (!isTauriRuntime) {
      paused = next;
      return;
    }
    try {
      const snapshot = await invoke<ClipboardSnapshot>("set_clipboard_paused", {
        paused: next,
      });
      applySnapshot(snapshot);
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to update capture state";
    }
  }

  async function openUrl(id: number) {
    errorMessage = null;
    if (!isTauriRuntime) {
      const target = items.find((item) => item.id === id && item.kind === "url");
      if (target) {
        window.open(target.preview, "_blank", "noopener,noreferrer");
      }
      return;
    }
    try {
      await invoke("open_clipboard_url", { id });
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to open URL";
    }
  }

  function toggleScratchpad() {
    scratchpadOpen = !scratchpadOpen;
    if (!scratchpadOpen) {
      scratchpadFocused = false;
    }
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(SCRATCHPAD_OPEN_KEY, String(scratchpadOpen));
    } catch {}
  }

  function setScratchpadText(next: string) {
    const bounded = next.slice(0, MAX_SCRATCHPAD_CHARS);
    scratchpadText = bounded;
    scheduleScratchpadSave(bounded);
  }

  function setScratchpadFocused(focused: boolean) {
    scratchpadFocused = focused;
  }

  function clearScratchpad() {
    scratchpadText = "";
    if (scratchpadSaveTimer !== undefined) {
      window.clearTimeout(scratchpadSaveTimer);
      scratchpadSaveTimer = undefined;
    }
    persistScratchpadNow("");
  }

  async function copyScratchpad(): Promise<boolean> {
    if (scratchpadText.trim().length === 0) {
      return false;
    }
    errorMessage = null;
    if (!isTauriRuntime) {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(scratchpadText).catch(() => {});
      }
      triggerScratchpadCopiedFeedback();
      return true;
    }
    try {
      await invoke("copy_scratchpad_text", { text: scratchpadText });
      triggerScratchpadCopiedFeedback();
      return true;
    } catch (err) {
      errorMessage =
        err instanceof Error ? err.message : "Failed to copy scratchpad";
      return false;
    }
  }

  function mount(): () => void {
    let disposed = false;
    let unlistenUpdated: (() => void) | undefined;

    const ageTimer = window.setInterval(() => {
      nowMs = Date.now();
    }, 15_000);

    const handleStorage = (event: StorageEvent) => {
      if (event.key === SCRATCHPAD_TEXT_KEY) {
        scratchpadText = readStoredScratchpadText();
      } else if (event.key === SCRATCHPAD_OPEN_KEY) {
        scratchpadOpen = readStoredScratchpadOpen();
      }
    };
    window.addEventListener("storage", handleStorage);

    if (isTauriRuntime) {
      invoke<ClipboardSnapshot>("get_clipboard_state")
        .then((snapshot) => {
          if (!disposed) {
            applySnapshot(snapshot);
            nowMs = Date.now();
          }
        })
        .catch(() => {});

      listen<ClipboardSnapshot>("clipboard-updated", (event) => {
        if (!disposed) {
          applySnapshot(event.payload);
          nowMs = Date.now();
        }
      })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlistenUpdated = unlisten;
          }
        })
        .catch(() => {});
    }

    return () => {
      disposed = true;
      window.clearInterval(ageTimer);
      window.removeEventListener("storage", handleStorage);
      if (copyResetTimer !== undefined) {
        window.clearTimeout(copyResetTimer);
      }
      if (scratchpadCopyTimer !== undefined) {
        window.clearTimeout(scratchpadCopyTimer);
      }
      if (scratchpadSaveTimer !== undefined) {
        window.clearTimeout(scratchpadSaveTimer);
        persistScratchpadNow(scratchpadText);
      }
      unlistenUpdated?.();
    };
  }

  return {
    get items() {
      return items;
    },
    get filteredItems() {
      return filteredItems;
    },
    get paused() {
      return paused;
    },
    get capacity() {
      return capacity;
    },
    get filter() {
      return filter;
    },
    get copiedItemId() {
      return copiedItemId;
    },
    get copyAnnouncement() {
      return copyAnnouncement;
    },
    get scratchpadOpen() {
      return scratchpadOpen;
    },
    get scratchpadText() {
      return scratchpadText;
    },
    get scratchpadFocused() {
      return scratchpadFocused;
    },
    get scratchpadCopied() {
      return scratchpadCopied;
    },
    get nowMs() {
      return nowMs;
    },
    get errorMessage() {
      return errorMessage;
    },
    get needsPin() {
      return scratchpadFocused;
    },
    mount,
    setFilter,
    copyItem,
    removeItem,
    clearHistory,
    togglePaused,
    openUrl,
    toggleScratchpad,
    setScratchpadText,
    setScratchpadFocused,
    clearScratchpad,
    copyScratchpad,
  };
}
