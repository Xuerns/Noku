import { invoke } from "@tauri-apps/api/core";
import {
  WALLPAPER_PAGE_SIZE,
  type WallpaperApplyResult,
  type WallpaperFitMode,
  type WallpaperItem,
  type WallpaperPageResponse,
  type WallpaperPreviewResponse,
  type WallpaperSort,
} from "$lib/types/wallpaper";

const SORT_STORAGE_KEY = "noku.wallpaper.sort";

function readStoredSort(): WallpaperSort {
  if (typeof window === "undefined") {
    return "newest";
  }
  try {
    const raw = window.localStorage.getItem(SORT_STORAGE_KEY);
    if (raw === "name" || raw === "newest") {
      return raw;
    }
  } catch {}
  return "newest";
}

function buildMockSvgDataUrl(
  topColor: string,
  midColor: string,
  bottomColor: string,
  ridgeColor: string,
  sunColor: string,
  sunX: number,
  sunY: number
): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="${topColor}"/><stop offset="56%" stop-color="${midColor}"/><stop offset="100%" stop-color="${bottomColor}"/></linearGradient></defs><rect width="640" height="360" fill="url(#g)"/><circle cx="${sunX}" cy="${sunY}" r="34" fill="${sunColor}" opacity="0.82"/><path d="M0 248 L124 182 L248 228 L382 154 L526 218 L640 176 L640 360 L0 360 Z" fill="${ridgeColor}" opacity="0.58"/><path d="M0 286 L160 226 L306 270 L468 206 L640 264 L640 360 L0 360 Z" fill="${ridgeColor}"/></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

interface MockPreset {
  fileName: string;
  format: string;
  sizeBytes: number;
  width: number;
  height: number;
  ageOffsetHours: number;
  palette: [string, string, string, string, string, number, number];
}

const MOCK_PRESETS: readonly MockPreset[] = [
  {
    fileName: "kyoto-dusk-horizon.png",
    format: "PNG",
    sizeBytes: 6_420_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 1,
    palette: ["#1e1b2e", "#5b3b5c", "#c97963", "#15121f", "#f3cfa2", 470, 128],
  },
  {
    fileName: "nordic-slate-ridge.webp",
    format: "WEBP",
    sizeBytes: 2_890_000,
    width: 5120,
    height: 2880,
    ageOffsetHours: 4,
    palette: ["#16202a", "#2b3e4f", "#5e7688", "#10161d", "#d8e3eb", 180, 110],
  },
  {
    fileName: "obsidian-monolith.png",
    format: "PNG",
    sizeBytes: 5_110_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 9,
    palette: ["#0e1015", "#1c202a", "#323846", "#090b0f", "#aeb6c4", 320, 118],
  },
  {
    fileName: "desert-amber-drift.jpg",
    format: "JPG",
    sizeBytes: 3_740_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 14,
    palette: ["#2d221d", "#7a533c", "#d6a273", "#1d1511", "#f6dfc0", 420, 112],
  },
  {
    fileName: "alpine-mist-morning.png",
    format: "PNG",
    sizeBytes: 7_210_000,
    width: 5120,
    height: 2880,
    ageOffsetHours: 22,
    palette: ["#cfd8e3", "#9db0c4", "#6e8399", "#3c4b5c", "#f6f8fb", 220, 96],
  },
  {
    fileName: "forest-canopy-fog.jpg",
    format: "JPG",
    sizeBytes: 4_120_000,
    width: 3440,
    height: 1440,
    ageOffsetHours: 30,
    palette: ["#16241f", "#2c463c", "#547667", "#0f1915", "#c8ddd3", 490, 120],
  },
  {
    fileName: "arctic-blue-calm.webp",
    format: "WEBP",
    sizeBytes: 2_310_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 42,
    palette: ["#132436", "#274a6b", "#5c8cb5", "#0d1824", "#d9ecfa", 160, 102],
  },
  {
    fileName: "charcoal-dune-minimal.png",
    format: "PNG",
    sizeBytes: 4_850_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 55,
    palette: ["#19191d", "#2c2c33", "#494954", "#101014", "#d4d4dc", 360, 124],
  },
  {
    fileName: "terracotta-valley.jpg",
    format: "JPG",
    sizeBytes: 3_580_000,
    width: 2560,
    height: 1440,
    ageOffsetHours: 70,
    palette: ["#3a2320", "#7c4238", "#c2745e", "#241412", "#f2c6b4", 510, 110],
  },
  {
    fileName: "fjord-twilight.png",
    format: "PNG",
    sizeBytes: 6_080_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 88,
    palette: ["#141b29", "#2c3d59", "#657fa3", "#0d121c", "#dce6f5", 260, 105],
  },
  {
    fileName: "sage-hills-dawn.webp",
    format: "WEBP",
    sizeBytes: 2_190_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 102,
    palette: ["#252e27", "#48594b", "#839684", "#181f1a", "#e4ece3", 410, 118],
  },
  {
    fileName: "paper-horizon-light.png",
    format: "PNG",
    sizeBytes: 3_950_000,
    width: 5120,
    height: 2880,
    ageOffsetHours: 120,
    palette: ["#eceae4", "#d5d0c4", "#b2aa9a", "#6e685d", "#ffffff", 190, 92],
  },
  {
    fileName: "midnight-indigo-peaks.jpg",
    format: "JPG",
    sizeBytes: 4_490_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 144,
    palette: ["#121326", "#272a52", "#51578c", "#0b0c1a", "#ced2f5", 330, 112],
  },
  {
    fileName: "coastal-granite-dusk.png",
    format: "PNG",
    sizeBytes: 5_740_000,
    width: 3840,
    height: 2160,
    ageOffsetHours: 170,
    palette: ["#1e242b", "#414e5c", "#7a8999", "#14181d", "#e5ebf0", 480, 104],
  },
];

function createMockItems(): WallpaperItem[] {
  const baseMs = Date.now();
  return MOCK_PRESETS.map((preset) => {
    const thumb = buildMockSvgDataUrl(...preset.palette);
    return {
      path: `C:\\Users\\Preview\\Pictures\\Wallpapers\\${preset.fileName}`,
      fileName: preset.fileName,
      format: preset.format,
      sizeBytes: preset.sizeBytes,
      modifiedMs: baseMs - preset.ageOffsetHours * 3_600_000,
      width: preset.width,
      height: preset.height,
      thumbnail: thumb,
    };
  });
}

export function createWallpaperController(isTauriRuntime: boolean) {
  let directory = $state<string | null>(null);
  let directoryName = $state<string | null>(null);
  let items = $state<WallpaperItem[]>([]);
  let totalItems = $state(0);
  let page = $state(1);
  let pageSize = $state(WALLPAPER_PAGE_SIZE);
  let totalPages = $state(1);
  let sort = $state<WallpaperSort>(readStoredSort());
  let activePath = $state<string | null>(null);
  let fitMode = $state<WallpaperFitMode>("fill");
  let selectedPath = $state<string | null>(null);
  let previewUrl = $state<string | null>(null);
  let previewLoading = $state(false);
  let loading = $state(false);
  let applyingPath = $state<string | null>(null);
  let dialogOpen = $state(false);
  let errorMessage = $state<string | null>(null);
  let statusMessage = $state<string | null>(null);

  const previewCache = new Map<string, WallpaperPreviewResponse>();
  const mockItems = isTauriRuntime ? [] : createMockItems();
  let mockDirectory: string | null = isTauriRuntime
    ? null
    : "C:\\Users\\Preview\\Pictures\\Wallpapers";
  let pageSeq = 0;
  let previewSeq = 0;
  let statusTimer: number | undefined;
  let initialized = false;

  let selectedItem = $derived.by(() => {
    if (items.length === 0) {
      return null;
    }
    if (selectedPath) {
      const found = items.find((item) => item.path === selectedPath);
      if (found) {
        return found;
      }
    }
    return items[0];
  });

  let needsPin = $derived(dialogOpen || applyingPath !== null);

  function showStatus(message: string) {
    statusMessage = message;
    if (statusTimer !== undefined) {
      window.clearTimeout(statusTimer);
    }
    statusTimer = window.setTimeout(() => {
      statusMessage = null;
      statusTimer = undefined;
    }, 2400);
  }

  function applyPageResponse(response: WallpaperPageResponse) {
    directory = response.directory;
    directoryName = response.directoryName;
    totalItems = response.totalItems;
    page = response.page;
    pageSize = response.pageSize;
    totalPages = response.totalPages;
    activePath = response.activePath;
    fitMode = response.fitMode;
    items = response.items;

    if (response.items.length === 0) {
      selectedPath = null;
      previewUrl = null;
      previewLoading = false;
      return;
    }

    const keepSelected = selectedPath
      ? response.items.find((item) => item.path === selectedPath)
      : null;
    const matchActive = response.activePath
      ? response.items.find((item) => item.path === response.activePath)
      : null;
    const nextSelected = keepSelected ?? matchActive ?? response.items[0];
    selectedPath = nextSelected.path;
    void loadPreviewFor(nextSelected);
  }

  function loadMockPage(requestedPage: number, nextSort: WallpaperSort) {
    if (!mockDirectory) {
      applyPageResponse({
        directory: null,
        directoryName: null,
        totalItems: 0,
        page: 1,
        pageSize: WALLPAPER_PAGE_SIZE,
        totalPages: 1,
        activePath: null,
        fitMode,
        items: [],
      });
      return;
    }

    const sorted = [...mockItems].sort((a, b) => {
      if (nextSort === "name") {
        return a.fileName.localeCompare(b.fileName);
      }
      return b.modifiedMs - a.modifiedMs;
    });
    const resolvedTotalPages = Math.max(1, Math.ceil(sorted.length / WALLPAPER_PAGE_SIZE));
    const clampedPage = Math.min(resolvedTotalPages, Math.max(1, requestedPage));
    const start = (clampedPage - 1) * WALLPAPER_PAGE_SIZE;
    const slice = sorted.slice(start, start + WALLPAPER_PAGE_SIZE);

    if (!activePath && mockItems.length > 0) {
      activePath = mockItems[0].path;
    }

    applyPageResponse({
      directory: mockDirectory,
      directoryName: "Wallpapers",
      totalItems: sorted.length,
      page: clampedPage,
      pageSize: WALLPAPER_PAGE_SIZE,
      totalPages: resolvedTotalPages,
      activePath,
      fitMode,
      items: slice,
    });
  }

  async function loadPreviewFor(item: WallpaperItem) {
    previewSeq += 1;
    const currentSeq = previewSeq;

    if (!isTauriRuntime) {
      previewUrl = item.thumbnail;
      previewLoading = false;
      return;
    }

    const cached = previewCache.get(item.path);
    if (cached) {
      previewUrl = cached.preview;
      previewLoading = false;
      return;
    }

    previewUrl = item.thumbnail;
    previewLoading = true;
    try {
      const response = await invoke<WallpaperPreviewResponse>("get_wallpaper_preview", {
        path: item.path,
      });
      if (currentSeq !== previewSeq) {
        return;
      }
      previewCache.set(item.path, response);
      if (previewCache.size > 24) {
        const firstKey = previewCache.keys().next().value;
        if (firstKey) {
          previewCache.delete(firstKey);
        }
      }
      previewUrl = response.preview;
      if (response.width > 0 && response.height > 0) {
        items = items.map((entry) =>
          entry.path === item.path
            ? { ...entry, width: response.width, height: response.height }
            : entry
        );
      }
    } catch {
      if (currentSeq === previewSeq) {
        previewUrl = item.thumbnail;
      }
    } finally {
      if (currentSeq === previewSeq) {
        previewLoading = false;
      }
    }
  }

  async function loadPage(requestedPage = page, nextSort = sort) {
    pageSeq += 1;
    const currentSeq = pageSeq;
    errorMessage = null;

    if (!isTauriRuntime) {
      loadMockPage(requestedPage, nextSort);
      return;
    }

    loading = true;
    try {
      const response = await invoke<WallpaperPageResponse>("get_wallpapers_page", {
        page: requestedPage,
        pageSize: WALLPAPER_PAGE_SIZE,
        sort: nextSort,
      });
      if (currentSeq !== pageSeq) {
        return;
      }
      applyPageResponse(response);
    } catch (err) {
      if (currentSeq === pageSeq) {
        errorMessage = err instanceof Error ? err.message : String(err);
      }
    } finally {
      if (currentSeq === pageSeq) {
        loading = false;
      }
    }
  }

  function ensureLoaded() {
    if (initialized) {
      return;
    }
    initialized = true;
    void loadPage(1, sort);
  }

  async function pickDirectory() {
    errorMessage = null;
    if (!isTauriRuntime) {
      mockDirectory = "C:\\Users\\Preview\\Pictures\\Wallpapers";
      loadMockPage(1, sort);
      showStatus("Folder updated");
      return;
    }

    dialogOpen = true;
    try {
      const response = await invoke<WallpaperPageResponse | null>(
        "pick_wallpaper_directory",
        {
          pageSize: WALLPAPER_PAGE_SIZE,
          sort,
        }
      );
      if (response) {
        previewCache.clear();
        selectedPath = null;
        applyPageResponse(response);
        showStatus("Wallpaper folder updated");
      }
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      dialogOpen = false;
    }
  }

  function refresh() {
    previewCache.clear();
    void loadPage(page, sort);
  }

  function setSort(nextSort: WallpaperSort) {
    if (sort === nextSort) {
      return;
    }
    sort = nextSort;
    try {
      window.localStorage.setItem(SORT_STORAGE_KEY, nextSort);
    } catch {}
    void loadPage(1, nextSort);
  }

  function goToPage(nextPage: number) {
    const clamped = Math.min(totalPages, Math.max(1, nextPage));
    if (clamped === page) {
      return;
    }
    selectedPath = null;
    void loadPage(clamped, sort);
  }

  function selectItem(item: WallpaperItem) {
    selectedPath = item.path;
    void loadPreviewFor(item);
  }

  function setFitMode(mode: WallpaperFitMode) {
    fitMode = mode;
  }

  async function applyWallpaper(item: WallpaperItem) {
    errorMessage = null;
    if (!isTauriRuntime) {
      activePath = item.path;
      showStatus("Wallpaper applied");
      return;
    }

    applyingPath = item.path;
    try {
      const result = await invoke<WallpaperApplyResult>("apply_wallpaper", {
        path: item.path,
        fitMode,
      });
      activePath = result.activePath;
      fitMode = result.fitMode;
      showStatus("Wallpaper applied");
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      applyingPath = null;
    }
  }

  async function openDirectory() {
    if (!isTauriRuntime || !directory) {
      return;
    }
    try {
      await invoke("open_wallpaper_directory");
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    }
  }

  function mount(): () => void {
    return () => {
      if (statusTimer !== undefined) {
        window.clearTimeout(statusTimer);
      }
    };
  }

  return {
    get directory() {
      return directory;
    },
    get directoryName() {
      return directoryName;
    },
    get items() {
      return items;
    },
    get totalItems() {
      return totalItems;
    },
    get page() {
      return page;
    },
    get pageSize() {
      return pageSize;
    },
    get totalPages() {
      return totalPages;
    },
    get sort() {
      return sort;
    },
    get activePath() {
      return activePath;
    },
    get fitMode() {
      return fitMode;
    },
    get selectedItem() {
      return selectedItem;
    },
    get previewUrl() {
      return previewUrl;
    },
    get previewLoading() {
      return previewLoading;
    },
    get loading() {
      return loading;
    },
    get applyingPath() {
      return applyingPath;
    },
    get needsPin() {
      return needsPin;
    },
    get errorMessage() {
      return errorMessage;
    },
    get statusMessage() {
      return statusMessage;
    },
    ensureLoaded,
    pickDirectory,
    refresh,
    setSort,
    goToPage,
    selectItem,
    setFitMode,
    applyWallpaper,
    openDirectory,
    mount,
  };
}
