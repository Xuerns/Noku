export type PomodoroPhase = "focus" | "shortBreak" | "longBreak";

export type PomodoroStatus = "idle" | "running" | "paused";

export type PomodoroSoundPreset =
  | "chime"
  | "bell"
  | "marimba"
  | "pulse"
  | "custom";

export interface PomodoroSoundPresetOption {
  id: PomodoroSoundPreset;
  label: string;
}

export const POMODORO_SOUND_PRESETS: readonly PomodoroSoundPresetOption[] = [
  { id: "chime", label: "Chime" },
  { id: "bell", label: "Bell" },
  { id: "marimba", label: "Marimba" },
  { id: "pulse", label: "Pulse" },
  { id: "custom", label: "Custom" },
];

export const POMODORO_SOUND_LIMITS = {
  maxFileBytes: 10 * 1024 * 1024,
  minAudioDurationMs: 500,
  maxAudioDurationMs: 300_000,
  minClipDurationMs: 2_000,
  maxClipDurationMs: 15_000,
  defaultClipDurationMs: 8_000,
  waveformBars: 64,
} as const;

export interface PickedCustomSound {
  fileName: string;
  extension: string;
  sizeBytes: number;
}

export interface PomodoroSettings {
  focusMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  sessionsBeforeLongBreak: number;
  soundEnabled: boolean;
  volume: number;
  soundPreset: PomodoroSoundPreset;
  customSoundName: string | null;
  customSoundDurationMs: number;
  clipStartMs: number;
  clipDurationMs: number;
}

export interface PomodoroNotification {
  id: number;
  message: string;
  phase: PomodoroPhase;
  atMs: number;
}

export interface PomodoroState {
  phase: PomodoroPhase;
  status: PomodoroStatus;
  generation: number;
  revision: number;
  endsAtMs: number | null;
  remainingMs: number;
  phaseDurationMs: number;
  completedToday: number;
  focusStreak: number;
  settings: PomodoroSettings;
  lastNotification: PomodoroNotification | null;
  serverNowMs: number;
}

export const DEFAULT_POMODORO_SETTINGS: PomodoroSettings = {
  focusMinutes: 25,
  shortBreakMinutes: 5,
  longBreakMinutes: 15,
  sessionsBeforeLongBreak: 4,
  soundEnabled: true,
  volume: 70,
  soundPreset: "chime",
  customSoundName: null,
  customSoundDurationMs: 0,
  clipStartMs: 0,
  clipDurationMs: POMODORO_SOUND_LIMITS.defaultClipDurationMs,
};

export const POMODORO_BOUNDS = {
  focusMinutes: { min: 1, max: 180 },
  shortBreakMinutes: { min: 1, max: 60 },
  longBreakMinutes: { min: 1, max: 120 },
  sessionsBeforeLongBreak: { min: 1, max: 12 },
  volume: { min: 0, max: 100 },
} as const;

export const NOTIFICATION_DISPLAY_MS = 5_000;

export function createBrowserPomodoroState(): PomodoroState {
  const phaseDurationMs = DEFAULT_POMODORO_SETTINGS.focusMinutes * 60_000;
  return {
    phase: "focus",
    status: "idle",
    generation: 1,
    revision: 1,
    endsAtMs: null,
    remainingMs: phaseDurationMs,
    phaseDurationMs,
    completedToday: 0,
    focusStreak: 0,
    settings: { ...DEFAULT_POMODORO_SETTINGS },
    lastNotification: null,
    serverNowMs: Date.now(),
  };
}

export function formatPomodoroTime(remainingMs: number): string {
  const safeMs = Number.isFinite(remainingMs) ? Math.max(0, remainingMs) : 0;
  const totalSeconds = Math.ceil(safeMs / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function formatClipTime(ms: number): string {
  const safeMs = Number.isFinite(ms) ? Math.max(0, ms) : 0;
  const totalSeconds = Math.floor(safeMs / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function formatClipDuration(ms: number): string {
  const safeMs = Number.isFinite(ms) ? Math.max(0, ms) : 0;
  return `${(safeMs / 1000).toFixed(1)}s`;
}

export function pomodoroPhaseLabel(phase: PomodoroPhase): string {
  switch (phase) {
    case "shortBreak":
      return "Short break";
    case "longBreak":
      return "Long break";
    default:
      return "Focus";
  }
}

export function presetPlaybackDurationMs(preset: PomodoroSoundPreset): number {
  switch (preset) {
    case "bell":
      return 1_600;
    case "marimba":
      return 1_250;
    case "pulse":
      return 1_750;
    case "chime":
    default:
      return 950;
  }
}
