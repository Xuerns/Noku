import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DisplayMode, DockStyle, MascotMode, ThemeMode } from "$lib/types/dock";

const THEME_STORAGE_KEY = "color-scheme";
const DYNAMIC_WIDTH_STORAGE_KEY = "noku.dock.dynamic_width";
const DOCK_STYLE_STORAGE_KEY = "noku.dock.style";
const MASCOT_MODE_STORAGE_KEY = "noku.dock.mascot_mode";
const DISPLAY_MODE_STORAGE_KEY = "noku.dock.display_mode";
const AUTOSTART_PREVIEW_STORAGE_KEY = "noku.dock.autostart_preview";

function readStoredTheme(): ThemeMode {
  if (typeof window === "undefined") {
    return "system";
  }
  try {
    const raw = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (raw === "light" || raw === "dark") {
      return raw;
    }
  } catch {}
  return "system";
}

function readStoredDynamicWidth(): boolean {
  if (typeof window === "undefined") {
    return true;
  }
  try {
    const raw = window.localStorage.getItem(DYNAMIC_WIDTH_STORAGE_KEY);
    if (raw === "false") {
      return false;
    }
  } catch {}
  return true;
}

function readStoredDockStyle(): DockStyle {
  if (typeof window === "undefined") {
    return "notch";
  }
  try {
    const raw = window.localStorage.getItem(DOCK_STYLE_STORAGE_KEY);
    if (raw === "capsule" || raw === "notch") {
      return raw;
    }
  } catch {}
  return "notch";
}

function readStoredMascotMode(): MascotMode {
  if (typeof window === "undefined") {
    return "all";
  }
  try {
    const raw = window.localStorage.getItem(MASCOT_MODE_STORAGE_KEY);
    if (raw === "all" || raw === "panels" || raw === "off") {
      return raw;
    }
  } catch {}
  return "all";
}

function readStoredDisplayMode(): DisplayMode {
  if (typeof window === "undefined") {
    return "primary";
  }
  try {
    const raw = window.localStorage.getItem(DISPLAY_MODE_STORAGE_KEY);
    if (raw === "primary" || raw === "follow" || raw === "all") {
      return raw;
    }
  } catch {}
  return "primary";
}

function readSystemScheme(): "light" | "dark" {
  if (typeof window === "undefined") {
    return "dark";
  }
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

function syncColorSchemeMeta(mode: ThemeMode) {
  if (typeof document === "undefined") {
    return;
  }
  const meta = document.querySelector('meta[name="color-scheme"]');
  if (!meta) {
    return;
  }
  meta.setAttribute("content", mode === "system" ? "light dark" : mode);
}

function readStoredAutostartPreview(): boolean {
  if (typeof window === "undefined") {
    return false;
  }
  try {
    return window.localStorage.getItem(AUTOSTART_PREVIEW_STORAGE_KEY) === "true";
  } catch {}
  return false;
}

export function createDockPreferences(isTauriRuntime: boolean) {
  let theme = $state<ThemeMode>(readStoredTheme());
  let systemScheme = $state<"light" | "dark">(readSystemScheme());
  let dynamicWidth = $state<boolean>(readStoredDynamicWidth());
  let dockStyle = $state<DockStyle>(readStoredDockStyle());
  let mascotMode = $state<MascotMode>(readStoredMascotMode());
  let displayMode = $state<DisplayMode>(readStoredDisplayMode());
  let autostart = $state<boolean>(
    isTauriRuntime ? false : readStoredAutostartPreview()
  );
  let autostartPending = $state(false);
  let autostartError = $state<string | null>(null);

  function setTheme(mode: ThemeMode) {
    theme = mode;
    syncColorSchemeMeta(mode);
    if (typeof window === "undefined") {
      return;
    }
    try {
      if (mode === "system") {
        window.localStorage.removeItem(THEME_STORAGE_KEY);
      } else {
        window.localStorage.setItem(THEME_STORAGE_KEY, mode);
      }
    } catch {}
  }

  function setDynamicWidth(enabled: boolean) {
    dynamicWidth = enabled;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(DYNAMIC_WIDTH_STORAGE_KEY, String(enabled));
    } catch {}
  }

  function setDockStyle(style: DockStyle) {
    dockStyle = style;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(DOCK_STYLE_STORAGE_KEY, style);
    } catch {}
  }

  function setMascotMode(mode: MascotMode) {
    mascotMode = mode;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(MASCOT_MODE_STORAGE_KEY, mode);
    } catch {}
  }

  function setDisplayMode(mode: DisplayMode) {
    displayMode = mode;
    if (typeof window !== "undefined") {
      try {
        window.localStorage.setItem(DISPLAY_MODE_STORAGE_KEY, mode);
      } catch {}
    }
    if (isTauriRuntime) {
      invoke("set_display_mode", { mode }).catch(() => {});
    }
  }

  async function setAutostart(enabled: boolean) {
    autostartError = null;
    if (!isTauriRuntime) {
      autostart = enabled;
      try {
        window.localStorage.setItem(
          AUTOSTART_PREVIEW_STORAGE_KEY,
          String(enabled)
        );
      } catch {}
      return;
    }

    const previous = autostart;
    autostart = enabled;
    autostartPending = true;
    try {
      const actual = await invoke<boolean>("set_autostart_enabled", {
        enabled,
      });
      autostart = actual;
    } catch (err) {
      autostart = previous;
      autostartError = err instanceof Error ? err.message : String(err);
    } finally {
      autostartPending = false;
    }
  }

  function mount(): () => void {
    if (typeof window === "undefined") {
      return () => {};
    }

    syncColorSchemeMeta(theme);

    let unlistenAutostart: (() => void) | undefined;
    let unlistenDisplayMode: (() => void) | undefined;
    if (isTauriRuntime) {
      invoke<boolean>("get_autostart_enabled")
        .then((enabled) => {
          autostart = enabled;
        })
        .catch(() => {});

      listen<boolean>("autostart-changed", (event) => {
        autostart = event.payload;
        autostartError = null;
      }).then((unlisten) => {
        unlistenAutostart = unlisten;
      });

      listen<DisplayMode>("display-mode-changed", (event) => {
        const next = event.payload;
        if (next === "primary" || next === "follow" || next === "all") {
          displayMode = next;
        }
      }).then((unlisten) => {
        unlistenDisplayMode = unlisten;
      });
    }

    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    const handleMediaChange = (event: MediaQueryListEvent) => {
      systemScheme = event.matches ? "dark" : "light";
    };
    const handleStorage = (event: StorageEvent) => {
      if (event.key === THEME_STORAGE_KEY) {
        const next = readStoredTheme();
        theme = next;
        syncColorSchemeMeta(next);
      } else if (event.key === DYNAMIC_WIDTH_STORAGE_KEY) {
        dynamicWidth = readStoredDynamicWidth();
      } else if (event.key === DOCK_STYLE_STORAGE_KEY) {
        dockStyle = readStoredDockStyle();
      } else if (event.key === MASCOT_MODE_STORAGE_KEY) {
        mascotMode = readStoredMascotMode();
      } else if (event.key === DISPLAY_MODE_STORAGE_KEY) {
        displayMode = readStoredDisplayMode();
      }
    };

    mediaQuery.addEventListener("change", handleMediaChange);
    window.addEventListener("storage", handleStorage);

    return () => {
      mediaQuery.removeEventListener("change", handleMediaChange);
      window.removeEventListener("storage", handleStorage);
      unlistenAutostart?.();
      unlistenDisplayMode?.();
    };
  }

  return {
    get theme() {
      return theme;
    },
    get systemScheme() {
      return systemScheme;
    },
    get dynamicWidth() {
      return dynamicWidth;
    },
    get dockStyle() {
      return dockStyle;
    },
    get mascotMode() {
      return mascotMode;
    },
    get displayMode() {
      return displayMode;
    },
    get showCompactMascot() {
      return mascotMode === "all";
    },
    get showPanelMascot() {
      return mascotMode !== "off";
    },
    get autostart() {
      return autostart;
    },
    get autostartPending() {
      return autostartPending;
    },
    get autostartError() {
      return autostartError;
    },
    setTheme,
    setDynamicWidth,
    setDockStyle,
    setMascotMode,
    setDisplayMode,
    setAutostart,
    mount,
  };
}
