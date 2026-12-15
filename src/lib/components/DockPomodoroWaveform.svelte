<script lang="ts">
  import {
    POMODORO_SOUND_LIMITS,
    formatClipDuration,
    formatClipTime,
  } from "$lib/types/pomodoro";

  interface Props {
    fileName: string;
    totalDurationMs: number;
    clipStartMs: number;
    clipDurationMs: number;
    peaks: number[];
    loading: boolean;
    previewPlaying: boolean;
    previewProgress: number;
    disabled: boolean;
    onCommitRange: (startMs: number, durationMs: number) => void;
    onTogglePreview: () => void;
    onStopPreview: () => void;
    onReplace: () => void;
    onRemove: () => void;
  }

  let {
    fileName,
    totalDurationMs,
    clipStartMs,
    clipDurationMs,
    peaks,
    loading,
    previewPlaying,
    previewProgress,
    disabled,
    onCommitRange,
    onTogglePreview,
    onStopPreview,
    onReplace,
    onRemove,
  }: Props = $props();

  type DragMode = "move" | "left" | "right" | null;

  const MIN_VISUAL_WIDTH_RATIO = 0.08;

  let trackEl = $state<HTMLDivElement | null>(null);
  let dragMode = $state<DragMode>(null);
  let draftStartMs = $state(0);
  let draftDurationMs = $state<number>(POMODORO_SOUND_LIMITS.defaultClipDurationMs);
  let dragAnchorX = 0;
  let dragInitialStartMs = 0;
  let dragInitialDurationMs = 0;
  let wasPreviewPlayingOnDrag = false;

  $effect(() => {
    if (dragMode === null) {
      draftStartMs = clipStartMs;
      draftDurationMs = clipDurationMs;
    }
  });

  let safeTotalMs = $derived(Math.max(1, totalDurationMs));
  let minClipMs = $derived(
    Math.min(POMODORO_SOUND_LIMITS.minClipDurationMs, safeTotalMs)
  );
  let maxClipMs = $derived(
    Math.min(POMODORO_SOUND_LIMITS.maxClipDurationMs, safeTotalMs)
  );

  let activeStartMs = $derived(dragMode !== null ? draftStartMs : clipStartMs);
  let activeDurationMs = $derived(
    dragMode !== null ? draftDurationMs : clipDurationMs
  );
  let activeEndMs = $derived(
    Math.min(safeTotalMs, activeStartMs + activeDurationMs)
  );

  let rawWidthRatio = $derived(
    Math.min(1, Math.max(0.01, activeDurationMs / safeTotalMs))
  );
  let visualWidthRatio = $derived(
    Math.min(1, Math.max(MIN_VISUAL_WIDTH_RATIO, rawWidthRatio))
  );
  let maxStartMs = $derived(Math.max(0, safeTotalMs - activeDurationMs));
  let visualStartRatio = $derived.by(() => {
    if (maxStartMs <= 0) {
      return 0;
    }
    const travel = Math.max(0, 1 - visualWidthRatio);
    return (activeStartMs / maxStartMs) * travel;
  });
  let visualEndRatio = $derived(
    Math.min(1, visualStartRatio + visualWidthRatio)
  );

  let displayPeaks = $derived.by(() => {
    if (peaks.length > 0) {
      return peaks;
    }
    return Array.from({ length: POMODORO_SOUND_LIMITS.waveformBars }, (_, idx) => {
      const wave = Math.sin(idx * 0.45) * 0.25 + Math.cos(idx * 0.19) * 0.2 + 0.48;
      return Math.min(0.92, Math.max(0.18, wave));
    });
  });

  function beginDrag(mode: Exclude<DragMode, null>, event: PointerEvent) {
    if (disabled || loading || safeTotalMs <= 1) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    wasPreviewPlayingOnDrag = previewPlaying;
    if (previewPlaying) {
      onStopPreview();
    }
    const target = event.currentTarget as HTMLElement;
    target.setPointerCapture(event.pointerId);
    dragMode = mode;
    dragAnchorX = event.clientX;
    dragInitialStartMs = clipStartMs;
    dragInitialDurationMs = clipDurationMs;
    draftStartMs = clipStartMs;
    draftDurationMs = clipDurationMs;
  }

  function handlePointerMove(event: PointerEvent) {
    if (dragMode === null || !trackEl) {
      return;
    }
    const rect = trackEl.getBoundingClientRect();
    if (rect.width <= 0) {
      return;
    }

    if (dragMode === "move") {
      const initialMaxStart = Math.max(0, safeTotalMs - dragInitialDurationMs);
      const travelPx = Math.max(1, rect.width * (1 - visualWidthRatio));
      const deltaMs = ((event.clientX - dragAnchorX) / travelPx) * initialMaxStart;
      draftStartMs = Math.round(
        Math.min(initialMaxStart, Math.max(0, dragInitialStartMs + deltaMs))
      );
      draftDurationMs = dragInitialDurationMs;
      return;
    }

    const deltaMs = ((event.clientX - dragAnchorX) / rect.width) * safeTotalMs;

    if (dragMode === "right") {
      const maxAllowed = Math.min(maxClipMs, safeTotalMs - dragInitialStartMs);
      draftStartMs = dragInitialStartMs;
      draftDurationMs = Math.round(
        Math.min(maxAllowed, Math.max(minClipMs, dragInitialDurationMs + deltaMs))
      );
      return;
    }

    const initialEnd = dragInitialStartMs + dragInitialDurationMs;
    const minStart = Math.max(0, initialEnd - maxClipMs);
    const maxStart = Math.max(0, initialEnd - minClipMs);
    const nextStart = Math.round(
      Math.min(maxStart, Math.max(minStart, dragInitialStartMs + deltaMs))
    );
    draftStartMs = nextStart;
    draftDurationMs = Math.round(initialEnd - nextStart);
  }

  function finishDrag(event: PointerEvent) {
    if (dragMode === null) {
      return;
    }
    event.stopPropagation();
    const target = event.currentTarget as HTMLElement;
    if (target.hasPointerCapture(event.pointerId)) {
      target.releasePointerCapture(event.pointerId);
    }
    const nextStart = draftStartMs;
    const nextDuration = draftDurationMs;
    const shouldResumePreview = wasPreviewPlayingOnDrag;
    wasPreviewPlayingOnDrag = false;
    dragMode = null;
    if (nextStart !== clipStartMs || nextDuration !== clipDurationMs) {
      onCommitRange(nextStart, nextDuration);
    } else if (shouldResumePreview) {
      onTogglePreview();
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (disabled || loading) {
      return;
    }
    const step = event.shiftKey ? 2_000 : 500;
    const currentMaxStart = Math.max(0, safeTotalMs - clipDurationMs);
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      const nextStart = Math.max(0, clipStartMs - step);
      if (nextStart !== clipStartMs) {
        onCommitRange(nextStart, clipDurationMs);
      }
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      const nextStart = Math.min(currentMaxStart, clipStartMs + step);
      if (nextStart !== clipStartMs) {
        onCommitRange(nextStart, clipDurationMs);
      }
    }
  }
</script>

<div class="flex flex-col gap-1.5">
  <div class="flex items-center justify-between gap-3">
    <div class="flex min-w-0 items-center gap-2">
      <svg
        class="size-3.5 shrink-0 text-accent"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.9"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M9 18V5l12-2v13" />
        <circle cx="6" cy="18" r="3" />
        <circle cx="18" cy="16" r="3" />
      </svg>
      <span
        class="min-w-0 truncate text-[11px] leading-none font-medium text-fg"
        title={fileName}
      >
        {fileName}
      </span>
      <span class="shrink-0 font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
        {formatClipTime(activeStartMs)} - {formatClipTime(activeEndMs)} · {formatClipDuration(activeDurationMs)}
      </span>
    </div>

    <div class="flex shrink-0 items-center gap-2">
      <button
        type="button"
        class="inline-flex items-center gap-1 rounded-md px-1.5 py-1 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-40"
        disabled={disabled || loading}
        onclick={onTogglePreview}
      >
        {#if previewPlaying}
          <svg class="size-3" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <rect x="6" y="6" width="12" height="12" rx="2" />
          </svg>
          Stop
        {:else}
          <svg class="size-3" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M7.5 5.95a1.25 1.25 0 0 1 1.92-1.05l9.4 6.05a1.25 1.25 0 0 1 0 2.1l-9.4 6.05A1.25 1.25 0 0 1 7.5 18.05V5.95Z" />
          </svg>
          Preview
        {/if}
      </button>

      <button
        type="button"
        class="rounded-md px-1.5 py-1 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-40"
        disabled={disabled}
        onclick={onReplace}
      >
        Change
      </button>

      <button
        type="button"
        class="rounded-md px-1.5 py-1 text-[11px] leading-none font-medium text-fg-subtle transition-colors duration-150 hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-40"
        disabled={disabled}
        onclick={onRemove}
      >
        Remove
      </button>
    </div>
  </div>

  <div
    bind:this={trackEl}
    class={`relative h-10 w-full select-none overflow-hidden rounded-xl bg-dock touch-none ${
      disabled ? "opacity-50" : ""
    }`}
  >
    <div class="pointer-events-none flex h-full w-full items-center gap-[2px] px-2.5">
      {#each displayPeaks as peak, index (index)}
        <span
          class="flex-1 rounded-full bg-fg-subtle/30"
          style={`height: ${Math.round(peak * 74)}%`}
        ></span>
      {/each}
    </div>

    <div
      class="pointer-events-none absolute inset-0 flex h-full w-full items-center gap-[2px] px-2.5"
      style={`clip-path: inset(0 ${(1 - visualEndRatio) * 100}% 0 ${visualStartRatio * 100}%);`}
    >
      {#each displayPeaks as peak, index (index)}
        <span
          class="flex-1 rounded-full bg-fg"
          style={`height: ${Math.round(peak * 74)}%`}
        ></span>
      {/each}
    </div>

    {#if previewPlaying}
      <div
        class="pointer-events-none absolute inset-0 flex h-full w-full items-center gap-[2px] px-2.5"
        style={`clip-path: inset(0 ${(1 - (visualStartRatio + visualWidthRatio * previewProgress)) * 100}% 0 ${visualStartRatio * 100}%);`}
      >
        {#each displayPeaks as peak, index (index)}
          <span
            class="flex-1 rounded-full bg-accent"
            style={`height: ${Math.round(peak * 74)}%`}
          ></span>
        {/each}
      </div>
    {/if}

    <div
      role="slider"
      tabindex={disabled ? -1 : 0}
      aria-label="Custom alert audio clip range"
      aria-valuemin={0}
      aria-valuemax={maxStartMs}
      aria-valuenow={activeStartMs}
      aria-valuetext={`${formatClipTime(activeStartMs)} to ${formatClipTime(activeEndMs)}`}
      class="absolute inset-y-0 flex items-stretch overflow-hidden rounded-lg border-2 border-fg bg-fg/[0.06] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent"
      style={`left: ${visualStartRatio * 100}%; width: ${visualWidthRatio * 100}%;`}
      onkeydown={handleKeydown}
    >
      <div
        role="presentation"
        class="flex w-2 shrink-0 cursor-ew-resize items-center justify-center bg-fg"
        onpointerdown={(event) => beginDrag("left", event)}
        onpointermove={handlePointerMove}
        onpointerup={finishDrag}
        onpointercancel={finishDrag}
      >
        <span class="h-3.5 w-[1.5px] rounded-full bg-dock"></span>
      </div>

      <div
        role="presentation"
        class="relative min-w-0 flex-1 cursor-grab active:cursor-grabbing"
        onpointerdown={(event) => beginDrag("move", event)}
        onpointermove={handlePointerMove}
        onpointerup={finishDrag}
        onpointercancel={finishDrag}
      >
        {#if previewPlaying}
          <span
            class="pointer-events-none absolute inset-y-0.5 w-[1.5px] rounded-full bg-accent"
            style={`left: ${Math.min(100, Math.max(0, previewProgress * 100))}%`}
          ></span>
        {/if}
      </div>

      <div
        role="presentation"
        class="flex w-2 shrink-0 cursor-ew-resize items-center justify-center bg-fg"
        onpointerdown={(event) => beginDrag("right", event)}
        onpointermove={handlePointerMove}
        onpointerup={finishDrag}
        onpointercancel={finishDrag}
      >
        <span class="h-3.5 w-[1.5px] rounded-full bg-dock"></span>
      </div>
    </div>
  </div>
</div>
