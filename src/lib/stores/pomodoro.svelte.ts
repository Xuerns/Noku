import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createPomodoroAudioEngine } from "$lib/stores/pomodoroAudio";
import {
  NOTIFICATION_DISPLAY_MS,
  POMODORO_SOUND_LIMITS,
  createBrowserPomodoroState,
  formatPomodoroTime,
  pomodoroPhaseLabel,
  presetPlaybackDurationMs,
  type PickedCustomSound,
  type PomodoroNotification,
  type PomodoroSettings,
  type PomodoroState,
} from "$lib/types/pomodoro";

const STATE_EVENT = "pomodoro://state";
const ALERT_DISMISS_EVENT = "pomodoro://alert-dismiss";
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

function alertDurationForSettings(settings: PomodoroSettings): number {
  if (!settings.soundEnabled || settings.volume <= 0) {
    return NOTIFICATION_DISPLAY_MS;
  }
  if (settings.soundPreset === "custom" && settings.customSoundDurationMs > 0) {
    return Math.max(
      POMODORO_SOUND_LIMITS.minAudioDurationMs,
      Math.min(POMODORO_SOUND_LIMITS.maxClipDurationMs, settings.clipDurationMs)
    );
  }
  return Math.max(
    NOTIFICATION_DISPLAY_MS,
    presetPlaybackDurationMs(settings.soundPreset)
  );
}

export function createPomodoroController(
  isTauriRuntime: boolean,
  isPrimaryWindow: boolean
) {
  let state = $state<PomodoroState>(createBrowserPomodoroState());
  let nowMs = $state(Date.now());
  let errorMessage = $state<string | null>(null);
  let customPeaks = $state<number[]>([]);
  let customAudioLoading = $state(false);
  let pickingSound = $state(false);
  let previewPlaying = $state(false);
  let previewProgress = $state(0);
  let alertPlaying = $state(false);
  let alertDurationMs = $state(NOTIFICATION_DISPLAY_MS);
  let alertNotification = $state<PomodoroNotification | null>(null);

  let disposed = false;
  let unlistenState: (() => void) | undefined;
  let unlistenDismiss: (() => void) | undefined;
  let displayTimer: number | undefined;
  let alertTimer: number | undefined;
  let lastSeenNotificationId = 0;
  let snapshotReceived = false;
  let loadedCustomKey = "";

  const audio = createPomodoroAudioEngine();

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
    if (alertPlaying && alertNotification) {
      return alertNotification;
    }
    return null;
  });

  let isActive = $derived(state.status !== "idle");
  let needsPin = $derived(pickingSound);

  function clearAlertTimer() {
    if (alertTimer !== undefined) {
      window.clearTimeout(alertTimer);
      alertTimer = undefined;
    }
  }

  function stopAlertLocal() {
    clearAlertTimer();
    if (alertPlaying) {
      alertPlaying = false;
      alertNotification = null;
    }
    if (isPrimaryWindow && !previewPlaying) {
      audio.stop();
    }
  }

  function stopPreview() {
    if (previewPlaying) {
      previewPlaying = false;
      previewProgress = 0;
      audio.stop();
    }
  }

  async function ensureCustomAudioLoaded(force = false): Promise<boolean> {
    if (!isTauriRuntime) {
      return false;
    }
    const key = `${state.settings.customSoundName ?? ""}:${state.settings.customSoundDurationMs}`;
    if (!force && audio.hasCustomBuffer && loadedCustomKey === key) {
      return true;
    }
    if (!force && state.settings.customSoundDurationMs <= 0) {
      audio.clearCustomBuffer();
      customPeaks = [];
      loadedCustomKey = "";
      return false;
    }

    customAudioLoading = true;
    try {
      const raw = await invoke<ArrayBuffer>("pomodoro_read_custom_sound");
      const decoded = await audio.decodeCustomBuffer(raw);
      if (!disposed) {
        customPeaks = decoded.peaks;
        loadedCustomKey = key;
      }
      return true;
    } catch {
      if (!disposed) {
        audio.clearCustomBuffer();
        customPeaks = [];
        loadedCustomKey = "";
      }
      return false;
    } finally {
      if (!disposed) {
        customAudioLoading = false;
      }
    }
  }

  async function triggerAlertPlayback(notification: PomodoroNotification) {
    stopPreview();
    clearAlertTimer();

    const duration = alertDurationForSettings(state.settings);
    alertNotification = notification;
    alertDurationMs = duration;
    alertPlaying = true;

    alertTimer = window.setTimeout(() => {
      alertTimer = undefined;
      alertPlaying = false;
      alertNotification = null;
    }, duration);

    if (
      !isPrimaryWindow ||
      !state.settings.soundEnabled ||
      state.settings.volume <= 0
    ) {
      return;
    }

    await audio.prepare();
    if (disposed || !alertPlaying) {
      return;
    }

    if (state.settings.soundPreset === "custom") {
      const ready = await ensureCustomAudioLoaded();
      if (disposed || !alertPlaying) {
        return;
      }
      if (ready) {
        audio.playCustomClip(
          state.settings.clipStartMs,
          state.settings.clipDurationMs,
          state.settings.volume,
          undefined,
          () => {
            if (alertPlaying) {
              stopAlertLocal();
            }
          }
        );
        return;
      }
      audio.playPreset("chime", state.settings.volume);
      return;
    }

    audio.playPreset(state.settings.soundPreset, state.settings.volume);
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
      lastSeenNotificationId = Math.max(
        lastSeenNotificationId,
        nextNotificationId
      );
    }

    if (next.settings.customSoundDurationMs > 0) {
      const nextKey = `${next.settings.customSoundName ?? ""}:${next.settings.customSoundDurationMs}`;
      if (nextKey !== loadedCustomKey && !customAudioLoading) {
        void ensureCustomAudioLoaded();
      }
    } else if (loadedCustomKey !== "") {
      audio.clearCustomBuffer();
      customPeaks = [];
      loadedCustomKey = "";
    }

    if (notificationAdvanced && next.lastNotification) {
      void triggerAlertPlayback(next.lastNotification);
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

  async function dismissAlert() {
    stopAlertLocal();
    if (!isTauriRuntime) {
      return;
    }
    try {
      await invoke("pomodoro_dismiss_alert");
    } catch {}
  }

  async function start() {
    await dismissAlert();
    await audio.prepare();
    await runCommand("pomodoro_start", { generation: state.generation });
  }

  async function pause() {
    await dismissAlert();
    await runCommand("pomodoro_pause", { generation: state.generation });
  }

  async function resume() {
    await dismissAlert();
    await audio.prepare();
    await runCommand("pomodoro_resume", { generation: state.generation });
  }

  async function skip() {
    await dismissAlert();
    await runCommand("pomodoro_skip", { generation: state.generation });
  }

  async function reset() {
    await dismissAlert();
    await runCommand("pomodoro_reset", { generation: state.generation });
  }

  async function resetCycle() {
    await dismissAlert();
    await runCommand("pomodoro_reset_cycle", { generation: state.generation });
  }

  async function startPreview(active: PomodoroSettings) {
    if (!active.soundEnabled || active.volume <= 0) {
      return;
    }

    if (alertPlaying) {
      await dismissAlert();
    }

    await audio.prepare();
    if (disposed) {
      return;
    }

    if (active.soundPreset === "custom") {
      const ready = await ensureCustomAudioLoaded();
      if (!ready || disposed) {
        errorMessage = "Select a valid custom audio file first.";
        return;
      }
      previewPlaying = true;
      previewProgress = 0;
      const started = audio.playCustomClip(
        active.clipStartMs,
        active.clipDurationMs,
        active.volume,
        (ratio) => {
          if (!disposed && previewPlaying) {
            previewProgress = ratio;
          }
        },
        () => {
          if (!disposed) {
            previewPlaying = false;
            previewProgress = 0;
          }
        }
      );
      if (!started) {
        previewPlaying = false;
        previewProgress = 0;
      }
      return;
    }

    previewPlaying = true;
    previewProgress = 0;
    const started = audio.playPreset(active.soundPreset, active.volume, () => {
      if (!disposed) {
        previewPlaying = false;
        previewProgress = 0;
      }
    });
    if (!started) {
      previewPlaying = false;
      previewProgress = 0;
    }
  }

  async function togglePreview() {
    if (previewPlaying) {
      stopPreview();
      return;
    }
    await startPreview(state.settings);
  }

  async function updateSettings(settings: PomodoroSettings) {
    const previous = state.settings;
    if (!settings.soundEnabled && (alertPlaying || previewPlaying)) {
      stopPreview();
      await dismissAlert();
    }
    await runCommand("pomodoro_update_settings", { settings });

    const soundJustEnabled =
      state.settings.soundEnabled && !previous.soundEnabled;
    const volumeChanged =
      state.settings.soundEnabled && state.settings.volume !== previous.volume;
    const presetChanged =
      state.settings.soundEnabled &&
      state.settings.soundPreset !== previous.soundPreset;
    const clipChanged =
      state.settings.soundEnabled &&
      state.settings.soundPreset === "custom" &&
      (state.settings.clipStartMs !== previous.clipStartMs ||
        state.settings.clipDurationMs !== previous.clipDurationMs);

    if (soundJustEnabled || volumeChanged || presetChanged || clipChanged) {
      stopPreview();
      await startPreview(state.settings);
    }
  }

  async function pickCustomSound() {
    if (!isTauriRuntime || pickingSound) {
      return;
    }
    stopPreview();
    errorMessage = null;
    pickingSound = true;
    try {
      const picked = await invoke<PickedCustomSound | null>(
        "pomodoro_pick_custom_sound"
      );
      if (!picked || disposed) {
        return;
      }

      customAudioLoading = true;
      const raw = await invoke<ArrayBuffer>("pomodoro_read_custom_sound");
      let decoded;
      try {
        decoded = await audio.decodeCustomBuffer(raw);
      } catch (decodeError) {
        await invoke("pomodoro_remove_custom_sound").catch(() => {});
        audio.clearCustomBuffer();
        customPeaks = [];
        loadedCustomKey = "";
        throw decodeError;
      }

      if (disposed) {
        return;
      }

      const clipDurationMs = Math.min(
        POMODORO_SOUND_LIMITS.defaultClipDurationMs,
        Math.max(
          Math.min(POMODORO_SOUND_LIMITS.minClipDurationMs, decoded.durationMs),
          Math.min(POMODORO_SOUND_LIMITS.maxClipDurationMs, decoded.durationMs)
        )
      );

      customPeaks = decoded.peaks;
      const nextSettings: PomodoroSettings = {
        ...state.settings,
        soundEnabled: true,
        soundPreset: "custom",
        customSoundName: picked.fileName,
        customSoundDurationMs: decoded.durationMs,
        clipStartMs: 0,
        clipDurationMs,
      };
      loadedCustomKey = `${picked.fileName}:${decoded.durationMs}`;
      await runCommand("pomodoro_update_settings", { settings: nextSettings });
      if (!disposed && !errorMessage) {
        await startPreview(state.settings);
      }
    } catch (error) {
      if (!disposed) {
        errorMessage = commandErrorMessage(error);
      }
    } finally {
      if (!disposed) {
        pickingSound = false;
        customAudioLoading = false;
      }
    }
  }

  async function removeCustomSound() {
    stopPreview();
    if (!isTauriRuntime) {
      return;
    }
    errorMessage = null;
    try {
      const next = await invoke<PomodoroState>("pomodoro_remove_custom_sound");
      if (!disposed) {
        audio.clearCustomBuffer();
        customPeaks = [];
        loadedCustomKey = "";
        applySnapshot(next);
      }
    } catch (error) {
      errorMessage = commandErrorMessage(error);
      await refresh();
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

      listen(ALERT_DISMISS_EVENT, () => {
        if (!disposed) {
          stopAlertLocal();
        }
      })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlistenDismiss = unlisten;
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
      stopPreview();
      stopAlertLocal();
      if (displayTimer !== undefined) {
        window.clearInterval(displayTimer);
        displayTimer = undefined;
      }
      unlistenState?.();
      unlistenState = undefined;
      unlistenDismiss?.();
      unlistenDismiss = undefined;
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
    get needsPin() {
      return needsPin;
    },
    get errorMessage() {
      return errorMessage;
    },
    get customPeaks() {
      return customPeaks;
    },
    get customAudioLoading() {
      return customAudioLoading;
    },
    get pickingSound() {
      return pickingSound;
    },
    get previewPlaying() {
      return previewPlaying;
    },
    get previewProgress() {
      return previewProgress;
    },
    get alertPlaying() {
      return alertPlaying;
    },
    get alertDurationMs() {
      return alertDurationMs;
    },
    mount,
    start,
    pause,
    resume,
    skip,
    reset,
    resetCycle,
    updateSettings,
    pickCustomSound,
    removeCustomSound,
    togglePreview,
    stopPreview,
    dismissAlert,
  };
}
