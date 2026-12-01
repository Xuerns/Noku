export type DockTabId = "media" | "settings";

export type ThemeMode = "light" | "dark" | "system";

export interface DockTabItem {
  id: DockTabId;
  label: string;
}

export const DOCK_TABS: readonly DockTabItem[] = [
  { id: "media", label: "Media" },
  { id: "settings", label: "Settings" },
];
