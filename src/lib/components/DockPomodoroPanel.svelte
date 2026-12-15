<script lang="ts">
  import DockPomodoroSettings from "$lib/components/DockPomodoroSettings.svelte";
  import type {
    PomodoroSettings,
    PomodoroState,
  } from "$lib/types/pomodoro";

  interface Props {
    state: PomodoroState;
    timeText: string;
    phaseLabel: string;
    progress: number;
    interactive: boolean;
    errorMessage?: string | null;
    onStart: () => void;
    onPause: () => void;
    onResume: () => void;
    onSkip: () => void;
    onReset: () => void;
    onResetCycle: () => void;
    onUpdateSettings: (settings: PomodoroSettings) => void;
  }

  let {
    state: snapshot,
    timeText,
    phaseLabel,
    progress,
    interactive,
    errorMessage = null,
    onStart,
    onPause,
    onResume,
    onSkip,
    onReset,
    onResetCycle,
    onUpdateSettings,
  }: Props = $props();

  const RADIUS = 56;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

  let settingsOpen = $state(false);
  let timerActive = $derived(snapshot.status !== "idle");
  let isPaused = $derived(snapshot.status === "paused");
  let dashOffset = $derived(
    CIRCUMFERENCE * (1 - Math.min(1, Math.max(0, progress)))
  );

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

  const primaryButton =
    "inline-flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-[12px] leading-none font-medium text-accent-fg transition-all duration-150 hover:not-disabled:bg-accent-hover active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:cursor-default disabled:opacity-45";
  const ghostButton =
    "inline-flex items-center gap-1.5 rounded-lg px-2.5 py-2 text-[12px] leading-none font-medium text-fg-muted transition-all duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-40";
</script>

<div class="flex h-full w-full flex-col">
  {#if settingsOpen}
    <DockPomodoroSettings
      settings={snapshot.settings}
      {interactive}
      {errorMessage}
      {timerActive}
      onBack={() => (settingsOpen = false)}
      onUpdate={onUpdateSettings}
    />
  {:else}
    <div class="flex min-h-0 flex-1 items-center gap-6 px-6 py-3.5">
      <div class="relative size-[140px] shrink-0">
        <svg
          class="absolute inset-0 size-full -rotate-90"
          viewBox="0 0 128 128"
          aria-hidden="true"
        >
          <circle
            cx="64"
            cy="64"
            r={RADIUS}
            fill="none"
            stroke="currentColor"
            stroke-width="5"
            class="text-surface"
          />
          <circle
            cx="64"
            cy="64"
            r={RADIUS}
            fill="none"
            stroke="currentColor"
            stroke-width="5"
            stroke-linecap="round"
            stroke-dasharray={CIRCUMFERENCE}
            stroke-dashoffset={dashOffset}
            class={`transition-[stroke-dashoffset,color] duration-300 ease-out ${
              isPaused ? "text-fg-muted" : "text-accent"
            }`}
          />
        </svg>

        <div class="absolute inset-0 flex flex-col items-center justify-center gap-1">
          <span
            class={`font-mono text-[32px] leading-none font-bold tracking-[-0.03em] tabular-nums transition-colors duration-200 ${
              isPaused ? "text-fg-muted" : "text-fg"
            }`}
          >
            {timeText}
          </span>
          <span class="text-[10.5px] leading-none font-medium tracking-[0.02em] text-fg-subtle">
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
