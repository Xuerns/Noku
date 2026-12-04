<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import {
    CLIPBOARD_FILTERS,
    formatClipboardMeta,
    formatRelativeAge,
    type ClipboardFilter,
    type ClipboardItemSummary,
  } from "$lib/types/clipboard";

  interface Props {
    items: ClipboardItemSummary[];
    filteredItems: ClipboardItemSummary[];
    totalCount: number;
    capacity: number;
    paused: boolean;
    filter: ClipboardFilter;
    copiedItemId: number | null;
    copyAnnouncement: string;
    scratchpadOpen: boolean;
    scratchpadText: string;
    scratchpadCopied: boolean;
    nowMs: number;
    errorMessage: string | null;
    onSelectFilter: (filter: ClipboardFilter) => void;
    onCopyItem: (id: number) => void;
    onRemoveItem: (id: number) => void;
    onClearHistory: () => void;
    onTogglePaused: () => void;
    onOpenUrl: (id: number) => void;
    onToggleScratchpad: () => void;
    onScratchpadInput: (value: string) => void;
    onScratchpadFocusChange: (focused: boolean) => void;
    onCopyScratchpad: () => void;
    onClearScratchpad: () => void;
  }

  let {
    items,
    filteredItems,
    totalCount,
    capacity,
    paused,
    filter,
    copiedItemId,
    copyAnnouncement,
    scratchpadOpen,
    scratchpadText,
    scratchpadCopied,
    nowMs,
    errorMessage,
    onSelectFilter,
    onCopyItem,
    onRemoveItem,
    onClearHistory,
    onTogglePaused,
    onOpenUrl,
    onToggleScratchpad,
    onScratchpadInput,
    onScratchpadFocusChange,
    onCopyScratchpad,
    onClearScratchpad,
  }: Props = $props();

  let hasItems = $derived(items.length > 0);
  let hasScratchpadText = $derived(scratchpadText.trim().length > 0);

  function handleScratchpadInput(event: Event) {
    const target = event.currentTarget as HTMLTextAreaElement;
    onScratchpadInput(target.value);
  }

  function handleScratchpadKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      (event.currentTarget as HTMLTextAreaElement).blur();
    }
  }
</script>

<div class="flex h-full w-full flex-col gap-2 px-5 py-2.5">
  <span class="sr-only" role="status" aria-live="polite">{copyAnnouncement}</span>
  <div class="flex h-[24px] shrink-0 items-center justify-between gap-3">
    <div class="flex min-w-0 items-center gap-2">
      <div
        role="radiogroup"
        aria-label="Clipboard filter"
        class="flex shrink-0 items-center gap-0.5 rounded-md border border-line bg-dock p-0.5"
      >
        {#each CLIPBOARD_FILTERS as option (option.id)}
          {@const selected = filter === option.id}
          <button
            type="button"
            role="radio"
            aria-checked={selected}
            class={`rounded-[4px] px-2 py-0.5 text-[10.5px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
              selected
                ? "bg-surface text-fg"
                : "text-fg-subtle hover:text-fg"
            }`}
            onclick={() => onSelectFilter(option.id)}
          >
            {option.label}
          </button>
        {/each}
      </div>

      <span class="font-mono text-[10.5px] leading-none tabular-nums text-fg-subtle">
        {totalCount}/{capacity}
      </span>

      {#if errorMessage}
        <span class="truncate text-[10.5px] leading-none text-fg-muted">
          {errorMessage}
        </span>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-1">
      <button
        type="button"
        aria-pressed={paused}
        class={`rounded-md border px-2 py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
          paused
            ? "border-accent bg-accent text-accent-fg"
            : "border-line bg-dock text-fg-muted hover:border-line-strong hover:text-fg"
        }`}
        onclick={onTogglePaused}
      >
        {paused ? "Paused" : "Pause"}
      </button>

      {#if hasItems}
        <button
          type="button"
          class="rounded-md px-2 py-1 text-[10.5px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onClearHistory}
        >
          Clear
        </button>
      {/if}

      <button
        type="button"
        aria-pressed={scratchpadOpen}
        class={`rounded-md border px-2 py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
          scratchpadOpen
            ? "border-line-strong bg-surface text-fg"
            : "border-line bg-dock text-fg-muted hover:border-line-strong hover:text-fg"
        }`}
        onclick={onToggleScratchpad}
      >
        Scratchpad
      </button>
    </div>
  </div>

  <div
    class={`grid min-h-0 flex-1 ${
      scratchpadOpen ? "grid-cols-[minmax(0,1fr)_232px] gap-3" : "grid-cols-1"
    }`}
  >
    <div class="min-h-0 min-w-0">
      {#if filteredItems.length === 0}
        <div class="flex h-full w-full items-center justify-center gap-4 px-4">
          <img
            src={!hasItems
              ? paused
                ? MASCOT["facing-away"]
                : MASCOT["peek-curious"]
              : MASCOT.confused}
            alt={!hasItems
              ? paused
                ? "Noku facing away while clipboard capture is paused"
                : "Noku peeking curiously"
              : "Noku looking confused"}
            class="size-[64px] shrink-0 select-none object-contain"
            draggable="false"
          />

          <div class="min-w-0 text-left">
            <p class="text-[12px] leading-tight font-medium text-fg-muted">
              {#if !hasItems}
                {paused ? "Clipboard capture is paused" : "No copied items yet"}
              {:else}
                No {filter} items in history
              {/if}
            </p>
            <p class="mt-1 text-[11px] leading-snug text-fg-subtle">
              {#if !hasItems}
                Copy text, URLs, or images to keep the last {capacity} in memory
              {:else}
                Switch filter back to All to see {totalCount} saved item{totalCount === 1 ? "" : "s"}
              {/if}
            </p>
          </div>
        </div>
      {:else}
        <div
          class={`dock-scroll h-full overflow-y-auto pr-1 ${
            scratchpadOpen
              ? "flex flex-col gap-1"
              : "grid grid-cols-2 content-start gap-1.5"
          }`}
        >
          {#each filteredItems as item (item.id)}
            {@const isCopied = copiedItemId === item.id}
            {@const age = formatRelativeAge(item.copiedAtMs, nowMs)}
            {@const meta = formatClipboardMeta(item)}
            <div
              data-copied={isCopied ? "" : undefined}
              class={`group/item flex h-[30px] min-w-0 items-center gap-0.5 rounded-lg border transition-colors duration-150 ${
                isCopied
                  ? "border-line-strong bg-surface"
                  : "border-line bg-surface-subtle hover:border-line-strong hover:bg-surface"
              }`}
            >
              <button
                type="button"
                class="flex h-full min-w-0 flex-1 items-center gap-2 px-2 text-left focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-fg"
                title={item.kind === "image" ? `Copy ${item.preview}` : item.preview}
                onclick={() => onCopyItem(item.id)}
              >
                {#if item.kind === "image" && item.thumbnail}
                  <img
                    src={item.thumbnail}
                    alt={item.preview}
                    class="size-5 shrink-0 rounded-[4px] border border-line object-cover"
                  />
                {:else if item.kind === "url"}
                  <svg
                    class="size-3.5 shrink-0 text-fg-muted"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                  >
                    <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
                    <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
                  </svg>
                {:else}
                  <svg
                    class="size-3.5 shrink-0 text-fg-muted"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                  >
                    <path d="M4 7h16" />
                    <path d="M4 12h12" />
                    <path d="M4 17h8" />
                  </svg>
                {/if}

                <span
                  class={`min-w-0 flex-1 truncate text-[11.5px] leading-none text-fg ${
                    item.kind === "url" ? "font-mono text-[11px]" : ""
                  }`}
                >
                  {item.preview}
                </span>

                {#if !isCopied}
                  <span class="shrink-0 font-mono text-[10px] leading-none tabular-nums text-fg-subtle group-hover/item:hidden group-focus-within/item:hidden">
                    {meta} · {age}
                  </span>
                {/if}
              </button>

              <div
                class={`shrink-0 items-center gap-0.5 pr-1 ${
                  isCopied
                    ? "flex"
                    : "hidden group-hover/item:flex group-focus-within/item:flex"
                }`}
              >
                <button
                  type="button"
                  data-copied={isCopied ? "" : undefined}
                  class={`inline-flex min-h-6 min-w-6 items-center justify-center gap-1 rounded-[4px] px-1.5 font-mono text-[10px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                    isCopied
                      ? "bg-accent text-accent-fg"
                      : "text-fg-muted hover:bg-surface-hover hover:text-fg"
                  }`}
                  title={isCopied ? "Copied to clipboard" : "Copy to clipboard"}
                  onclick={() => onCopyItem(item.id)}
                >
                  {#if isCopied}
                    <svg
                      class="size-2.5 shrink-0"
                      viewBox="0 0 24 24"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2.6"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      aria-hidden="true"
                    >
                      <path d="M20 6 9 17l-5-5" />
                    </svg>
                    <span>Copied</span>
                  {:else}
                    <span>Copy</span>
                  {/if}
                </button>

                {#if item.kind === "url"}
                  <button
                    type="button"
                    class={`size-5 items-center justify-center rounded-[4px] text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                      isCopied
                        ? "hidden group-hover/item:flex group-focus-within/item:flex"
                        : "flex"
                    }`}
                    aria-label="Open URL in browser"
                    title="Open URL"
                    onclick={() => onOpenUrl(item.id)}
                  >
                    <svg
                      class="size-3"
                      viewBox="0 0 24 24"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      aria-hidden="true"
                    >
                      <path d="M15 3h6v6" />
                      <path d="M10 14 21 3" />
                      <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
                    </svg>
                  </button>
                {/if}

                <button
                  type="button"
                  class={`size-5 items-center justify-center rounded-[4px] text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                    isCopied
                      ? "hidden group-hover/item:flex group-focus-within/item:flex"
                      : "flex"
                  }`}
                  aria-label="Remove clipboard item"
                  title="Remove"
                  onclick={() => onRemoveItem(item.id)}
                >
                  <svg
                    class="size-3"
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
          {/each}
        </div>
      {/if}
    </div>

    {#if scratchpadOpen}
      <div class="flex min-h-0 flex-col border-l border-line pl-3">
        <div class="mb-1 flex shrink-0 items-center justify-between gap-2">
          <span class="font-mono text-[10px] leading-none uppercase tracking-wider text-fg-subtle">
            Scratchpad
          </span>

          <div class="flex items-center gap-1">
            <button
              type="button"
              data-copied={scratchpadCopied ? "" : undefined}
              class={`inline-flex items-center gap-1 rounded-[4px] px-1.5 py-0.5 font-mono text-[10px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40 ${
                scratchpadCopied
                  ? "bg-accent text-accent-fg"
                  : "text-fg-muted hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg"
              }`}
              disabled={!hasScratchpadText}
              onclick={onCopyScratchpad}
            >
              {#if scratchpadCopied}
                <svg
                  class="size-2.5 shrink-0"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2.6"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                >
                  <path d="M20 6 9 17l-5-5" />
                </svg>
                <span>Copied</span>
              {:else}
                <span>Copy</span>
              {/if}
            </button>
            {#if hasScratchpadText}
              <button
                type="button"
                class="rounded-[4px] px-1.5 py-0.5 font-mono text-[10px] leading-none font-medium text-fg-subtle transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
                onclick={onClearScratchpad}
              >
                Clear
              </button>
            {/if}
          </div>
        </div>

        <textarea
          aria-label="Quick scratchpad"
          placeholder="Park a note, command, or todo..."
          value={scratchpadText}
          spellcheck={false}
          class="dock-scroll min-h-0 w-full flex-1 resize-none select-text rounded-lg border border-line bg-surface-subtle px-2.5 py-1.5 font-mono text-[11px] leading-snug text-fg placeholder:text-fg-subtle focus:border-line-strong focus:outline-none"
          oninput={handleScratchpadInput}
          onfocus={() => onScratchpadFocusChange(true)}
          onblur={() => onScratchpadFocusChange(false)}
          onkeydown={handleScratchpadKeydown}
        ></textarea>
      </div>
    {/if}
  </div>
</div>
