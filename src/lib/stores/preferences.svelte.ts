import type { ThemeMode } from "$lib/types/dock";

const THEME_STORAGE_KEY = "color-scheme";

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

export function createDockPreferences() {
  let theme = $state<ThemeMode>(readStoredTheme());
  let systemScheme = $state<"light" | "dark">(readSystemScheme());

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

  function mount(): () => void {
    if (typeof window === "undefined") {
      return () => {};
    }

    syncColorSchemeMeta(theme);

    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    const handleMediaChange = (event: MediaQueryListEvent) => {
      systemScheme = event.matches ? "dark" : "light";
    };
    const handleStorage = (event: StorageEvent) => {
      if (event.key !== THEME_STORAGE_KEY) {
        return;
      }
      const next = readStoredTheme();
      theme = next;
      syncColorSchemeMeta(next);
    };

    mediaQuery.addEventListener("change", handleMediaChange);
    window.addEventListener("storage", handleStorage);

    return () => {
      mediaQuery.removeEventListener("change", handleMediaChange);
      window.removeEventListener("storage", handleStorage);
    };
  }

  return {
    get theme() {
      return theme;
    },
    get systemScheme() {
      return systemScheme;
    },
    setTheme,
    mount,
  };
}
