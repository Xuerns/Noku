<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import {
    NOTIFICATION_DISPLAY_MS,
    type PomodoroNotification,
    type PomodoroStatus,
  } from "$lib/types/pomodoro";

  interface Props {
    phaseLabel: string;
    timeText: string;
    status: PomodoroStatus;
    notification?: PomodoroNotification | null;
    alertDurationMs?: number;
    showMascot?: boolean;
    onDismissAlert?: () => void;
    onNaturalWidth?: (width: number) => void;
  }

  let {
    phaseLabel,
    timeText,
    status,
    notification = null,
    alertDurationMs = NOTIFICATION_DISPLAY_MS,
    showMascot = true,
    onDismissAlert,
    onNaturalWidth,
  }: Props = $props();

  let mirrorEl = $state<HTMLDivElement | null>(null);
  let paused = $derived(status === "paused");

  let expression = $derived.by(() => {
    if (notification) {
      return notification.phase === "focus"
        ? MASCOT["sparkling-joy"]
        : MASCOT.cheering;
    }
    if (paused) {
      return MASCOT.sleeping;
    }
    return null;
  });

  function handleStopClick(event: MouseEvent) {
    event.stopPropagation();
    onDismissAlert?.();
  }

  $effect(() => {
    void timeText;
    void phaseLabel;
    void notification;
    void status;
    void showMascot;
    if (!mirrorEl || !onNaturalWidth) {
      return;
    }
    const width = mirrorEl.offsetWidth;
    if (width > 0) {
      onNaturalWidth(width);
    }
  });
</script>

<div
  class={`relative flex h-full w-full items-center justify-center gap-2 ${
    showMascot ? "pl-3 pr-4" : "px-4"
  }`}
>
  {#if showMascot}
    {#if expression}
      <img
        src={expression}
        alt=""
        aria-hidden="true"
        class="h-[21px] w-[30px] shrink-0 -translate-y-[0.5px] select-none object-contain"
        draggable="false"
      />
    {:else}
      <picture class="flex h-[21px] w-[30px] shrink-0 -translate-y-[0.5px] items-center justify-center">
        <source srcset={MASCOT["peek-happy"]} media="(prefers-reduced-motion: reduce)" />
        <img
          src={MASCOT["peek-happy-anim"]}
          alt=""
          aria-hidden="true"
          class="h-[21px] w-[30px] select-none object-contain"
          draggable="false"
        />
      </picture>
    {/if}
  {/if}

  {#if notification}
    <div class="pomo-alert-enter flex min-w-0 items-center gap-2">
      <span class="flex h-3 shrink-0 items-center gap-[2px]" aria-hidden="true">
        <span class="pomo-alert-wave pomo-alert-wave-1 h-full w-[2px] rounded-full bg-accent"></span>
        <span class="pomo-alert-wave pomo-alert-wave-2 h-full w-[2px] rounded-full bg-accent"></span>
        <span class="pomo-alert-wave pomo-alert-wave-3 h-full w-[2px] rounded-full bg-accent"></span>
        <span class="pomo-alert-wave pomo-alert-wave-4 h-full w-[2px] rounded-full bg-accent"></span>
      </span>
      <p
        class="min-w-0 max-w-[200px] truncate text-[12px] leading-none font-medium tracking-[-0.01em] text-fg"
        role="status"
        aria-live="polite"
      >
        {notification.message}
      </p>
    </div>
  {:else}
    <span class="text-[10px] leading-none font-medium tracking-[0.01em] text-fg-muted">
      {phaseLabel}
    </span>
  {/if}

  <span
    class={`w-[6ch] text-right font-mono text-[13px] leading-none font-bold tracking-[0.03em] tabular-nums ${
      paused ? "text-fg-muted" : "text-fg"
    }`}
  >
    {timeText}
  </span>

  {#if notification && onDismissAlert}
    <button
      type="button"
      class="flex size-5 shrink-0 items-center justify-center rounded-md text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
      aria-label="Stop alert sound"
      title="Stop alert"
      onclick={handleStopClick}
    >
      <svg class="size-2.5" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
        <rect x="3" y="3" width="10" height="10" rx="2" />
      </svg>
    </button>
  {:else if paused}
    <svg
      class="size-3 shrink-0 text-fg-muted"
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-label="Paused"
    >
      <rect x="3.5" y="2.5" width="3" height="11" rx="1.2" />
      <rect x="9.5" y="2.5" width="3" height="11" rx="1.2" />
    </svg>
  {/if}

  {#if notification}
    {#key notification.id}
      <span
        class="pomo-alert-countdown pointer-events-none absolute inset-x-0 bottom-0 h-[2px] bg-accent"
        style={`--alert-duration: ${alertDurationMs}ms;`}
        aria-hidden="true"
      ></span>
    {/key}
  {/if}

  <div
    bind:this={mirrorEl}
    aria-hidden="true"
    class={`pointer-events-none invisible absolute top-0 left-0 inline-flex h-8 w-max items-center justify-center gap-2 whitespace-nowrap ${
      showMascot ? "pl-3 pr-4" : "px-4"
    }`}
  >
    {#if showMascot}
      <span class="h-[21px] w-[30px] shrink-0"></span>
    {/if}
    {#if notification}
      <span class="h-3 w-[14px] shrink-0"></span>
      <span class="max-w-[200px] truncate text-[12px] leading-none font-medium tracking-[-0.01em]">
        {notification.message}
      </span>
    {:else}
      <span class="text-[10px] leading-none font-medium tracking-[0.01em]">
        {phaseLabel}
      </span>
    {/if}
    <span class="w-[6ch] text-right font-mono text-[13px] leading-none font-bold tracking-[0.03em] tabular-nums">
      {timeText}
    </span>
    {#if notification && onDismissAlert}
      <span class="size-5 shrink-0"></span>
    {:else if paused}
      <span class="size-3 shrink-0"></span>
    {/if}
  </div>
</div>
