<script lang="ts">
  import { MASCOT } from "$lib/assets/mascot";
  import {
    computeResizedDimensions,
    formatBytes,
    RESIZE_PRESETS,
    supportsQualityForFormat,
    TARGET_FORMATS,
    type ConverterStatus,
    type ConvertProgressEvent,
    type InspectedImage,
    type ResizePreset,
    type TargetFormat,
  } from "$lib/types/converter";

  interface Props {
    isTauriRuntime: boolean;
    status: ConverterStatus;
    items: InspectedImage[];
    skippedCount: number;
    targetFormat: TargetFormat;
    quality: number;
    resizePreset: ResizePreset;
    progress: ConvertProgressEvent;
    errorMessage: string | null;
    errorKind: "rejected" | "failed" | null;
    showMascot?: boolean;
    onSelectFormat: (format: TargetFormat) => void;
    onChangeQuality: (quality: number) => void;
    onSelectResize: (preset: ResizePreset) => void;
    onPickFiles: (replace?: boolean) => void;
    onBrowserFiles: (files: FileList, replace?: boolean) => void;
    onConvert: () => void;
    onClear: () => void;
  }

  let {
    isTauriRuntime,
    status,
    items,
    skippedCount,
    targetFormat,
    quality,
    resizePreset,
    progress,
    errorMessage,
    errorKind,
    showMascot = true,
    onSelectFormat,
    onChangeQuality,
    onSelectResize,
    onPickFiles,
    onBrowserFiles,
    onConvert,
    onClear,
  }: Props = $props();

  let fileInputEl = $state<HTMLInputElement | null>(null);
  let isConverting = $derived(status === "converting");
  let isInspecting = $derived(status === "inspecting");
  let hasItems = $derived(items.length > 0);
  let showQuality = $derived(supportsQualityForFormat(targetFormat));
  let totalBytes = $derived(items.reduce((sum, item) => sum + item.sizeBytes, 0));
  let previewItems = $derived(items.slice(0, 4));
  let activeFormatLabel = $derived(
    TARGET_FORMATS.find((f) => f.id === targetFormat)?.label ??
      targetFormat.toUpperCase()
  );
  let progressPercent = $derived(
    progress.total > 0
      ? Math.min(100, Math.round((progress.completed / progress.total) * 100))
      : 0
  );

  let headline = $derived.by(() => {
    if (isInspecting && !hasItems) {
      return "Inspecting images...";
    }
    if (!hasItems) {
      return "Drop images here";
    }
    return items.length === 1 ? items[0].fileName : `${items.length} images`;
  });

  let subtitle = $derived.by(() => {
    if (errorMessage) {
      return errorMessage;
    }
    if (!hasItems) {
      return "PNG, JPG, WebP, SVG, ICO, TIFF, GIF, BMP, QOI";
    }
    if (items.length === 1) {
      const item = items[0];
      let dims = "";
      if (item.width > 0 && item.height > 0) {
        const next = computeResizedDimensions(
          item.width,
          item.height,
          resizePreset
        );
        dims =
          next.width !== item.width || next.height !== item.height
            ? `${item.width}x${item.height} -> ${next.width}x${next.height}`
            : `${item.width}x${item.height}`;
      }
      return [dims, item.sourceFormat, formatBytes(item.sizeBytes)]
        .filter(Boolean)
        .join(" · ");
    }
    const formats = Array.from(new Set(items.map((item) => item.sourceFormat)));
    const formatText =
      formats.length <= 2 ? formats.join(", ") : `${formats.length} formats`;
    const skippedNote = skippedCount > 0 ? ` · ${skippedCount} skipped` : "";
    return `${formatText} · ${formatBytes(totalBytes)}${skippedNote}`;
  });

  let formatHint = $derived.by(() => {
    if (targetFormat === "ico") {
      return "Auto-resized up to 256x256";
    }
    if (targetFormat === "webp" && quality >= 100) {
      return "Lossless WebP";
    }
    return "Lossless output";
  });

  function triggerPicker() {
    if (isTauriRuntime) {
      onPickFiles(false);
      return;
    }
    fileInputEl?.click();
  }

  function handleFileInputChange(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    if (input.files && input.files.length > 0) {
      onBrowserFiles(input.files, false);
      input.value = "";
    }
  }

  function handleQualityInput(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    onChangeQuality(Number(input.value));
  }
</script>

<div class="flex h-full w-full items-center gap-5 px-6 py-4">
  {#if !isTauriRuntime}
    <input
      bind:this={fileInputEl}
      type="file"
      multiple
      accept="image/*,.svg"
      class="hidden"
      onchange={handleFileInputChange}
    />
  {/if}

  {#if isConverting && showMascot}
    <div class="flex size-[110px] shrink-0 items-center justify-center">
      <img
        src={MASCOT.rushing}
        alt="Noku converting images"
        class="size-[104px] select-none object-contain"
        draggable="false"
      />
    </div>
  {:else if errorMessage && showMascot}
    <div class="flex size-[110px] shrink-0 items-center justify-center">
      <img
        src={errorKind === "rejected" ? MASCOT.angry : MASCOT.nervous}
        alt={errorKind === "rejected"
          ? "Noku annoyed by unsupported files"
          : "Noku looking nervous after an error"}
        class="size-[104px] select-none object-contain"
        draggable="false"
      />
    </div>
  {:else if !hasItems}
    <button
      type="button"
      class="group/stack relative flex size-[110px] shrink-0 cursor-pointer items-center justify-center rounded-xl focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg"
      aria-label="Browse images to convert"
      onclick={triggerPicker}
    >
      <span class="pointer-events-none absolute h-[74px] w-[62px] -translate-x-2.5 translate-y-0.5 -rotate-12 rounded-lg border border-line bg-dock transition-transform duration-200 motion-reduce:transition-none group-hover/stack:-translate-x-4 group-hover/stack:-rotate-[16deg]"></span>
      <span class="pointer-events-none absolute h-[74px] w-[62px] translate-x-2.5 translate-y-0.5 rotate-12 rounded-lg border border-line bg-dock transition-transform duration-200 motion-reduce:transition-none group-hover/stack:translate-x-4 group-hover/stack:rotate-[16deg]"></span>
      <span class="pointer-events-none relative flex h-[78px] w-[66px] items-center justify-center rounded-lg border border-line-strong bg-surface transition-transform duration-200 motion-reduce:transition-none group-hover/stack:-translate-y-0.5 group-hover/stack:border-fg">
        <svg
          class="size-7 text-fg-muted transition-colors duration-150 group-hover/stack:text-fg"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <rect x="3" y="3" width="18" height="18" rx="2.5" />
          <circle cx="8.5" cy="8.5" r="1.5" />
          <path d="m21 15-4.5-4.5L7 20" />
        </svg>
      </span>
    </button>
  {:else}
    <div class="size-[110px] shrink-0 overflow-hidden rounded-xl border border-line bg-surface">
      {#if items.length === 1}
        {#if items[0].thumbnail}
          <img
            src={items[0].thumbnail}
            alt={items[0].fileName}
            class="size-full object-cover"
          />
        {:else}
          <div class="flex size-full items-center justify-center font-mono text-[11px] uppercase text-fg-subtle">
            {items[0].sourceFormat}
          </div>
        {/if}
      {:else}
        <div class="grid size-full grid-cols-2 grid-rows-2 gap-px bg-line">
          {#each previewItems as item (item.id)}
            <div class="overflow-hidden bg-surface">
              {#if item.thumbnail}
                <img
                  src={item.thumbnail}
                  alt={item.fileName}
                  class="size-full object-cover"
                />
              {:else}
                <div class="flex size-full items-center justify-center font-mono text-[10px] text-fg-subtle">
                  {item.sourceFormat}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <div class="flex h-[110px] min-w-0 flex-1 flex-col justify-between">
    <div class="flex items-start justify-between gap-4">
      <div class="min-w-0 space-y-0.5">
        <h2 class="truncate text-[16px] leading-tight font-semibold tracking-[-0.015em] text-fg">
          {headline}
        </h2>
        <p class="truncate text-[12px] leading-snug text-fg-muted">
          {subtitle}
        </p>
      </div>

      {#if !hasItems}
        <button
          type="button"
          class="shrink-0 rounded-lg bg-accent px-3.5 py-1.5 text-[12px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:not-disabled:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40"
          disabled={isInspecting}
          onclick={triggerPicker}
        >
          Browse
        </button>
      {:else}
        <div class="flex shrink-0 items-center gap-1">
          <button
            type="button"
            class="rounded-md px-2 py-1 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40"
            disabled={isConverting || isInspecting}
            onclick={triggerPicker}
          >
            Add
          </button>
          <button
            type="button"
            class="rounded-md px-2 py-1 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40"
            disabled={isConverting}
            onclick={onClear}
          >
            Clear
          </button>
        </div>
      {/if}
    </div>

    {#if isConverting}
      <div class="space-y-1.5">
        <div class="h-1.5 w-full overflow-hidden rounded-sm bg-surface">
          <div
            class="h-full bg-accent transition-all duration-150"
            style={`width: ${progressPercent}%`}
          ></div>
        </div>
        <div class="flex items-center justify-between gap-3 font-mono text-[11px] leading-none tabular-nums text-fg-muted">
          <span class="truncate">{progress.currentFile || "Converting..."}</span>
          <span class="shrink-0">{progress.completed} / {progress.total}</span>
        </div>
      </div>
    {:else}
      <div
        role="radiogroup"
        aria-label="Target image format"
        class="dock-segmented grid grid-cols-8 gap-0.5 rounded-lg border border-line bg-dock p-0.5"
      >
        {#each TARGET_FORMATS as format (format.id)}
          {@const selected = targetFormat === format.id}
          <button
            type="button"
            role="radio"
            aria-checked={selected}
            class="dock-segment rounded-md py-1.5 text-center font-mono text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
            onclick={() => onSelectFormat(format.id)}
          >
            {format.label}
          </button>
        {/each}
      </div>
    {/if}

    <div class="flex items-center justify-between gap-3">
      <div class="flex min-w-0 items-center gap-2.5">
        <div
          role="radiogroup"
          aria-label="Resize preset"
          class="flex shrink-0 items-center gap-0.5 rounded-md border border-line bg-dock p-0.5"
        >
          {#each RESIZE_PRESETS as preset (preset.id)}
            {@const selected = resizePreset === preset.id}
            <button
              type="button"
              role="radio"
              aria-checked={selected}
              disabled={isConverting}
              class={`rounded-[4px] px-1.5 py-1 font-mono text-[10px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40 ${
                selected
                  ? "bg-surface text-fg"
                  : "text-fg-subtle hover:not-disabled:text-fg"
              }`}
              onclick={() => onSelectResize(preset.id)}
            >
              {preset.label}
            </button>
          {/each}
        </div>

        {#if showQuality}
          <div class="flex items-center gap-1.5">
            <input
              id="converter-quality-range"
              type="range"
              aria-label="Output quality"
              class="media-seek w-20"
              min={10}
              max={100}
              step={5}
              value={quality}
              disabled={isConverting}
              style={`--slider-progress: ${((quality - 10) / 90) * 100}%`}
              oninput={handleQualityInput}
            />
            <span class="w-11 shrink-0 font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
              {targetFormat === "webp" && quality >= 100 ? "Lossless" : `${quality}%`}
            </span>
          </div>
        {:else}
          <span class="truncate text-[11px] leading-none text-fg-subtle">
            {formatHint}
          </span>
        {/if}
      </div>

      {#if hasItems}
        <button
          type="button"
          class="shrink-0 rounded-lg bg-accent px-3.5 py-1.5 text-[12px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:not-disabled:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:pointer-events-none disabled:opacity-40"
          disabled={isConverting || isInspecting}
          onclick={onConvert}
        >
          {isConverting ? "Converting..." : `Convert to ${activeFormatLabel}`}
        </button>
      {:else}
        <span class="shrink-0 text-[11px] leading-none text-fg-subtle">
          Saved beside original
        </span>
      {/if}
    </div>
  </div>
</div>
