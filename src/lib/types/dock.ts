export type DockTabId =
  | "media"
  | "convert"
  | "clipboard"
  | "wallpaper"
  | "pomodoro"
  | "settings";

export type ThemeMode = "light" | "dark" | "system";

export type DockStyle = "notch" | "capsule";

export type MascotMode = "all" | "panels" | "off";

export type DisplayMode = "primary" | "follow" | "all";

export interface DockTabItem {
  id: DockTabId;
  label: string;
}

export interface DockExpandedDimensions {
  width: number;
  height: number;
}

export const DOCK_TABS: readonly DockTabItem[] = [
  { id: "media", label: "Media" },
  { id: "convert", label: "Convert" },
  { id: "clipboard", label: "Clipboard" },
  { id: "wallpaper", label: "Wallpaper" },
  { id: "pomodoro", label: "Pomodoro" },
  { id: "settings", label: "Settings" },
];

export function getDockExpandedDimensions(
  tab: DockTabId,
  style: DockStyle,
  pomodoroView: "timer" | "settings" | "settings-custom" = "timer"
): DockExpandedDimensions {
  if (tab === "wallpaper") {
    return style === "capsule"
      ? { width: 836, height: 388 }
      : { width: 820, height: 368 };
  }
  if (tab === "clipboard") {
    return style === "capsule"
      ? { width: 816, height: 356 }
      : { width: 800, height: 336 };
  }
  if (tab === "pomodoro") {
    if (pomodoroView === "settings-custom") {
      return style === "capsule"
        ? { width: 816, height: 344 }
        : { width: 800, height: 328 };
    }
    if (pomodoroView === "settings") {
      return style === "capsule"
        ? { width: 816, height: 276 }
        : { width: 800, height: 260 };
    }
    return style === "capsule"
      ? { width: 816, height: 264 }
      : { width: 800, height: 248 };
  }
  if (tab === "settings") {
    return style === "capsule"
      ? { width: 816, height: 416 }
      : { width: 800, height: 396 };
  }
  return style === "capsule"
    ? { width: 816, height: 212 }
    : { width: 800, height: 192 };
}

export function getWelcomeExpandedDimensions(
  style: DockStyle
): DockExpandedDimensions {
  return style === "capsule"
    ? { width: 688, height: 242 }
    : { width: 680, height: 236 };
}
