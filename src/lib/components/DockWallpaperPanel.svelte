<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import {
    formatWallpaperDimensions,
    formatWallpaperSize,
    getDisplayStem,
    WALLPAPER_FIT_MODES,
    WALLPAPER_SORTS,
    type WallpaperFitMode,
    type WallpaperItem,
    type WallpaperSort,
  } from "$lib/types/wallpaper";

  interface Props {
    isTauriRuntime: boolean;
    directory: string | null;
    directoryName: string | null;
    items: WallpaperItem[];
    totalItems: number;
    page: number;
    pageSize: number;
    totalPages: number;
    sort: WallpaperSort;
    activePath: string | null;
    fitMode: WallpaperFitMode;
    selectedItem: WallpaperItem | null;
    previewUrl: string | null;
    previewLoading: boolean;
    loading: boolean;
    applyingPath: string | null;
    errorMessage: string | null;
    statusMessage: string | null;
    showMascot?: boolean;
    onPickDirectory: () => void;
    onOpenDirectory: () => void;
    onRefresh: () => void;
    onSelectSort: (sort: WallpaperSort) => void;
    onGoToPage: (page: number) => void;
    onSelectItem: (item: WallpaperItem) => void;
    onSelectFitMode: (mode: WallpaperFitMode) => void;
    onApplyWallpaper: (item: WallpaperItem) => void;
  }

  let {
    isTauriRuntime,
    directory,
    directoryName,
    items,
    totalItems,
    page,
    pageSize,
    totalPages,
    sort,
    activePath,
    fitMode,
    selectedItem,
    previewUrl,
    previewLoading,
    loading,
    applyingPath,
    errorMessage,
    statusMessage,
    showMascot = true,
    onPickDirectory,
    onOpenDirectory,
    onRefresh,
    onSelectSort,
    onGoToPage,
    onSelectItem,
    onSelectFitMode,
    onApplyWallpaper,
  }: Props = $props();

  let hasDirectory = $derived(Boolean(directory));
  let hasItems = $derived(items.length > 0);
  let rangeStart = $derived(totalItems === 0 ? 0 : (page - 1) * pageSize + 1);
  let rangeEnd = $derived(Math.min(totalItems, rangeStart + items.length - 1));
  let selectedIsActive = $derived(
    Boolean(selectedItem && activePath && selectedItem.path === activePath)
  );
  let isApplyingSelected = $derived(
    Boolean(selectedItem && applyingPath === selectedItem.path)
  );

  let previewFitClass = $derived.by(() => {
    if (fitMode === "fit") {
      return "object-contain";
    }
    if (fitMode === "stretch") {
      return "object-fill";
    }
    if (fitMode === "center") {
      return "object-scale-down";
    }
    return "object-cover";
  });

  let visiblePages = $derived.by(() => {
    const pages: (number | "ellipsis")[] = [];
    if (totalPages <= 5) {
      for (let i = 1; i <= totalPages; i += 1) {
        pages.push(i);
      }
      return pages;
    }
    pages.push(1);
    const start = Math.max(2, page - 1);
    const end = Math.min(totalPages - 1, page + 1);
    if (start > 2) {
      pages.push("ellipsis");
    }
    for (let i = start; i <= end; i += 1) {
      pages.push(i);
    }
    if (end < totalPages - 1) {
      pages.push("ellipsis");
    }
    pages.push(totalPages);
    return pages;
  });

  function handleGalleryKeydown(event: KeyboardEvent) {
    if (!hasItems) {
      return;
    }
    if (event.key === "PageDown" && page < totalPages) {
      event.preventDefault();
      onGoToPage(page + 1);
    } else if (event.key === "PageUp" && page > 1) {
      event.preventDefault();
      onGoToPage(page - 1);
    }
  }
</script>

<div class="flex h-full w-full flex-col gap-2.5 px-4 py-3">
  <div class="flex h-[28px] shrink-0 items-center justify-between gap-3">
    <div class="flex min-w-0 items-center gap-1.5">
      {#if hasDirectory}
        <button
          type="button"
          class="flex h-[28px] max-w-[260px] items-center gap-1.5 rounded-lg border border-line bg-surface-subtle px-2.5 text-[11px] font-medium text-fg transition-colors duration-150 hover:border-line-strong hover:bg-surface active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default"
          title={directory ?? undefined}
          disabled={!isTauriRuntime}
          onclick={onOpenDirectory}
        >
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
            <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
          </svg>
          <span class="truncate">{directoryName}</span>
          <span class="shrink-0 font-mono text-[10.5px] tabular-nums text-fg-subtle">
            {totalItems}
          </span>
        </button>

        <button
          type="button"
          class="h-[28px] shrink-0 rounded-lg border border-line bg-dock px-2.5 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:border-line-strong hover:text-fg active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onPickDirectory}
        >
          Change
        </button>

        <button
          type="button"
          class="flex size-[28px] shrink-0 items-center justify-center rounded-lg border border-line bg-dock text-fg-muted transition-colors duration-150 hover:border-line-strong hover:text-fg active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:opacity-45"
          aria-label="Refresh wallpapers"
          disabled={loading}
          onclick={onRefresh}
        >
          <svg
            class="size-3.5"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M21 12a9 9 0 1 1-2.64-6.36" />
            <path d="M21 3v6h-6" />
          </svg>
        </button>
      {:else}
        <span class="text-[11.5px] font-medium text-fg-muted">
          Wallpaper Library
        </span>
      {/if}

      {#if errorMessage}
        <div class="flex min-w-0 items-center gap-1.5" role="status">
          {#if showMascot}
            <img
              src={MASCOT.angry}
              alt="Noku annoyed by wallpaper error"
              class="size-6 shrink-0 select-none object-contain"
              draggable="false"
            />
          {/if}
          <span class="truncate text-[11px] text-fg-muted">
            {errorMessage}
          </span>
        </div>
      {:else if statusMessage}
        <span class="truncate font-mono text-[10.5px] text-fg-muted" role="status">
          {statusMessage}
        </span>
      {/if}
    </div>

    {#if hasDirectory}
      <div
        role="radiogroup"
        aria-label="Sort wallpapers"
        class="flex shrink-0 items-center gap-0.5 rounded-lg border border-line bg-dock p-0.5"
      >
        {#each WALLPAPER_SORTS as option (option.id)}
          {@const selected = sort === option.id}
          <button
            type="button"
            role="radio"
            aria-checked={selected}
            class={`rounded-md px-2 py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
              selected
                ? "bg-surface text-fg"
                : "text-fg-subtle hover:text-fg"
            }`}
            onclick={() => onSelectSort(option.id)}
          >
            {option.label}
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <div class="min-h-0 flex-1">
    {#if !hasDirectory}
      <div class="flex h-full flex-col items-center justify-center gap-3 px-6 text-center">
        {#if showMascot}
          <img
            src={MASCOT["peek-wall"]}
            alt="Noku peeking from behind a wall"
            class="size-[92px] select-none object-contain"
            draggable="false"
          />
        {/if}

        <div class="space-y-1">
          <h2 class="text-[14px] leading-tight font-semibold tracking-[-0.01em] text-fg">
            Choose a wallpaper folder
          </h2>
          <p class="max-w-[380px] text-[11.5px] leading-snug text-fg-muted">
            Point Noku to a single folder of desktop wallpapers to browse thumbnails, preview fit modes, and apply instantly.
          </p>
        </div>

        <button
          type="button"
          class="rounded-lg bg-accent px-3.5 py-2 text-[11.5px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg"
          onclick={onPickDirectory}
        >
          Choose Folder
        </button>
      </div>
    {:else if !hasItems && !loading}
      <div class="flex h-full flex-col items-center justify-center gap-3 px-6 text-center">
        {#if showMascot}
          <img
            src={MASCOT.confused}
            alt="Noku looking confused"
            class="size-[84px] select-none object-contain"
            draggable="false"
          />
        {/if}

        <div class="space-y-1">
          <h2 class="text-[13.5px] leading-tight font-semibold text-fg">
            No wallpapers found in {directoryName}
          </h2>
          <p class="text-[11px] leading-snug text-fg-muted">
            Supported formats: JPG, PNG, WebP, BMP, AVIF, QOI, and TIFF
          </p>
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            class="rounded-lg bg-accent px-3 py-1.5 text-[11px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
            onclick={onPickDirectory}
          >
            Change Folder
          </button>
          <button
            type="button"
            class="rounded-lg border border-line bg-dock px-3 py-1.5 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:border-line-strong hover:text-fg active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
            onclick={onRefresh}
          >
            Refresh
          </button>
        </div>
      </div>
    {:else}
      <div class="grid h-full min-h-0 grid-cols-[minmax(0,1fr)_256px] gap-3">
        <div class="flex min-h-0 flex-col justify-between gap-2">
          <div class="grid min-h-0 flex-1 grid-cols-3 grid-rows-2 gap-2">
            {#each items as item (item.path)}
              {@const isSelected = selectedItem?.path === item.path}
              {@const isActive = activePath === item.path}
              <button
                type="button"
                aria-pressed={isSelected}
                class={`flex min-h-0 flex-col overflow-hidden rounded-xl border text-left transition-colors duration-150 active:scale-[0.985] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                  isSelected
                    ? "border-fg bg-surface"
                    : "border-line bg-surface-subtle hover:border-line-strong"
                }`}
                onclick={() => onSelectItem(item)}
                ondblclick={() => onApplyWallpaper(item)}
                onkeydown={handleGalleryKeydown}
              >
                <div class="relative min-h-0 w-full flex-1 overflow-hidden bg-dock">
                  {#if item.thumbnail}
                    <img
                      src={item.thumbnail}
                      alt={item.fileName}
                      width="320"
                      height="180"
                      class="size-full object-cover"
                    />
                  {:else}
                    <div class="flex size-full items-center justify-center font-mono text-[10px] uppercase text-fg-subtle">
                      {item.format}
                    </div>
                  {/if}

                  {#if isActive}
                    <span class="pointer-events-none absolute top-1.5 right-1.5 rounded-md bg-accent px-1.5 py-0.5 text-[9.5px] leading-none font-semibold text-accent-fg">
                      Active
                    </span>
                  {/if}
                </div>

                <div
                  class={`flex h-[22px] shrink-0 items-center justify-between gap-1.5 border-t px-2 transition-colors duration-150 ${
                    isSelected
                      ? "border-fg bg-accent text-accent-fg"
                      : "border-line bg-dock text-fg-muted"
                  }`}
                >
                  <span class="min-w-0 flex-1 truncate text-[10.5px] leading-none font-medium">
                    {getDisplayStem(item.fileName)}
                  </span>
                  <span class="shrink-0 font-mono text-[9.5px] leading-none uppercase opacity-75">
                    {item.format}
                  </span>
                </div>
              </button>
            {/each}
          </div>

          <nav
            aria-label="Wallpaper pages"
            class="flex h-[26px] shrink-0 items-center justify-between gap-2"
          >
            <span class="font-mono text-[10.5px] leading-none tabular-nums text-fg-subtle">
              {#if loading}
                Loading...
              {:else}
                {rangeStart}-{rangeEnd} of {totalItems}
              {/if}
            </span>

            <div class="flex items-center gap-1">
              <button
                type="button"
                class="flex h-[24px] items-center gap-1 rounded-md border border-line bg-dock px-2 text-[10.5px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:not-disabled:border-line-strong hover:not-disabled:text-fg active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-35"
                disabled={page <= 1 || loading}
                onclick={() => onGoToPage(page - 1)}
              >
                Prev
              </button>

              {#each visiblePages as entry, idx (`${entry}-${idx}`)}
                {#if entry === "ellipsis"}
                  <span class="px-1 font-mono text-[10.5px] text-fg-subtle" aria-hidden="true">
                    ...
                  </span>
                {:else}
                  <button
                    type="button"
                    aria-current={entry === page ? "page" : undefined}
                    class={`flex h-[24px] min-w-[24px] items-center justify-center rounded-md px-1.5 font-mono text-[10.5px] leading-none tabular-nums font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                      entry === page
                        ? "bg-accent text-accent-fg"
                        : "border border-line bg-dock text-fg-muted hover:border-line-strong hover:text-fg"
                    }`}
                    disabled={loading}
                    onclick={() => onGoToPage(entry)}
                  >
                    {entry}
                  </button>
                {/if}
              {/each}

              <button
                type="button"
                class="flex h-[24px] items-center gap-1 rounded-md border border-line bg-dock px-2 text-[10.5px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:not-disabled:border-line-strong hover:not-disabled:text-fg active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-35"
                disabled={page >= totalPages || loading}
                onclick={() => onGoToPage(page + 1)}
              >
                Next
              </button>
            </div>
          </nav>
        </div>

        <aside
          aria-label="Wallpaper preview"
          class="flex min-h-0 flex-col justify-between gap-2 rounded-xl border border-line bg-surface-subtle p-2.5"
        >
          {#if selectedItem}
            <figure class="m-0 flex min-h-0 flex-1 flex-col gap-2">
              <div class="relative aspect-video w-full overflow-hidden rounded-lg border border-line-strong bg-dock">
                {#if previewUrl}
                  <img
                    src={previewUrl}
                    alt={selectedItem.fileName}
                    width="640"
                    height="360"
                    class={`size-full transition-opacity duration-150 ${previewFitClass} ${
                      previewLoading ? "opacity-80" : "opacity-100"
                    }`}
                  />
                {:else}
                  <div class="flex size-full items-center justify-center font-mono text-[11px] text-fg-subtle">
                    No preview
                  </div>
                {/if}

                {#if selectedIsActive}
                  <span class="pointer-events-none absolute top-1.5 left-1.5 rounded-md bg-accent px-1.5 py-0.5 text-[9.5px] leading-none font-semibold text-accent-fg">
                    Current
                  </span>
                {/if}
              </div>

              <figcaption class="min-w-0 space-y-0.5">
                <p
                  class="truncate text-[12px] leading-tight font-semibold text-fg"
                  title={selectedItem.fileName}
                >
                  {getDisplayStem(selectedItem.fileName)}
                </p>
                <p class="truncate font-mono text-[10.5px] leading-tight tabular-nums text-fg-subtle">
                  {formatWallpaperDimensions(selectedItem.width, selectedItem.height)} · {selectedItem.format} · {formatWallpaperSize(selectedItem.sizeBytes)}
                </p>
              </figcaption>
            </figure>

            <div class="space-y-2">
              <div
                role="radiogroup"
                aria-label="Wallpaper fit mode"
                class="grid grid-cols-4 gap-0.5 rounded-lg border border-line bg-dock p-0.5"
              >
                {#each WALLPAPER_FIT_MODES as mode (mode.id)}
                  {@const selected = fitMode === mode.id}
                  <button
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    class={`rounded-md py-1 text-[10.5px] leading-none font-medium transition-colors duration-150 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                      selected
                        ? "bg-surface text-fg"
                        : "text-fg-subtle hover:text-fg"
                    }`}
                    onclick={() => onSelectFitMode(mode.id)}
                  >
                    {mode.label}
                  </button>
                {/each}
              </div>

              <button
                type="button"
                class="flex h-[30px] w-full items-center justify-center rounded-lg bg-accent px-3 text-[11.5px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:not-disabled:bg-accent-hover active:scale-[0.985] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-45"
                disabled={isApplyingSelected}
                onclick={() => onApplyWallpaper(selectedItem)}
              >
                {#if isApplyingSelected}
                  Applying...
                {:else if selectedIsActive}
                  Reapply Wallpaper
                {:else}
                  Set Wallpaper
                {/if}
              </button>
            </div>
          {/if}
        </aside>
      </div>
    {/if}
  </div>
</div>
