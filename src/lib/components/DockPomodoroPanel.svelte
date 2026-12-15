<script lang="ts">
  import DockPomodoroSettings from "$lib/components/DockPomodoroSettings.svelte";
  import {
    NOTIFICATION_DISPLAY_MS,
    type PomodoroSettings,
    type PomodoroState,
  } from "$lib/types/pomodoro";

  export type PomodoroPanelView = "timer" | "settings" | "settings-custom";

  interface Props {
    state: PomodoroState;
    timeText: string;
    phaseLabel: string;
    progress: number;
    interactive: boolean;
    errorMessage?: string | null;
    customPeaks: number[];
    customAudioLoading: boolean;
    pickingSound: boolean;
    previewPlaying: boolean;
    previewProgress: number;
    alertPlaying: boolean;
    alertDurationMs?: number;
    onStart: () => void;
    onPause: () => void;
    onResume: () => void;
    onSkip: () => void;
    onReset: () => void;
    onResetCycle: () => void;
    onUpdateSettings: (settings: PomodoroSettings) => void;
    onPickCustomSound: () => void;
    onRemoveCustomSound: () => void;
    onTogglePreview: () => void;
    onStopPreview: () => void;
    onDismissAlert: () => void;
    onViewChange?: (view: PomodoroPanelView) => void;
  }

  let {
    state: snapshot,
    timeText,
    phaseLabel,
    progress,
    interactive,
    errorMessage = null,
    customPeaks,
    customAudioLoading,
    pickingSound,
    previewPlaying,
    previewProgress,
    alertPlaying,
    alertDurationMs = NOTIFICATION_DISPLAY_MS,
    onStart,
    onPause,
    onResume,
    onSkip,
    onReset,
    onResetCycle,
    onUpdateSettings,
    onPickCustomSound,
    onRemoveCustomSound,
    onTogglePreview,
    onStopPreview,
    onDismissAlert,
    onViewChange,
  }: Props = $props();

  const RADIUS = 56;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;
  const TICK_COUNT = 36;

  const DIAL_TICKS = Array.from({ length: TICK_COUNT }, (_, index) => {
    const angle = (index / TICK_COUNT) * Math.PI * 2 - Math.PI / 2;
    const major = index % 3 === 0;
    const innerR = major ? 43.5 : 45.5;
    const outerR = 48.5;
    return {
      index,
      major,
      threshold: index / TICK_COUNT,
      x1: 64 + innerR * Math.cos(angle),
      y1: 64 + innerR * Math.sin(angle),
      x2: 64 + outerR * Math.cos(angle),
      y2: 64 + outerR * Math.sin(angle),
    };
  });

  let settingsOpen = $state(false);
  let timerActive = $derived(snapshot.status !== "idle");
  let isPaused = $derived(snapshot.status === "paused");
  let clampedProgress = $derived(Math.min(1, Math.max(0, progress)));
  let dashOffset = $derived(CIRCUMFERENCE * (1 - clampedProgress));
  let tipDegrees = $derived(clampedProgress * 360);

  let panelView = $derived.by<PomodoroPanelView>(() => {
    if (!settingsOpen) {
      return "timer";
    }
    return snapshot.settings.soundPreset === "custom"
      ? "settings-custom"
      : "settings";
  });

  $effect(() => {
    onViewChange?.(panelView);
  });

  let headline = $derived.by(() => {
    if (snapshot.status === "running") {
      if (snapshot.phase === "shortBreak") {
        return "Short break";
      }
      if (snapshot.phase === "longBreak") {
        return "Long break";
      }
      return "Focusing";
    }
    if (snapshot.status === "paused") {
      if (snapshot.phase === "shortBreak") {
        return "Short break paused";
      }
      if (snapshot.phase === "longBreak") {
        return "Long break paused";
      }
      return "Focus paused";
    }
    if (snapshot.phase === "shortBreak") {
      return "Short break ready";
    }
    if (snapshot.phase === "longBreak") {
      return "Long break ready";
    }
    return "Ready to focus";
  });

  let totalCycle = $derived(Math.max(1, snapshot.settings.sessionsBeforeLongBreak));
  let completedInCycle = $derived(
    snapshot.phase === "longBreak"
      ? totalCycle
      : Math.min(totalCycle, Math.max(0, snapshot.focusStreak))
  );
  let sessionsUntilLongBreak = $derived(
    Math.max(0, totalCycle - snapshot.focusStreak)
  );
  let cycleSlots = $derived(Array.from({ length: totalCycle }, (_, index) => index));

  let subtitle = $derived.by(() => {
    if (errorMessage) {
      return errorMessage;
    }
    if (snapshot.lastNotification) {
      return snapshot.lastNotification.message;
    }
    if (snapshot.phase === "longBreak") {
      return "Long break in progress";
    }
    if (sessionsUntilLongBreak === 0) {
      return "Long break up next";
    }
    return `${sessionsUntilLongBreak} focus ${sessionsUntilLongBreak === 1 ? "session" : "sessions"} until long break`;
  });

  function closeSettings() {
    onStopPreview();
    settingsOpen = false;
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && alertPlaying) {
      event.preventDefault();
      onDismissAlert();
    }
  }

  const primaryButton =
    "inline-flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-[12px] leading-none font-medium text-accent-fg transition-all duration-150 hover:not-disabled:bg-accent-hover active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:cursor-default disabled:opacity-45";
  const ghostButton =
    "inline-flex items-center gap-1.5 rounded-lg px-2.5 py-2 text-[12px] leading-none font-medium text-fg-muted transition-all duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-40";
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="flex h-full w-full flex-col">
  {#if settingsOpen}
    <DockPomodoroSettings
      settings={snapshot.settings}
      {interactive}
      {errorMessage}
      {timerActive}
      {customPeaks}
      {customAudioLoading}
      {pickingSound}
      {previewPlaying}
      {previewProgress}
      onBack={closeSettings}
      onUpdate={onUpdateSettings}
      {onPickCustomSound}
      {onRemoveCustomSound}
      {onTogglePreview}
      {onStopPreview}
    />
  {:else}
    <div class="flex min-h-0 flex-1 items-center gap-6 px-6 py-3.5">
      <div class="relative size-[144px] shrink-0">
        <svg
          class="absolute inset-0 size-full overflow-visible"
          viewBox="0 0 128 128"
          aria-hidden="true"
        >
          <defs>
            <radialGradient id="pomo-dial-bg" cx="50%" cy="35%" r="68%">
              <stop offset="0%" stop-color="var(--dock-surface)" stop-opacity="0.72" />
              <stop offset="100%" stop-color="var(--dock-surface-subtle)" stop-opacity="0.92" />
            </radialGradient>
            <linearGradient id="pomo-arc-grad" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stop-color="var(--dock-accent-hover)" />
              <stop offset="100%" stop-color="var(--dock-accent-bg)" />
            </linearGradient>
          </defs>

          {#if alertPlaying}
            <circle
              cx="64"
              cy="64"
              r={RADIUS}
              fill="none"
              stroke="var(--dock-accent-bg)"
              stroke-width="2"
              class="pomo-alert-ripple pomo-alert-ripple-1"
            />
            <circle
              cx="64"
              cy="64"
              r={RADIUS}
              fill="none"
              stroke="var(--dock-accent-bg)"
              stroke-width="2"
              class="pomo-alert-ripple pomo-alert-ripple-2"
            />
          {/if}

          <circle
            cx="64"
            cy="64"
            r="51"
            fill="url(#pomo-dial-bg)"
            stroke="var(--dock-border)"
            stroke-width="1"
          />

          <g>
            {#each DIAL_TICKS as tick (tick.index)}
              {@const lit = clampedProgress > 0 && tick.threshold <= clampedProgress}
              <line
                x1={tick.x1}
                y1={tick.y1}
                x2={tick.x2}
                y2={tick.y2}
                stroke="currentColor"
                stroke-width={tick.major ? "1.35" : "0.9"}
                stroke-linecap="round"
                class={lit
                  ? isPaused
                    ? "text-fg-muted/60"
                    : "text-accent/70"
                  : tick.major
                    ? "text-fg-subtle/40"
                    : "text-fg-subtle/20"}
              />
            {/each}
          </g>

          <g transform="rotate(-90 64 64)">
            <circle
              cx="64"
              cy="64"
              r={RADIUS}
              fill="none"
              stroke="currentColor"
              stroke-width="4.5"
              class="text-surface"
            />
            <circle
              cx="64"
              cy="64"
              r={RADIUS}
              fill="none"
              stroke={isPaused ? "currentColor" : "url(#pomo-arc-grad)"}
              stroke-width="4.5"
              stroke-linecap="round"
              stroke-dasharray={CIRCUMFERENCE}
              stroke-dashoffset={dashOffset}
              class={`transition-[stroke-dashoffset,color] duration-300 ease-out ${
                isPaused ? "text-fg-muted" : ""
              }`}
            />
          </g>

          {#if clampedProgress > 0.005}
            <g
              class="transition-transform duration-300 ease-out"
              style={`transform: rotate(${tipDegrees}deg); transform-origin: 64px 64px;`}
            >
              <circle
                cx="64"
                cy={64 - RADIUS}
                r="3.1"
                fill={isPaused ? "var(--dock-fg-muted)" : "var(--dock-accent-fg)"}
                stroke={isPaused ? "var(--dock-expanded-bg)" : "var(--dock-accent-bg)"}
                stroke-width="1.6"
              />
            </g>
          {/if}
        </svg>

        <div class="absolute inset-0 flex flex-col items-center justify-center gap-1.5">
          <span
            class={`font-mono text-[29px] leading-none font-bold tracking-[-0.03em] tabular-nums transition-colors duration-200 ${
              isPaused ? "text-fg-muted" : "text-fg"
            }`}
          >
            {timeText}
          </span>
          <span class="text-[9.5px] leading-none font-semibold tracking-[0.08em] uppercase text-fg-muted">
            {phaseLabel}
          </span>
        </div>
      </div>

      <div class="flex h-[132px] min-w-0 flex-1 flex-col justify-between">
        <div class="flex min-w-0 items-start justify-between gap-4">
          <div class="min-w-0 space-y-0.5">
            <h2 class="truncate text-[16px] leading-tight font-semibold tracking-[-0.015em] text-fg">
              {headline}
            </h2>
            <p
              class="truncate text-[12px] leading-snug text-fg-muted"
              title={subtitle}
              aria-live="polite"
            >
              {subtitle}
            </p>
          </div>

          <div class="flex shrink-0 items-center gap-2.5">
            <div class="flex items-baseline gap-1 text-right">
              <span class="font-mono text-[13px] leading-none font-bold tabular-nums text-fg">
                {snapshot.completedToday}
              </span>
              <span class="text-[11px] leading-none text-fg-subtle">
                today
              </span>
            </div>

            <button
              type="button"
              class="flex size-7 items-center justify-center rounded-lg text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
              aria-label="Open Pomodoro settings"
              title="Settings"
              onclick={() => (settingsOpen = true)}
            >
              <svg
                class="size-4"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <circle cx="12" cy="12" r="3" />
                <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
              </svg>
            </button>
          </div>
        </div>

        {#if alertPlaying}
          <div class="pomo-alert-enter relative flex items-center justify-between gap-3 overflow-hidden rounded-xl bg-surface-subtle px-3 py-2">
            <div class="flex min-w-0 items-center gap-2.5">
              <span class="flex h-3.5 shrink-0 items-center gap-[2.5px]" aria-hidden="true">
                <span class="pomo-alert-wave pomo-alert-wave-1 h-full w-[2.5px] rounded-full bg-accent"></span>
                <span class="pomo-alert-wave pomo-alert-wave-2 h-full w-[2.5px] rounded-full bg-accent"></span>
                <span class="pomo-alert-wave pomo-alert-wave-3 h-full w-[2.5px] rounded-full bg-accent"></span>
                <span class="pomo-alert-wave pomo-alert-wave-4 h-full w-[2.5px] rounded-full bg-accent"></span>
              </span>
              <span class="truncate text-[11.5px] leading-none font-medium text-fg">
                Alert playing
              </span>
            </div>

            <button
              type="button"
              class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 text-[11.5px] leading-none font-medium text-accent transition-colors duration-150 hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
              onclick={onDismissAlert}
            >
              <svg class="size-3" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                <rect x="3" y="3" width="10" height="10" rx="2" />
              </svg>
              Stop alert
            </button>

            {#key snapshot.lastNotification?.id ?? 0}
              <span
                class="pomo-alert-countdown pointer-events-none absolute inset-x-0 bottom-0 h-[2px] bg-accent"
                style={`--alert-duration: ${alertDurationMs}ms;`}
                aria-hidden="true"
              ></span>
            {/key}
          </div>
        {:else}
          <div class="flex items-center gap-3">
            <div
              class="flex min-w-0 flex-1 items-center gap-1.5"
              aria-label={`Focus cycle progress: ${completedInCycle} of ${totalCycle}`}
            >
              {#each cycleSlots as slot (slot)}
                {@const isDone = slot < completedInCycle}
                {@const isCurrent =
                  slot === completedInCycle &&
                  snapshot.phase === "focus" &&
                  timerActive}
                <span
                  class={`h-1.5 flex-1 rounded-full transition-colors duration-200 ${
                    isDone
                      ? "bg-accent"
                      : isCurrent
                        ? "bg-accent/45"
                        : "bg-surface"
                  }`}
                ></span>
              {/each}
            </div>
            <span class="shrink-0 font-mono text-[10.5px] leading-none tabular-nums text-fg-subtle">
              {completedInCycle}/{totalCycle}
            </span>
          </div>
        {/if}

        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-1">
            {#if snapshot.status === "idle"}
              <button
                type="button"
                class={primaryButton}
                disabled={!interactive}
                onclick={onStart}
              >
                <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                  <path d="M7.5 5.95a1.25 1.25 0 0 1 1.92-1.05l9.4 6.05a1.25 1.25 0 0 1 0 2.1l-9.4 6.05A1.25 1.25 0 0 1 7.5 18.05V5.95Z" />
                </svg>
                Start
              </button>
            {:else if snapshot.status === "running"}
              <button
                type="button"
                class={primaryButton}
                disabled={!interactive}
                onclick={onPause}
              >
                <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                  <rect x="6.5" y="5" width="3.8" height="14" rx="1.4" />
                  <rect x="13.7" y="5" width="3.8" height="14" rx="1.4" />
                </svg>
                Pause
              </button>
            {:else}
              <button
                type="button"
                class={primaryButton}
                disabled={!interactive}
                onclick={onResume}
              >
                <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                  <path d="M7.5 5.95a1.25 1.25 0 0 1 1.92-1.05l9.4 6.05a1.25 1.25 0 0 1 0 2.1l-9.4 6.05A1.25 1.25 0 0 1 7.5 18.05V5.95Z" />
                </svg>
                Resume
              </button>
            {/if}

            <button
              type="button"
              class={ghostButton}
              disabled={!interactive}
              onclick={onSkip}
            >
              <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <rect x="16.6" y="6" width="2.4" height="12" rx="1.2" />
                <path d="M5.6 6.6a1.1 1.1 0 0 1 1.72-.9l7.28 5.2a1.35 1.35 0 0 1 0 2.2l-7.28 5.2a1.1 1.1 0 0 1-1.72-.9V6.6Z" />
              </svg>
              Skip
            </button>

            <button
              type="button"
              class={ghostButton}
              disabled={!interactive}
              onclick={onReset}
            >
              <svg
                class="size-3.5"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
                <path d="M3 3v5h5" />
              </svg>
              Reset
            </button>
          </div>

          <button
            type="button"
            class="rounded-md px-2 py-1.5 text-[11px] leading-none font-medium text-fg-subtle transition-colors duration-150 hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-40"
            disabled={!interactive}
            onclick={onResetCycle}
          >
            Reset cycle
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>
