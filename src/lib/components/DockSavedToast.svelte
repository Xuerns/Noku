<script lang="ts">
  import type { SavedNotice } from "$lib/types/converter";

  interface Props {
    notice: SavedNotice;
    canReveal: boolean;
    onOpenFolder: () => void;
    onDismiss: () => void;
    onPause: () => void;
    onResume: () => void;
  }

  let {
    notice,
    canReveal,
    onOpenFolder,
    onDismiss,
    onPause,
    onResume,
  }: Props = $props();
</script>

<div
  role="status"
  aria-live="polite"
  class="pointer-events-auto absolute inset-x-5 bottom-3 z-30 flex items-center justify-between gap-3 rounded-xl border border-fg bg-dock px-3.5 py-2.5"
  onpointerenter={onPause}
  onpointerleave={onResume}
>
  <div class="flex min-w-0 items-center gap-2.5">
    <svg
      class="size-4 shrink-0 text-fg"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M20 6 9 17l-5-5" />
    </svg>

    <div class="min-w-0 space-y-0.5">
      <p class="truncate text-[12px] leading-tight font-semibold text-fg">
        {notice.title}
      </p>
      <p class="truncate font-mono text-[11px] leading-tight text-fg-muted">
        {notice.detail}
      </p>
    </div>
  </div>

  <div class="flex shrink-0 items-center gap-1.5">
    {#if canReveal && notice.primaryOutputPath}
      <button
        type="button"
        class="rounded-md bg-accent px-2.5 py-1.5 text-[11px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
        onclick={onOpenFolder}
      >
        Open Folder
      </button>
    {/if}

    <button
      type="button"
      class="flex size-6 items-center justify-center rounded-md text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
      aria-label="Dismiss saved notification"
      onclick={onDismiss}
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
        <path d="M18 6 6 18" />
        <path d="m6 6 12 12" />
      </svg>
    </button>
  </div>
</div>
