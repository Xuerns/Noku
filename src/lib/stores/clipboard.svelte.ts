import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ClipboardFilter,
  ClipboardItemDetail,
  ClipboardItemSummary,
  ClipboardSnapshot,
} from "$lib/types/clipboard";

const SCRATCHPAD_TEXT_KEY = "noku.scratchpad.text";
const SCRATCHPAD_OPEN_KEY = "noku.scratchpad.open";
const PREVIEW_ENABLED_KEY = "noku.clipboard.preview";
const MAX_SCRATCHPAD_CHARS = 16_384;
const SCRATCHPAD_SAVE_DEBOUNCE_MS = 250;
const COPY_FEEDBACK_MS = 1500;

const PREVIEW_IMAGE_THUMB =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="640" height="240" viewBox="0 0 640 240"><rect width="640" height="240" fill="#18181f"/><rect x="28" y="28" width="584" height="184" rx="12" fill="#23232e" stroke="#363646" stroke-width="2"/><circle cx="72" cy="70" r="14" fill="#7c5cff"/><rect x="102" y="58" width="220" height="12" rx="4" fill="#e4e4ec"/><rect x="102" y="78" width="140" height="8" rx="3" fill="#71717a"/><rect x="58" y="114" width="524" height="72" rx="8" fill="#1b1b24"/><rect x="76" y="132" width="320" height="10" rx="3" fill="#a1a1aa"/><rect x="76" y="152" width="440" height="10" rx="3" fill="#52525b"/></svg>'
  );

const PREVIEW_DETAILS: Readonly<Record<number, ClipboardItemDetail>> = {
  101: {
    id: 101,
    kind: "text",
    fullText:
      "cargo clippy --all-targets -- -D warnings\ncargo test --manifest-path src-tauri/Cargo.toml\npnpm check && pnpm build",
    truncated: false,
    imageDataUrl: null,
  },
  102: {
    id: 102,
    kind: "url",
    fullText: "https://tauri.app/develop/calling-rust/?section=async-commands#passing-arguments",
    truncated: false,
    imageDataUrl: null,
  },
  103: {
    id: 103,
    kind: "image",
    fullText: null,
    truncated: false,
    imageDataUrl: PREVIEW_IMAGE_THUMB,
  },
  104: {
    id: 104,
    kind: "text",
    fullText:
      "SELECT id, title, updated_at\nFROM notes\nWHERE archived = false\nORDER BY updated_at DESC\nLIMIT 20;",
    truncated: false,
    imageDataUrl: null,
  },
};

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
    return false;
  }
  try {
    const raw = window.localStorage.getItem(SCRATCHPAD_OPEN_KEY);
    return raw === "true";
  } catch {
    return false;
  }
}

function readStoredPreviewEnabled(): boolean {
  if (typeof window === "undefined") {
    return true;
  }
  try {
    const raw = window.localStorage.getItem(PREVIEW_ENABLED_KEY);
    return raw !== "false";
  } catch {
    return true;
  }
}

function buildPreviewItems(nowMs: number): ClipboardItemSummary[] {
  return [
    {
      id: 101,
      kind: "text",
      preview:
        "cargo clippy --all-targets -- -D warnings cargo test --manifest-path src-tauri/Cargo.toml pnpm check && pnpm build",
      charCount: 115,
      lineCount: 3,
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
      preview:
        "https://tauri.app/develop/calling-rust/?section=async-commands#passing-arguments",
      charCount: 80,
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
      preview: "640x240 image",
      charCount: 0,
      lineCount: 0,
      hasRichHtml: false,
      urlHost: null,
      imageWidth: 640,
      imageHeight: 240,
      imageBytes: 24_890,
      thumbnail: PREVIEW_IMAGE_THUMB,
      copiedAtMs: nowMs - 420_000,
    },
    {
      id: 104,
      kind: "text",
      preview:
        "SELECT id, title, updated_at FROM notes WHERE archived = false ORDER BY updated_at DESC LIMIT 20;",
      charCount: 97,
      lineCount: 5,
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
  let selectedItemId = $state<number | null>(null);
  let selectedDetail = $state<ClipboardItemDetail | null>(null);
  let detailLoading = $state(false);
  let copiedItemId = $state<number | null>(null);
  let copyAnnouncement = $state("");
  let previewEnabled = $state<boolean>(readStoredPreviewEnabled());
  let scratchpadOpen = $state<boolean>(readStoredScratchpadOpen());
  let scratchpadText = $state<string>(readStoredScratchpadText());
  let scratchpadFocused = $state(false);
  let scratchpadCopied = $state(false);
  let errorMessage = $state<string | null>(null);

  let copyResetTimer: number | undefined;
  let scratchpadCopyTimer: number | undefined;
  let scratchpadSaveTimer: number | undefined;
  let lastCopyAnnouncement = "";
  let detailRequestId = 0;
  let disposed = false;
  const detailCache = new Map<number, ClipboardItemDetail>();

  let filteredItems = $derived(
    filter === "all" ? items : items.filter((item) => item.kind === filter)
  );

  let selectedItem = $derived(
    filteredItems.find((item) => item.id === selectedItemId) ??
      filteredItems[0] ??
      null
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

  function pruneDetailCache(validItems: ClipboardItemSummary[]) {
    const validIds = new Set(validItems.map((item) => item.id));
    for (const cachedId of detailCache.keys()) {
      if (!validIds.has(cachedId)) {
        detailCache.delete(cachedId);
      }
    }
  }

  function loadDetailFor(item: ClipboardItemSummary | null) {
    if (!item || item.kind !== "image") {
      detailRequestId += 1;
      selectedDetail = null;
      detailLoading = false;
      return;
    }

    const cached = detailCache.get(item.id);
    if (cached) {
      detailRequestId += 1;
      selectedDetail = cached;
      detailLoading = false;
      return;
    }

    if (!isTauriRuntime) {
      const mockDetail: ClipboardItemDetail = PREVIEW_DETAILS[item.id] ?? {
        id: item.id,
        kind: item.kind,
        fullText: null,
        truncated: false,
        imageDataUrl: item.thumbnail,
      };
      detailCache.set(item.id, mockDetail);
      selectedDetail = mockDetail;
      detailLoading = false;
      return;
    }

    const reqId = ++detailRequestId;
    selectedDetail = null;
    detailLoading = true;
    invoke<ClipboardItemDetail>("get_clipboard_item_detail", { id: item.id })
      .then((detail) => {
        if (disposed || reqId !== detailRequestId) {
          return;
        }
        detailCache.set(item.id, detail);
        selectedDetail = detail;
        detailLoading = false;
      })
      .catch(() => {
        if (disposed || reqId !== detailRequestId) {
          return;
        }
        detailLoading = false;
      });
  }

  function syncSelectedItem(nextList: ClipboardItemSummary[]) {
    const match =
      nextList.find((item) => item.id === selectedItemId) ?? nextList[0] ?? null;
    selectedItemId = match ? match.id : null;
    loadDetailFor(match);
  }

  function applySnapshot(snapshot: ClipboardSnapshot) {
    items = snapshot.items;
    paused = snapshot.paused;
    capacity = snapshot.capacity;
    pruneDetailCache(snapshot.items);
    const nextFiltered =
      filter === "all"
        ? snapshot.items
        : snapshot.items.filter((item) => item.kind === filter);
    syncSelectedItem(nextFiltered);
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
    const nextFiltered =
      next === "all" ? items : items.filter((item) => item.kind === next);
    syncSelectedItem(nextFiltered);
  }

  function selectItem(id: number) {
    const target = filteredItems.find((item) => item.id === id) ?? null;
    selectedItemId = target ? target.id : null;
    loadDetailFor(target);
  }

  async function copyItem(id: number): Promise<boolean> {
    errorMessage = null;
    if (!isTauriRuntime) {
      const target = items.find((item) => item.id === id);
      if (!target) {
        return false;
      }
      const cachedDetail = detailCache.get(id) ?? PREVIEW_DETAILS[id];
      const textToCopy = cachedDetail?.fullText ?? target.preview;
      if (target.kind !== "image" && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(textToCopy).catch(() => {});
      }
      const promoted: ClipboardItemSummary = {
        ...target,
        copiedAtMs: Date.now(),
      };
      items = [promoted, ...items.filter((item) => item.id !== id)];
      nowMs = Date.now();
      selectedItemId = id;
      loadDetailFor(promoted);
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
      detailCache.delete(id);
      const nextFiltered =
        filter === "all" ? items : items.filter((item) => item.kind === filter);
      syncSelectedItem(nextFiltered);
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
      detailCache.clear();
      syncSelectedItem([]);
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

  function setPreviewEnabled(enabled: boolean) {
    previewEnabled = enabled;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(PREVIEW_ENABLED_KEY, String(previewEnabled));
    } catch {}
  }

  function togglePreview() {
    if (scratchpadOpen) {
      setScratchpadOpen(false);
      setPreviewEnabled(true);
      return;
    }
    setPreviewEnabled(!previewEnabled);
  }

  function setScratchpadOpen(open: boolean) {
    scratchpadOpen = open;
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

  function toggleScratchpad() {
    setScratchpadOpen(!scratchpadOpen);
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
    disposed = false;
    let unlistenUpdated: (() => void) | undefined;

    if (!isTauriRuntime) {
      syncSelectedItem(filteredItems);
    }

    const ageTimer = window.setInterval(() => {
      nowMs = Date.now();
    }, 15_000);

    const handleStorage = (event: StorageEvent) => {
      if (event.key === SCRATCHPAD_TEXT_KEY) {
        scratchpadText = readStoredScratchpadText();
      } else if (event.key === SCRATCHPAD_OPEN_KEY) {
        scratchpadOpen = readStoredScratchpadOpen();
      } else if (event.key === PREVIEW_ENABLED_KEY) {
        previewEnabled = readStoredPreviewEnabled();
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
    get selectedItem() {
      return selectedItem;
    },
    get selectedDetail() {
      return selectedDetail;
    },
    get detailLoading() {
      return detailLoading;
    },
    get copiedItemId() {
      return copiedItemId;
    },
    get copyAnnouncement() {
      return copyAnnouncement;
    },
    get previewEnabled() {
      return previewEnabled;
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
    selectItem,
    copyItem,
    removeItem,
    clearHistory,
    togglePaused,
    openUrl,
    togglePreview,
    setScratchpadOpen,
    toggleScratchpad,
    setScratchpadText,
    setScratchpadFocused,
    clearScratchpad,
    copyScratchpad,
  };
}
