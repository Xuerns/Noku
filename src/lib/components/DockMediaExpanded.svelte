<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import type { LyricLine, LyricsResponse } from "$lib/types/lyrics";
  import { formatMediaTime, type MediaState } from "$lib/types/media";

  interface Props {
    media: MediaState;
    currentPositionMs: number;
    progressPercent: number;
    lyrics: LyricsResponse;
    lyricsLoading: boolean;
    showLyrics: boolean;
    showMascot?: boolean;
    activeLyricIndex: number;
    onToggleLyrics: () => void;
    onTogglePlayPause: () => void;
    onNext: () => void;
    onPrevious: () => void;
    onSeekInput: (positionMs: number) => void;
    onSeekCommit: (positionMs: number) => void;
  }

  const LYRIC_ROW_HEIGHT = 20;

  let {
    media,
    currentPositionMs,
    progressPercent,
    lyrics,
    lyricsLoading,
    showLyrics,
    showMascot = true,
    activeLyricIndex,
    onToggleLyrics,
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

  let effectiveLyricIndex = $derived(
    activeLyricIndex >= 0 ? activeLyricIndex : 0
  );

  let lyricTrackOffsetY = $derived((1 - effectiveLyricIndex) * LYRIC_ROW_HEIGHT);

  function handleRangeInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onSeekInput(Number(target.value));
  }

  function handleRangeChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onSeekCommit(Number(target.value));
  }

  function seekToLyric(line: LyricLine) {
    if (seekDisabled) {
      return;
    }
    onSeekCommit(line.timeMs);
  }
</script>

<div class="flex h-full w-full items-center gap-5 px-6 py-3">
  <div
    class={`flex size-[126px] shrink-0 items-center justify-center transition-transform duration-300 ease-out ${
      media.active && media.isPlaying ? "scale-100" : "scale-[0.95]"
    }`}
  >
    {#if !media.active && showMascot}
      <img
        src={MASCOT.sleeping}
        alt="Noku sleeping while no media is playing"
        class="size-[112px] select-none object-contain"
        draggable="false"
      />
    {:else}
      <svg class="size-[126px] text-fg-subtle" viewBox="0 0 110 110" fill="none" aria-hidden="true">
        <defs>
          <clipPath id="noku-vinyl-clip">
            <circle cx="55" cy="55" r="54" />
          </clipPath>
        </defs>

        <g class="vinyl-disc" data-playing={media.active && media.isPlaying}>
          {#if media.active && media.thumbnail}
            <image
              href={media.thumbnail}
              x="1"
              y="1"
              width="108"
              height="108"
              preserveAspectRatio="xMidYMid slice"
              clip-path="url(#noku-vinyl-clip)"
              opacity={media.isPlaying ? "1" : "0.68"}
            />
            <circle cx="55" cy="55" r="41" stroke="currentColor" stroke-opacity="0.14" stroke-width="0.8" />
            <circle cx="55" cy="55" r="28" stroke="currentColor" stroke-opacity="0.14" stroke-width="0.8" />
          {:else}
            <circle cx="55" cy="55" r="53" fill="var(--dock-surface)" />
            <circle cx="55" cy="55" r="44" stroke="currentColor" stroke-width="1.1" opacity="0.38" />
            <circle cx="55" cy="55" r="32" stroke="currentColor" stroke-width="1" opacity="0.24" />
            <circle cx="55" cy="55" r="21" stroke="currentColor" stroke-width="1" opacity="0.18" />
            <line x1="55" y1="6" x2="55" y2="16" stroke="currentColor" stroke-width="1.2" opacity="0.32" />
          {/if}

          <circle cx="55" cy="55" r="11" fill="var(--dock-expanded-bg)" fill-opacity="0.72" />
          <circle cx="55" cy="55" r="4.5" fill="var(--dock-expanded-bg)" />
        </g>
      </svg>
    {/if}
  </div>

  <div class="flex h-[110px] min-w-0 flex-1 flex-col justify-between">
    {#if showLyrics}
      <div class="flex min-w-0 items-center justify-between gap-3">
        <p
          class="min-w-0 flex-1 truncate text-[12px] leading-none font-medium text-fg-muted"
          title={`${displayTitle}${media.active && media.artist ? ` · ${media.artist}` : ""}`}
        >
          {displayTitle}{media.active && media.artist ? ` · ${media.artist}` : ""}
        </p>

        <button
          type="button"
          aria-pressed={showLyrics}
          class="shrink-0 rounded-md bg-accent px-2 py-1 text-[10px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onToggleLyrics}
        >
          Lyrics
        </button>
      </div>

      <div class="relative flex h-[60px] min-w-0 flex-col justify-center overflow-hidden">
        {#if !media.active}
          <p class="text-[12px] text-fg-subtle">
            Play a track to see synced lyrics
          </p>
        {:else if lyricsLoading}
          <p class="font-mono text-[11px] text-fg-subtle">
            Loading lyrics...
          </p>
        {:else if lyrics.instrumental}
          <div class="flex items-center gap-2.5">
            {#if showMascot}
              <img
                src={MASCOT["blowing-bubble"]}
                alt="Noku blowing a bubble"
                class="size-10 shrink-0 select-none object-contain"
                draggable="false"
              />
            {/if}
            <p class="text-[13px] font-medium text-fg-muted">
              Instrumental track
            </p>
          </div>
        {:else if lyrics.synced}
          <div class="relative h-[60px] w-full overflow-hidden">
            <div
              class="lyric-track absolute inset-x-0 top-0"
              style={`transform: translateY(${lyricTrackOffsetY}px)`}
            >
              {#each lyrics.lines as line, idx (`${idx}-${line.timeMs}`)}
                {@const distance = Math.abs(idx - effectiveLyricIndex)}
                {@const isCurrent = idx === activeLyricIndex}
                <button
                  type="button"
                  class={`lyric-line block h-[20px] w-full truncate text-left leading-[20px] focus-visible:outline-none ${
                    isCurrent
                      ? "text-[14px] font-semibold tracking-[-0.01em] text-fg opacity-100"
                      : distance === 1
                        ? "text-[11px] font-normal text-fg-muted opacity-55 hover:not-disabled:opacity-90"
                        : "pointer-events-none text-[11px] text-fg-subtle opacity-0"
                  }`}
                  tabindex={distance <= 1 ? 0 : -1}
                  disabled={seekDisabled || distance > 1}
                  onclick={() => seekToLyric(line)}
                >
                  {line.text || "\u00A0"}
                </button>
              {/each}
            </div>
          </div>
        {:else if lyrics.plainLines.length > 0}
          <div class="plain-lyrics-scroll max-h-[60px] space-y-1 overflow-y-auto py-1 text-[12px] leading-snug text-fg-muted">
            {#each lyrics.plainLines as line, idx (idx)}
              <p>{line}</p>
            {/each}
          </div>
        {:else}
          <div class="flex items-center gap-2.5">
            {#if showMascot}
              <img
                src={MASCOT.confused}
                alt="Noku looking confused"
                class="size-10 shrink-0 select-none object-contain"
                draggable="false"
              />
            {/if}
            <p class="text-[12px] text-fg-subtle">
              No lyrics available for this track
            </p>
          </div>
        {/if}
      </div>

      <div class="flex items-center gap-3">
        <div class="flex shrink-0 items-center gap-1" role="group" aria-label="Playback controls">
          <button
            type="button"
            class="flex size-7 items-center justify-center rounded-md text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-30"
            aria-label="Previous track"
            disabled={!media.active || !media.canPrevious}
            onclick={onPrevious}
          >
            <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <rect x="5" y="6" width="2.4" height="12" rx="1.2" />
              <path d="M18.4 6.6a1.1 1.1 0 0 0-1.72-.9L9.4 10.9a1.35 1.35 0 0 0 0 2.2l7.28 5.2a1.1 1.1 0 0 0 1.72-.9V6.6Z" />
            </svg>
          </button>

          <button
            type="button"
            class={`flex size-7 items-center justify-center rounded-md transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none ${
              media.active
                ? "bg-accent text-accent-fg hover:not-disabled:bg-accent-hover"
                : "bg-surface text-fg-subtle"
            }`}
            aria-label={media.active && media.isPlaying ? "Pause" : "Play"}
            disabled={!media.active || !media.canPlayPause}
            onclick={onTogglePlayPause}
          >
            {#if media.active && media.isPlaying}
              <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <rect x="6.5" y="5" width="3.8" height="14" rx="1.4" />
                <rect x="13.7" y="5" width="3.8" height="14" rx="1.4" />
              </svg>
            {:else}
              <svg class="size-3.5 translate-x-[0.5px]" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <path d="M7.5 5.95a1.25 1.25 0 0 1 1.92-1.05l9.4 6.05a1.25 1.25 0 0 1 0 2.1l-9.4 6.05A1.25 1.25 0 0 1 7.5 18.05V5.95Z" />
              </svg>
            {/if}
          </button>

          <button
            type="button"
            class="flex size-7 items-center justify-center rounded-md text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-30"
            aria-label="Next track"
            disabled={!media.active || !media.canNext}
            onclick={onNext}
          >
            <svg class="size-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <rect x="16.6" y="6" width="2.4" height="12" rx="1.2" />
              <path d="M5.6 6.6a1.1 1.1 0 0 1 1.72-.9l7.28 5.2a1.35 1.35 0 0 1 0 2.2l-7.28 5.2a1.1 1.1 0 0 1-1.72-.9V6.6Z" />
            </svg>
          </button>
        </div>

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

        <span class="w-9 shrink-0 text-right font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
          {formatMediaTime(media.active ? currentPositionMs : 0)}
        </span>
      </div>
    {:else}
      <div class="flex min-w-0 items-start justify-between gap-4">
        <div class="min-w-0 flex-1 space-y-0.5">
          <h2
            class={`truncate text-[16px] leading-tight font-semibold tracking-[-0.015em] transition-colors duration-200 ${
              media.active && media.isPlaying ? "text-fg" : "text-fg-muted"
            }`}
            title={displayTitle}
          >
            {displayTitle}
          </h2>
          <p
            class={`truncate text-[12px] leading-snug transition-colors duration-200 ${
              media.active ? "text-fg-muted" : "text-fg-subtle"
            }`}
            title={displaySubtitle}
          >
            {displaySubtitle}
          </p>
        </div>

        <div class="flex shrink-0 items-center gap-2">
          <span class="text-[11px] font-medium tracking-wide text-fg-subtle">
            {sourceLabel}
          </span>
          <button
            type="button"
            aria-pressed={showLyrics}
            class="rounded-md border border-line bg-surface-subtle px-2 py-1 text-[10px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:border-line-strong hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
            onclick={onToggleLyrics}
          >
            Lyrics
          </button>
        </div>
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
          class="flex size-9 items-center justify-center rounded-lg text-fg-muted transition-all duration-150 ease-out hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-30"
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
              ? "bg-accent text-accent-fg hover:not-disabled:bg-accent-hover"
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
          class="flex size-9 items-center justify-center rounded-lg text-fg-muted transition-all duration-150 ease-out hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-30"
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
    {/if}
  </div>
</div>
