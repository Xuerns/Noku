<script lang="ts">
  import { formatMediaTime, type MediaState } from "$lib/types/media";

  interface Props {
    media: MediaState;
    currentPositionMs: number;
    progressPercent: number;
    onTogglePlayPause: () => void;
    onNext: () => void;
    onPrevious: () => void;
    onSeekInput: (positionMs: number) => void;
    onSeekCommit: (positionMs: number) => void;
  }

  let {
    media,
    currentPositionMs,
    progressPercent,
    onTogglePlayPause,
    onNext,
    onPrevious,
    onSeekInput,
    onSeekCommit,
  }: Props = $props();

  let seekMax = $derived(Math.max(media.durationMs, 1));
  let seekDisabled = $derived(!media.active || !media.canSeek || media.durationMs <= 0);
  let displayTitle = $derived(
    media.active ? media.title || "Untitled Track" : "Not Playing"
  );
  let displaySubtitle = $derived(
    media.active
      ? media.artist || media.album || media.sourceApp
      : "Play music from Spotify, YouTube, or any app"
  );
  let sourceLabel = $derived(
    media.active
      ? media.isPlaying
        ? media.sourceApp
        : `${media.sourceApp} · Paused`
      : "Standby"
  );
  let seekValueText = $derived(
    media.active
      ? `${formatMediaTime(currentPositionMs)} of ${formatMediaTime(media.durationMs)}`
      : "No active playback"
  );

  function handleRangeInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onSeekInput(Number(target.value));
  }

  function handleRangeChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onSeekCommit(Number(target.value));
  }
</script>

<div class="flex h-full w-full items-center gap-5 px-6 py-4">
  <div
    class={`size-[110px] shrink-0 overflow-hidden rounded-xl border border-line bg-surface transition-all duration-300 ease-out ${
      media.active && media.isPlaying ? "scale-100" : "scale-[0.96]"
    }`}
  >
    {#if media.active && media.thumbnail}
      <img
        src={media.thumbnail}
        alt={media.title ? `${media.title} cover art` : "Album cover art"}
        class="size-full object-cover transition-opacity duration-200"
        class:opacity-65={!media.isPlaying}
      />
    {:else}
      <div
        class="flex size-full items-center justify-center bg-surface transition-opacity duration-200"
        class:opacity-75={!media.active}
      >
        <svg class="size-14 text-fg-subtle" viewBox="0 0 64 64" fill="none" aria-hidden="true">
          <circle cx="32" cy="32" r="24" stroke="currentColor" stroke-width="1.5" opacity="0.55" />
          <circle cx="32" cy="32" r="18" stroke="currentColor" stroke-width="1" opacity="0.3" />
          <circle cx="32" cy="32" r="12" stroke="currentColor" stroke-width="1" opacity="0.22" />
          <circle cx="32" cy="32" r="6" fill="currentColor" fill-opacity="0.18" stroke="currentColor" stroke-width="1.5" opacity="0.8" />
          <circle cx="32" cy="32" r="2" fill="var(--dock-expanded-bg)" />
        </svg>
      </div>
    {/if}
  </div>

  <div class="flex h-[110px] min-w-0 flex-1 flex-col justify-between">
    <div class="flex items-start justify-between gap-4">
      <div class="min-w-0 space-y-0.5">
        <h2
          class={`truncate text-[16px] leading-tight font-semibold tracking-[-0.015em] transition-colors duration-200 ${
            media.active && media.isPlaying
              ? "text-fg"
              : media.active
                ? "text-fg-muted"
                : "text-fg-muted"
          }`}
        >
          {displayTitle}
        </h2>
        <p
          class={`truncate text-[12px] leading-snug transition-colors duration-200 ${
            media.active ? "text-fg-muted" : "text-fg-subtle"
          }`}
        >
          {displaySubtitle}
        </p>
      </div>

      <span class="shrink-0 pt-0.5 text-[11px] font-medium tracking-wide text-fg-subtle">
        {sourceLabel}
      </span>
    </div>

    <div class="flex items-center gap-3">
      <span class="w-9 shrink-0 font-mono text-[11px] leading-none tabular-nums text-fg-muted">
        {formatMediaTime(media.active ? currentPositionMs : 0)}
      </span>
      <input
        type="range"
        class="media-seek flex-1"
        min={0}
        max={seekMax}
        step={500}
        value={media.active ? currentPositionMs : 0}
        disabled={seekDisabled}
        aria-label="Seek track position"
        aria-valuetext={seekValueText}
        data-paused={media.active && !media.isPlaying}
        data-idle={!media.active}
        style={`--slider-progress: ${media.active ? progressPercent : 0}%`}
        oninput={handleRangeInput}
        onchange={handleRangeChange}
      />
      <span class="w-9 shrink-0 text-right font-mono text-[11px] leading-none tabular-nums text-fg-subtle">
        {formatMediaTime(media.active ? media.durationMs : 0)}
      </span>
    </div>

    <div class="flex items-center justify-center gap-3" role="group" aria-label="Playback controls">
      <button
        type="button"
        class="flex size-9 items-center justify-center rounded-lg text-fg-muted transition-all duration-150 ease-out hover:bg-surface-hover hover:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-30"
        aria-label="Previous track"
        disabled={!media.active || !media.canPrevious}
        onclick={onPrevious}
      >
        <svg class="size-[18px]" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <rect x="5" y="6" width="2.4" height="12" rx="1.2" />
          <path d="M18.4 6.6a1.1 1.1 0 0 0-1.72-.9L9.4 10.9a1.35 1.35 0 0 0 0 2.2l7.28 5.2a1.1 1.1 0 0 0 1.72-.9V6.6Z" />
        </svg>
      </button>

      <button
        type="button"
        class={`flex size-10 items-center justify-center rounded-xl transition-all duration-150 ease-out active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none ${
          media.active
            ? "bg-accent text-accent-fg hover:bg-accent-hover"
            : "bg-surface text-fg-subtle"
        }`}
        aria-label={media.active && media.isPlaying ? "Pause" : "Play"}
        disabled={!media.active || !media.canPlayPause}
        onclick={onTogglePlayPause}
      >
        {#if media.active && media.isPlaying}
          <svg class="size-[18px]" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <rect x="6.5" y="5" width="3.8" height="14" rx="1.4" />
            <rect x="13.7" y="5" width="3.8" height="14" rx="1.4" />
          </svg>
        {:else}
          <svg class="size-[18px] translate-x-[1px]" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M7.5 5.95a1.25 1.25 0 0 1 1.92-1.05l9.4 6.05a1.25 1.25 0 0 1 0 2.1l-9.4 6.05A1.25 1.25 0 0 1 7.5 18.05V5.95Z" />
          </svg>
        {/if}
      </button>

      <button
        type="button"
        class="flex size-9 items-center justify-center rounded-lg text-fg-muted transition-all duration-150 ease-out hover:bg-surface-hover hover:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-30"
        aria-label="Next track"
        disabled={!media.active || !media.canNext}
        onclick={onNext}
      >
        <svg class="size-[18px]" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <rect x="16.6" y="6" width="2.4" height="12" rx="1.2" />
          <path d="M5.6 6.6a1.1 1.1 0 0 1 1.72-.9l7.28 5.2a1.35 1.35 0 0 1 0 2.2l-7.28 5.2a1.1 1.1 0 0 1-1.72-.9V6.6Z" />
        </svg>
      </button>
    </div>
  </div>
</div>
