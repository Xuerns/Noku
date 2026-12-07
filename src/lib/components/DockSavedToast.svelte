<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import type { SavedNotice } from "$lib/types/converter";

  interface Props {
    notice: SavedNotice;
    canReveal: boolean;
    showMascot?: boolean;
    onCopyImage: () => Promise<boolean>;
    onOpenFolder: () => void;
    onDismiss: () => void;
    onPause: () => void;
    onResume: () => void;
  }

  let {
    notice,
    canReveal,
    showMascot = true,
    onCopyImage,
    onOpenFolder,
    onDismiss,
    onPause,
    onResume,
  }: Props = $props();

  let copied = $state(false);
  let copyResetTimer: number | undefined;

  async function handleCopy() {
    const ok = await onCopyImage();
    if (!ok) {
      return;
    }
    copied = true;
    if (copyResetTimer !== undefined) {
      window.clearTimeout(copyResetTimer);
    }
    copyResetTimer = window.setTimeout(() => {
      copied = false;
      copyResetTimer = undefined;
    }, 1500);
  }
</script>

<div
  role="status"
  aria-live="polite"
  class="dock-toast pointer-events-auto absolute top-[calc(100%+8px)] left-1/2 z-30 flex w-[560px] -translate-x-1/2 items-center justify-between gap-3 overflow-hidden rounded-xl border border-line-strong bg-dock px-3.5 py-2.5 text-fg"
  style={`--toast-duration: ${notice.durationMs}ms`}
  onpointerenter={onPause}
  onpointerleave={onResume}
>
  <div class="flex min-w-0 items-center gap-2.5">
    {#if showMascot}
      <img
        src={MASCOT["sparkling-joy"]}
        alt="Noku celebrating saved images"
        class="size-8 shrink-0 select-none object-contain"
        draggable="false"
      />
    {/if}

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
    {#if notice.primaryOutputPath}
      <button
        type="button"
        class="rounded-md border border-line bg-surface-subtle px-2.5 py-1.5 text-[11px] leading-none font-medium text-fg transition-colors duration-150 hover:border-line-strong hover:bg-surface focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
        onclick={handleCopy}
      >
        {copied ? "Copied" : "Copy"}
      </button>
    {/if}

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

  {#key notice.id}
    <div
      class="toast-timer-bar pointer-events-none absolute inset-x-0 bottom-0 h-[2px] bg-accent"
      aria-hidden="true"
    ></div>
  {/key}
</div>
