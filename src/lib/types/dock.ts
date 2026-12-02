export type DockTabId = "media" | "convert" | "clipboard" | "settings";

export type ThemeMode = "light" | "dark" | "system";

export type DockStyle = "notch" | "capsule";

export interface DockTabItem {
  id: DockTabId;
  label: string;
}

export const DOCK_TABS: readonly DockTabItem[] = [
  { id: "media", label: "Media" },
  { id: "convert", label: "Convert" },
  { id: "clipboard", label: "Clipboard" },
  { id: "settings", label: "Settings" },
];
