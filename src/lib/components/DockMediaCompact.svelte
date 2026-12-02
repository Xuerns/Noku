<script lang="ts">
  import { formatMediaTime, type MediaState } from "$lib/types/media";

  interface Props {
    media: MediaState;
    currentPositionMs: number;
    activeLyricLine?: string | null;
    onNaturalWidth?: (width: number) => void;
  }

  let { media, currentPositionMs, activeLyricLine = null, onNaturalWidth }: Props = $props();

  let mirrorEl = $state<HTMLDivElement | null>(null);

  let displayTitle = $derived(
    media.isPlaying && activeLyricLine
      ? activeLyricLine
      : media.title || media.artist
  );
  let formattedTime = $derived(
    media.durationMs > 0 ? formatMediaTime(currentPositionMs) : ""
  );
  let timeLength = $derived(formattedTime.length);

  $effect(() => {
    void displayTitle;
    void timeLength;
    void media.isPlaying;
    if (!mirrorEl || !onNaturalWidth) {
      return;
    }
    const width = mirrorEl.offsetWidth;
    if (width > 0) {
      onNaturalWidth(width);
    }
  });
</script>

<div class="relative flex h-full w-full items-center gap-2.5 px-4">
  <div class="size-5 shrink-0 overflow-hidden rounded-[5px] bg-surface">
    {#if media.thumbnail}
      <img
        src={media.thumbnail}
        alt=""
        class="size-full object-cover transition-opacity duration-200"
        class:opacity-55={!media.isPlaying}
      />
    {:else}
      <div
        class="flex size-full items-center justify-center text-fg-muted transition-opacity duration-200"
        class:opacity-55={!media.isPlaying}
      >
        <svg class="size-3" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6Z" />
        </svg>
      </div>
    {/if}
  </div>

  <p
    class={`min-w-0 flex-1 truncate text-[12px] leading-none font-medium tracking-[-0.01em] transition-colors duration-200 ${
      media.isPlaying ? "text-fg" : "text-fg-muted"
    }`}
  >
    {displayTitle}
  </p>

  <div class="flex shrink-0 items-center gap-2">
    {#if media.durationMs > 0}
      <span class="font-mono text-[11px] leading-none tabular-nums text-fg-muted">
        {formattedTime}
      </span>
    {/if}

    {#if media.isPlaying}
      <svg
        class="size-3.5 text-fg"
        viewBox="0 0 16 16"
        fill="currentColor"
        aria-label="Playing"
      >
        <rect class="eq-bar eq-bar-1" x="2" y="2" width="2.2" height="12" rx="1.1" />
        <rect class="eq-bar eq-bar-2" x="6.9" y="2" width="2.2" height="12" rx="1.1" />
        <rect class="eq-bar eq-bar-3" x="11.8" y="2" width="2.2" height="12" rx="1.1" />
      </svg>
    {:else}
      <svg
        class="size-3 text-fg-subtle"
        viewBox="0 0 16 16"
        fill="currentColor"
        aria-label="Paused"
      >
        <rect x="3.5" y="2.5" width="3" height="11" rx="1.2" />
        <rect x="9.5" y="2.5" width="3" height="11" rx="1.2" />
      </svg>
    {/if}
  </div>

  <div
    bind:this={mirrorEl}
    aria-hidden="true"
    class="pointer-events-none invisible absolute top-0 left-0 inline-flex h-8 w-max items-center gap-2.5 px-4 whitespace-nowrap"
  >
    <span class="size-5 shrink-0"></span>
    <span class="text-[12px] leading-none font-medium tracking-[-0.01em]">
      {displayTitle}
    </span>
    <span class="inline-flex shrink-0 items-center gap-2">
      {#if media.durationMs > 0}
        <span class="font-mono text-[11px] leading-none tabular-nums">
          {formattedTime}
        </span>
      {/if}
      <span class="size-3.5 shrink-0"></span>
    </span>
  </div>
</div>
