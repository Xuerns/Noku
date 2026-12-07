<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import { formatBytes } from "$lib/types/converter";
  import {
    CLIPBOARD_FILTERS,
    formatClipboardDetailMeta,
    formatClipboardMeta,
    formatRelativeAge,
    type ClipboardFilter,
    type ClipboardItemDetail,
    type ClipboardItemSummary,
  } from "$lib/types/clipboard";

  interface Props {
    items: ClipboardItemSummary[];
    filteredItems: ClipboardItemSummary[];
    selectedItem: ClipboardItemSummary | null;
    selectedDetail: ClipboardItemDetail | null;
    detailLoading: boolean;
    totalCount: number;
    capacity: number;
    paused: boolean;
    filter: ClipboardFilter;
    copiedItemId: number | null;
    copyAnnouncement: string;
    previewEnabled: boolean;
    scratchpadOpen: boolean;
    scratchpadText: string;
    scratchpadCopied: boolean;
    nowMs: number;
    errorMessage: string | null;
    showMascot?: boolean;
    onSelectFilter: (filter: ClipboardFilter) => void;
    onSelectItem: (id: number) => void;
    onCopyItem: (id: number) => void;
    onRemoveItem: (id: number) => void;
    onClearHistory: () => void;
    onTogglePaused: () => void;
    onOpenUrl: (id: number) => void;
    onTogglePreview: () => void;
    onToggleScratchpad: () => void;
    onScratchpadInput: (value: string) => void;
    onScratchpadFocusChange: (focused: boolean) => void;
    onCopyScratchpad: () => void;
    onClearScratchpad: () => void;
  }

  let {
    items,
    filteredItems,
    selectedItem,
    selectedDetail,
    detailLoading,
    totalCount,
    capacity,
    paused,
    filter,
    copiedItemId,
    copyAnnouncement,
    previewEnabled,
    scratchpadOpen,
    scratchpadText,
    scratchpadCopied,
    nowMs,
    errorMessage,
    showMascot = true,
    onSelectFilter,
    onSelectItem,
    onCopyItem,
    onRemoveItem,
    onClearHistory,
    onTogglePaused,
    onOpenUrl,
    onTogglePreview,
    onToggleScratchpad,
    onScratchpadInput,
    onScratchpadFocusChange,
    onCopyScratchpad,
    onClearScratchpad,
  }: Props = $props();

  let itemRefs: Record<number, HTMLButtonElement | null> = {};

  let hasItems = $derived(items.length > 0);
  let hasImageItems = $derived(items.some((item) => item.kind === "image"));
  let hasScratchpadText = $derived(scratchpadText.trim().length > 0);
  let showImagePreview = $derived(
    !scratchpadOpen &&
      previewEnabled &&
      selectedItem !== null &&
      selectedItem.kind === "image"
  );
  let showRightPane = $derived(scratchpadOpen || showImagePreview);
  let selectedAge = $derived(
    selectedItem ? formatRelativeAge(selectedItem.copiedAtMs, nowMs) : ""
  );
  let selectedImageSrc = $derived(
    showImagePreview && selectedItem
      ? selectedDetail && selectedDetail.id === selectedItem.id && selectedDetail.imageDataUrl
        ? selectedDetail.imageDataUrl
        : selectedItem.thumbnail
      : null
  );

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

  function handleItemKeydown(event: KeyboardEvent, index: number, id: number) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = filteredItems[index + 1];
      if (next) {
        onSelectItem(next.id);
        itemRefs[next.id]?.focus();
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev = filteredItems[index - 1];
      if (prev) {
        onSelectItem(prev.id);
        itemRefs[prev.id]?.focus();
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      onCopyItem(id);
    }
  }

  function formatImageHeadline(item: ClipboardItemSummary): string {
    if (item.imageWidth && item.imageHeight) {
      return `Image · ${item.imageWidth} × ${item.imageHeight}`;
    }
    return "Image";
  }

  function formatImageSubmeta(item: ClipboardItemSummary, age: string): string {
    const size = item.imageBytes ? formatBytes(item.imageBytes) : "";
    return size ? `${size} · ${age}` : age;
  }
</script>

<div class="flex h-full w-full flex-col gap-2.5 px-4 py-3">
  <span class="sr-only" role="status" aria-live="polite">{copyAnnouncement}</span>

  <div class="flex h-[26px] shrink-0 items-center justify-between gap-3">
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
            class={`rounded-[4px] px-2 py-0.5 text-[10.5px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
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

    <div class="flex shrink-0 items-center gap-1.5">
      <button
        type="button"
        aria-pressed={paused}
        class={`rounded-md border px-2 py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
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
          class="rounded-md px-2 py-1 text-[10.5px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onClearHistory}
        >
          Clear
        </button>
      {/if}

      {#if hasImageItems}
        <button
          type="button"
          aria-pressed={!scratchpadOpen && previewEnabled}
          class={`rounded-md border px-2 py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
            !scratchpadOpen && previewEnabled
              ? "border-line-strong bg-surface text-fg"
              : "border-line bg-dock text-fg-muted hover:border-line-strong hover:text-fg"
          }`}
          onclick={onTogglePreview}
        >
          Preview
        </button>
      {/if}

      <button
        type="button"
        aria-pressed={scratchpadOpen}
        class={`rounded-md border px-2 py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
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

  <div class="min-h-0 flex-1">
    {#if !hasItems && !scratchpadOpen}
      <div class="flex h-full w-full items-center justify-center gap-4 px-6">
        {#if showMascot}
          <img
            src={paused ? MASCOT["facing-away"] : MASCOT["peek-curious"]}
            alt={paused
              ? "Noku facing away while clipboard capture is paused"
              : "Noku peeking curiously"}
            class="size-[76px] shrink-0 select-none object-contain"
            draggable="false"
          />
        {/if}

        <div class={`min-w-0 ${showMascot ? "text-left" : "text-center"}`}>
          <p class="text-[13px] leading-tight font-semibold text-fg">
            {paused ? "Clipboard capture is paused" : "No copied items yet"}
          </p>
          <p class="mt-1 max-w-[340px] text-[11.5px] leading-snug text-fg-subtle">
            Copy text, URLs, or images to inspect previews and keep the last {capacity} items ready in memory.
          </p>
        </div>
      </div>
    {:else}
      <div
        class={`grid h-full min-h-0 ${
          showRightPane
            ? showImagePreview
              ? "grid-cols-[minmax(0,1fr)_364px] gap-3"
              : "grid-cols-[minmax(0,1fr)_336px] gap-3"
            : "grid-cols-1"
        }`}
      >
        <div class="min-h-0 min-w-0">
          {#if filteredItems.length === 0}
            <div class="flex h-full w-full flex-col items-center justify-center gap-2.5 px-5 text-center">
              {#if showMascot}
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
              {/if}

              <div class="min-w-0 space-y-0.5">
                <p class="text-[12px] leading-tight font-medium text-fg">
                  {#if !hasItems}
                    {paused ? "Clipboard capture is paused" : "No copied items yet"}
                  {:else}
                    No {filter} items in history
                  {/if}
                </p>
                <p class="text-[11px] leading-snug text-fg-subtle">
                  {#if !hasItems}
                    Copy text, URLs, or images to keep the last {capacity} in memory
                  {:else}
                    Switch filter back to All to see {totalCount} saved item{totalCount === 1 ? "" : "s"}
                  {/if}
                </p>
              </div>
            </div>
          {:else}
            <div class="dock-scroll flex h-full flex-col gap-1.5 overflow-y-auto pr-1">
              {#each filteredItems as item, idx (item.id)}
                {@const isSelected = selectedItem?.id === item.id}
                {@const isCopied = copiedItemId === item.id}
                {@const age = formatRelativeAge(item.copiedAtMs, nowMs)}
                {@const meta = formatClipboardMeta(item)}
                <div
                  data-selected={isSelected ? "" : undefined}
                  data-copied={isCopied ? "" : undefined}
                  class={`group/item flex min-w-0 items-center gap-2 rounded-xl border px-2.5 py-2 transition-colors duration-150 ${
                    isSelected
                      ? "border-line-strong bg-surface"
                      : "border-line bg-transparent hover:border-line-strong hover:bg-surface/65"
                  }`}
                >
                  <button
                    bind:this={itemRefs[item.id]}
                    type="button"
                    aria-pressed={isSelected}
                    class="flex min-h-[38px] min-w-0 flex-1 items-center gap-2.5 rounded-lg text-left transition-transform duration-150 active:scale-[0.99] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg"
                    onclick={() => onSelectItem(item.id)}
                    ondblclick={() => onCopyItem(item.id)}
                    onkeydown={(event) => handleItemKeydown(event, idx, item.id)}
                  >
                    {#if item.kind === "image"}
                      <div class="flex h-10 w-[72px] shrink-0 items-center justify-center overflow-hidden rounded-lg border border-line bg-dock-expanded p-0.5">
                        {#if item.thumbnail}
                          <img
                            src={item.thumbnail}
                            alt={item.preview}
                            class="max-h-full max-w-full object-contain"
                            draggable="false"
                          />
                        {:else}
                          <span class="font-mono text-[9.5px] uppercase text-fg-subtle">
                            IMG
                          </span>
                        {/if}
                      </div>

                      <div class="min-w-0 flex-1 space-y-1">
                        <p class="truncate text-[11.5px] leading-tight font-medium text-fg">
                          {formatImageHeadline(item)}
                        </p>
                        <p class="truncate font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
                          {formatImageSubmeta(item, age)}
                        </p>
                      </div>
                    {:else if item.kind === "url"}
                      <svg
                        class="mt-0.5 size-3.5 shrink-0 self-start text-fg-muted"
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

                      <div class="min-w-0 flex-1 space-y-1">
                        <p class="truncate font-mono text-[11px] leading-snug text-fg">
                          {item.preview}
                        </p>
                        <p class="truncate font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
                          {meta} · {age}
                        </p>
                      </div>
                    {:else}
                      <svg
                        class="mt-0.5 size-3.5 shrink-0 self-start text-fg-muted"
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

                      <div class="min-w-0 flex-1 space-y-1">
                        <p class="line-clamp-3 text-[11.5px] leading-snug break-words text-fg">
                          {item.preview}
                        </p>
                        <p class="truncate font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
                          {meta} · {age}
                        </p>
                      </div>
                    {/if}
                  </button>

                  <div
                    class={`flex shrink-0 items-center gap-0.5 transition-opacity duration-150 ${
                      isCopied || isSelected
                        ? "opacity-100"
                        : "opacity-0 group-hover/item:opacity-100 group-focus-within/item:opacity-100 [@media(hover:none)]:opacity-100"
                    }`}
                  >
                    <button
                      type="button"
                      data-copied={isCopied ? "" : undefined}
                      class={`inline-flex min-h-6 min-w-6 items-center justify-center gap-1 rounded-md px-2 font-mono text-[10px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                        isCopied
                          ? "bg-accent text-accent-fg"
                          : "bg-surface-hover text-fg-muted hover:bg-fg/15 hover:text-fg"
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
                        class="flex size-6 items-center justify-center rounded-md text-fg-subtle transition-colors duration-150 hover:bg-surface-hover hover:text-fg active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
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
                      class="flex size-6 items-center justify-center rounded-md text-fg-subtle transition-colors duration-150 hover:bg-surface-hover hover:text-fg active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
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

        {#if showRightPane}
          <aside
            aria-label={scratchpadOpen ? "Quick scratchpad" : "Image preview"}
            class={`flex min-h-0 flex-col overflow-hidden rounded-xl border border-line bg-surface-subtle ${
              scratchpadOpen ? "gap-2 p-3" : ""
            }`}
          >
            {#if scratchpadOpen}
              <div class="flex shrink-0 items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-2">
                  <span class="font-mono text-[10px] leading-none uppercase tracking-wider text-fg-subtle">
                    Scratchpad
                  </span>
                  {#if hasScratchpadText}
                    <span class="font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
                      {scratchpadText.length}ch
                    </span>
                  {/if}
                </div>

                <div class="flex items-center gap-1">
                  {#if hasScratchpadText}
                    <button
                      type="button"
                      class="rounded-md px-1.5 py-1 font-mono text-[10px] leading-none font-medium text-fg-subtle transition-colors duration-150 hover:bg-surface-hover hover:text-fg active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
                      onclick={onClearScratchpad}
                    >
                      Clear
                    </button>
                  {/if}
                  <button
                    type="button"
                    data-copied={scratchpadCopied ? "" : undefined}
                    class={`inline-flex min-h-6 min-w-6 items-center justify-center gap-1 rounded-md px-2 font-mono text-[10px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40 ${
                      scratchpadCopied
                        ? "bg-accent text-accent-fg"
                        : "bg-surface-hover text-fg-muted hover:not-disabled:bg-fg/15 hover:not-disabled:text-fg"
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
                </div>
              </div>

              <textarea
                aria-label="Quick scratchpad"
                placeholder="Park a note, command, or todo..."
                value={scratchpadText}
                spellcheck={false}
                class="dock-scroll min-h-0 w-full flex-1 resize-none select-text rounded-lg border border-line bg-dock px-2.5 py-2 font-mono text-[11.5px] leading-relaxed text-fg placeholder:text-fg-subtle transition-colors duration-150 focus:border-fg-subtle focus:bg-dock-expanded focus:outline-none"
                oninput={handleScratchpadInput}
                onfocus={() => onScratchpadFocusChange(true)}
                onblur={() => onScratchpadFocusChange(false)}
                onkeydown={handleScratchpadKeydown}
              ></textarea>
            {:else if selectedItem && selectedItem.kind === "image"}
              <div class="flex min-h-0 w-full flex-1 items-center justify-center overflow-hidden bg-dock">
                {#if selectedImageSrc}
                  <img
                    src={selectedImageSrc}
                    alt={selectedItem.preview}
                    class={`max-h-full max-w-full object-contain transition-opacity duration-150 ${
                      detailLoading ? "opacity-75" : "opacity-100"
                    }`}
                    draggable="false"
                  />
                {:else}
                  <span class="font-mono text-[11px] text-fg-subtle">
                    No preview
                  </span>
                {/if}
              </div>

              <div class="flex shrink-0 items-center justify-between gap-2 border-t border-line px-2.5 py-1.5 font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
                <span class="min-w-0 truncate">
                  {formatClipboardDetailMeta(selectedItem)}
                </span>
                <span class="shrink-0">{selectedAge}</span>
              </div>
            {/if}
          </aside>
        {/if}
      </div>
    {/if}
  </div>
</div>
