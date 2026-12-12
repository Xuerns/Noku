export type PomodoroPhase = "focus" | "shortBreak" | "longBreak";

export type PomodoroStatus = "idle" | "running" | "paused";

export interface PomodoroSettings {
  focusMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  sessionsBeforeLongBreak: number;
  soundEnabled: boolean;
  volume: number;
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
