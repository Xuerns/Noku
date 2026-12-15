import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  NOTIFICATION_DISPLAY_MS,
  createBrowserPomodoroState,
  formatPomodoroTime,
  pomodoroPhaseLabel,
  type PomodoroNotification,
  type PomodoroSettings,
  type PomodoroState,
} from "$lib/types/pomodoro";

const STATE_EVENT = "pomodoro://state";
const DISPLAY_TICK_MS = 250;

function commandErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return "Pomodoro action failed";
}

export function createPomodoroController(
  isTauriRuntime: boolean,
  isPrimaryWindow: boolean
) {
  let state = $state<PomodoroState>(createBrowserPomodoroState());
  let nowMs = $state(Date.now());
  let errorMessage = $state<string | null>(null);
  let disposed = false;
  let unlistenState: (() => void) | undefined;
  let displayTimer: number | undefined;
  let audioContext: AudioContext | null = null;
  let lastSeenNotificationId = 0;
  let snapshotReceived = false;

  let remainingMs = $derived.by(() => {
    if (state.status !== "running" || state.endsAtMs === null) {
      return Math.max(0, state.remainingMs);
    }
    return Math.max(0, state.endsAtMs - nowMs);
  });

  let timeText = $derived(formatPomodoroTime(remainingMs));

  let phaseLabel = $derived(pomodoroPhaseLabel(state.phase));

  let progress = $derived.by(() => {
    if (state.phaseDurationMs <= 0) {
      return 0;
    }
    const elapsed = state.phaseDurationMs - remainingMs;
    return Math.min(1, Math.max(0, elapsed / state.phaseDurationMs));
  });

  let activeNotification = $derived.by<PomodoroNotification | null>(() => {
    const notification = state.lastNotification;
    if (!notification) {
      return null;
    }
    const age = nowMs - notification.atMs;
    if (age < 0 || age >= NOTIFICATION_DISPLAY_MS) {
      return null;
    }
    return notification;
  });

  let isActive = $derived(state.status !== "idle");

  function ensureAudioContext(): AudioContext | null {
    if (!isPrimaryWindow || typeof window === "undefined") {
      return null;
    }
    if (!audioContext) {
      audioContext = new window.AudioContext();
    }
    return audioContext;
  }

  async function prepareAudio() {
    const context = ensureAudioContext();
    if (!context) {
      return;
    }
    if (context.state === "suspended") {
      await context.resume().catch(() => {});
    }
  }

  function playChime() {
    if (!state.settings.soundEnabled || state.settings.volume <= 0) {
      return;
    }
    const context = ensureAudioContext();
    if (!context || context.state !== "running") {
      return;
    }

    const start = context.currentTime;
    const volume = Math.min(1, Math.max(0, state.settings.volume / 100));
    const gain = context.createGain();
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.linearRampToValueAtTime(0.12 * volume, start + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.55);
    gain.connect(context.destination);

    const oscillator = context.createOscillator();
    oscillator.type = "sine";
    oscillator.frequency.setValueAtTime(660, start);
    oscillator.frequency.setValueAtTime(880, start + 0.18);
    oscillator.connect(gain);
    oscillator.start(start);
    oscillator.stop(start + 0.58);
  }

  function applySnapshot(next: PomodoroState) {
    if (next.revision < state.revision) {
      return;
    }

    const nextNotificationId = next.lastNotification?.id ?? null;
    const notificationAdvanced =
      snapshotReceived &&
      nextNotificationId !== null &&
      nextNotificationId > lastSeenNotificationId;
    snapshotReceived = true;

    state = next;
    nowMs = Date.now();

    if (nextNotificationId !== null) {
      lastSeenNotificationId = Math.max(lastSeenNotificationId, nextNotificationId);
    }
    if (notificationAdvanced) {
      playChime();
    }
  }

  async function refresh() {
    if (!isTauriRuntime || disposed) {
      return;
    }
    try {
      const next = await invoke<PomodoroState>("pomodoro_get_state");
      if (!disposed) {
        applySnapshot(next);
      }
    } catch {}
  }

  async function runCommand(
    command: string,
    payload: Record<string, unknown>
  ) {
    if (!isTauriRuntime) {
      return;
    }
    errorMessage = null;
    try {
      const next = await invoke<PomodoroState>(command, payload);
      if (!disposed) {
        applySnapshot(next);
      }
    } catch (error) {
      errorMessage = commandErrorMessage(error);
      await refresh();
    }
  }

  async function start() {
    await prepareAudio();
    await runCommand("pomodoro_start", { generation: state.generation });
  }

  async function pause() {
    await runCommand("pomodoro_pause", { generation: state.generation });
  }

  async function resume() {
    await runCommand("pomodoro_resume", { generation: state.generation });
  }

  async function skip() {
    await runCommand("pomodoro_skip", { generation: state.generation });
  }

  async function reset() {
    await runCommand("pomodoro_reset", { generation: state.generation });
  }

  async function resetCycle() {
    await runCommand("pomodoro_reset_cycle", { generation: state.generation });
  }

  async function updateSettings(settings: PomodoroSettings) {
    const previous = state.settings;
    await runCommand("pomodoro_update_settings", { settings });
    const soundChanged =
      state.settings.soundEnabled &&
      (!previous.soundEnabled || state.settings.volume !== previous.volume);
    if (soundChanged) {
      await prepareAudio();
      playChime();
    }
  }

  function mount(): () => void {
    if (typeof window === "undefined") {
      return () => {};
    }

    disposed = false;
    displayTimer = window.setInterval(() => {
      nowMs = Date.now();
    }, DISPLAY_TICK_MS);

    if (isTauriRuntime) {
      listen<PomodoroState>(STATE_EVENT, (event) => {
        if (!disposed) {
          applySnapshot(event.payload);
        }
      })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlistenState = unlisten;
          }
        })
        .catch(() => {});

      invoke<PomodoroState>("pomodoro_get_state")
        .then((next) => {
          if (!disposed) {
            applySnapshot(next);
          }
        })
        .catch(() => {});
    }

    return () => {
      disposed = true;
      if (displayTimer !== undefined) {
        window.clearInterval(displayTimer);
        displayTimer = undefined;
      }
      unlistenState?.();
      unlistenState = undefined;
    };
  }

  return {
    get state() {
      return state;
    },
    get remainingMs() {
      return remainingMs;
    },
    get timeText() {
      return timeText;
    },
    get phaseLabel() {
      return phaseLabel;
    },
    get progress() {
      return progress;
    },
    get activeNotification() {
      return activeNotification;
    },
    get isActive() {
      return isActive;
    },
    get errorMessage() {
      return errorMessage;
    },
    mount,
    start,
    pause,
    resume,
    skip,
    reset,
    resetCycle,
    updateSettings,
  };
}
