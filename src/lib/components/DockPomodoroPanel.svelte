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
    state,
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

  const RADIUS = 54;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

  let dashOffset = $derived(CIRCUMFERENCE * (1 - Math.min(1, Math.max(0, progress))));
  let statusText = $derived.by(() => {
    if (state.status === "running") {
      return "Timer running";
    }
    if (state.status === "paused") {
      return "Timer paused";
    }
    return "Ready to focus";
  });
  let sessionsUntilLongBreak = $derived(
    Math.max(0, state.settings.sessionsBeforeLongBreak - state.focusStreak)
  );
  let lastMessage = $derived(
    state.lastNotification?.message ?? "No phase changes yet"
  );

  const primaryButton =
    "rounded-lg bg-accent px-3 py-1.5 text-[11px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-50";
  const secondaryButton =
    "rounded-lg border border-line bg-dock px-2.5 py-1.5 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-50";
</script>

<div class="flex h-full w-full flex-col">
  <div class="flex min-h-0 flex-1 items-center gap-5 px-6 py-3">
    <div class="relative size-[132px] shrink-0">
      <svg class="absolute inset-0 size-full -rotate-90" viewBox="0 0 120 120" aria-hidden="true">
        <circle
          cx="60"
          cy="60"
          r={RADIUS}
          fill="none"
          stroke="currentColor"
          stroke-width="4"
          class="text-line"
        />
        <circle
          cx="60"
          cy="60"
          r={RADIUS}
          fill="none"
          stroke="currentColor"
          stroke-width="4"
          stroke-linecap="round"
          stroke-dasharray={CIRCUMFERENCE}
          stroke-dashoffset={dashOffset}
          class="text-accent transition-[stroke-dashoffset] duration-300 ease-out"
        />
      </svg>

      <div class="absolute inset-0 flex flex-col items-center justify-center gap-0.5">
        <span class="font-mono text-[30px] leading-none font-bold tracking-[-0.02em] tabular-nums text-fg">
          {timeText}
        </span>
        <span class="text-[10px] leading-none font-medium tracking-[0.02em] text-fg-muted">
          {phaseLabel}
        </span>
      </div>
    </div>

    <div class="flex h-full min-w-0 flex-1 flex-col justify-center gap-2">
      <div class="flex min-w-0 items-start justify-between gap-3">
        <div class="min-w-0">
          <p class="text-[12px] leading-tight font-medium text-fg">
            {statusText}
          </p>
          <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
            {#if state.phase === "longBreak"}
              Long break in progress
            {:else if sessionsUntilLongBreak === 0}
              Long break next
            {:else}
              {sessionsUntilLongBreak} focus {sessionsUntilLongBreak === 1 ? "session" : "sessions"} until long break
            {/if}
          </p>
        </div>

        <div class="shrink-0 text-right">
          <p class="font-mono text-[13px] leading-none font-bold tabular-nums text-fg">
            {state.completedToday}
          </p>
          <p class="text-[10px] leading-snug text-fg-subtle">
            {state.completedToday === 1 ? "session today" : "sessions today"}
          </p>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-1.5">
        {#if state.status === "idle"}
          <button
            type="button"
            class={primaryButton}
            disabled={!interactive}
            onclick={onStart}
          >
            Start
          </button>
        {:else if state.status === "running"}
          <button
            type="button"
            class={primaryButton}
            disabled={!interactive}
            onclick={onPause}
          >
            Pause
          </button>
        {:else}
          <button
            type="button"
            class={primaryButton}
            disabled={!interactive}
            onclick={onResume}
          >
            Resume
          </button>
        {/if}

        <button
          type="button"
          class={secondaryButton}
          disabled={!interactive}
          onclick={onSkip}
        >
          Skip
        </button>
        <button
          type="button"
          class={secondaryButton}
          disabled={!interactive}
          onclick={onReset}
        >
          Reset
        </button>
        <button
          type="button"
          class="rounded-lg px-1.5 py-1.5 text-[10.5px] leading-none font-medium text-fg-subtle transition-colors duration-150 hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-50"
          disabled={!interactive}
          onclick={onResetCycle}
        >
          Reset cycle
        </button>
      </div>

      <div class="min-h-[31px] min-w-0 rounded-lg border border-line bg-surface-subtle px-2.5 py-1.5">
        <p class="text-[9.5px] leading-none font-medium tracking-[0.04em] uppercase text-fg-subtle">
          Last update
        </p>
        <p
          class={`mt-1 truncate text-[10.5px] leading-none ${
            state.lastNotification ? "text-fg" : "text-fg-subtle"
          }`}
          aria-live="polite"
        >
          {lastMessage}
        </p>
      </div>
    </div>
  </div>

  <DockPomodoroSettings
    settings={state.settings}
    {interactive}
    {errorMessage}
    onUpdate={onUpdateSettings}
  />
</div>
