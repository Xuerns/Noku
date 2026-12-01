<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import DockClockCompact from "$lib/components/DockClockCompact.svelte";
  import DockMediaCompact from "$lib/components/DockMediaCompact.svelte";
  import DockMediaExpanded from "$lib/components/DockMediaExpanded.svelte";
  import DockMenuBar from "$lib/components/DockMenuBar.svelte";
  import DockSettingsPanel from "$lib/components/DockSettingsPanel.svelte";
  import {
    createMediaController,
    type PreviewMediaMode,
  } from "$lib/stores/media.svelte";
  import { createDockPreferences } from "$lib/stores/preferences.svelte";
  import type { DockTabId } from "$lib/types/dock";

  const DEFAULT_COLLAPSED_WIDTH = 340;
  const MIN_DYNAMIC_WIDTH = 104;
  const MAX_DYNAMIC_WIDTH = 380;

  const isTauriRuntime =
    typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

  let expanded = $state(false);
  let activeTab = $state<DockTabId>("media");
  let previewMode = $state<PreviewMediaMode>("playing");
  let measuredCompactWidth = $state(DEFAULT_COLLAPSED_WIDTH);
  const mediaController = createMediaController(isTauriRuntime);
  const preferences = createDockPreferences();

  let collapsedWidth = $derived(
    preferences.dynamicWidth
      ? Math.min(
          MAX_DYNAMIC_WIDTH,
          Math.max(MIN_DYNAMIC_WIDTH, Math.ceil(measuredCompactWidth) + 6)
        )
      : DEFAULT_COLLAPSED_WIDTH
  );

  $effect(() => {
    const width = collapsedWidth;
    if (!isTauriRuntime) {
      return;
    }
    invoke("set_collapsed_width", { width }).catch(() => {});
  });

  onMount(() => {
    if (!isTauriRuntime) {
      document.documentElement.dataset.preview = "browser";
    }

    let unlistenHover: (() => void) | undefined;
    const stopMedia = mediaController.mount();
    const stopPreferences = preferences.mount();

    if (isTauriRuntime) {
      listen<boolean>("dock-hover", (event) => {
        expanded = event.payload;
      }).then((unlisten) => {
        unlistenHover = unlisten;
      });
    }

    return () => {
      stopMedia();
      stopPreferences();
      unlistenHover?.();
    };
  });

  function handlePointerEnter() {
    expanded = true;
  }

  function handlePointerLeave() {
    if (!isTauriRuntime) {
      expanded = false;
    }
  }

  function handleCompactWidth(width: number) {
    measuredCompactWidth = width;
  }

  function selectPreviewMode(mode: PreviewMediaMode) {
    previewMode = mode;
    mediaController.setPreviewMode(mode);
  }
</script>

<main class="pointer-events-none grid h-screen w-screen items-start justify-items-center">
  <section
    class="group dock-spring pointer-events-auto relative h-8 w-[var(--dock-collapsed-w)] overflow-visible rounded-b-[16px] border-0 bg-dock text-dock data-[expanded=true]:h-[192px] data-[expanded=true]:w-[680px] data-[expanded=true]:rounded-b-[26px] data-[expanded=true]:bg-dock-expanded data-[expanded=true]:text-dock-expanded"
    style={`--dock-collapsed-w: ${collapsedWidth}px`}
    data-expanded={expanded}
    aria-label="Noku Dock"
    onpointerenter={handlePointerEnter}
    onpointerleave={handlePointerLeave}
  >
    <svg
      class="dock-shoulder pointer-events-none absolute top-0 right-[calc(100%-0.5px)] block size-[11px] group-data-[expanded=true]:size-[18px]"
      viewBox="0 0 24 24"
      aria-hidden="true"
    >
      <path d="M24 0H0C13.2548 0 24 10.7452 24 24V0Z" fill="currentColor" />
    </svg>
    <svg
      class="dock-shoulder pointer-events-none absolute top-0 left-[calc(100%-0.5px)] block size-[11px] group-data-[expanded=true]:size-[18px]"
      viewBox="0 0 24 24"
      aria-hidden="true"
    >
      <path d="M0 0H24C10.7452 0 0 10.7452 0 24V0Z" fill="currentColor" />
    </svg>

    <div class="relative size-full overflow-hidden rounded-b-[inherit] text-fg">
      <div
        class="dock-panel absolute inset-0"
        class:opacity-100={!expanded}
        class:translate-y-0={!expanded}
        class:opacity-0={expanded}
        class:-translate-y-1={expanded}
        class:pointer-events-none={expanded}
        aria-hidden={expanded}
      >
        {#if mediaController.state.active}
          <DockMediaCompact
            media={mediaController.state}
            currentPositionMs={mediaController.currentPositionMs}
            onNaturalWidth={handleCompactWidth}
          />
        {:else}
          <DockClockCompact onNaturalWidth={handleCompactWidth} />
        {/if}
      </div>

      <div
        class="dock-panel absolute inset-0 flex flex-col"
        class:opacity-100={expanded}
        class:translate-y-0={expanded}
        class:delay-75={expanded}
        class:opacity-0={!expanded}
        class:-translate-y-1.5={!expanded}
        class:pointer-events-none={!expanded}
        aria-hidden={!expanded}
      >
        <DockMenuBar
          {activeTab}
          onSelect={(tab) => {
            activeTab = tab;
          }}
        />

        <div class="grid min-h-0 flex-1">
          <div
            role="tabpanel"
            aria-labelledby="dock-tab-media"
            class="[grid-area:1/1] min-h-0"
            hidden={activeTab !== "media"}
          >
            <DockMediaExpanded
              media={mediaController.state}
              currentPositionMs={mediaController.currentPositionMs}
              progressPercent={mediaController.progressPercent}
              onTogglePlayPause={mediaController.togglePlayPause}
              onNext={mediaController.next}
              onPrevious={mediaController.previous}
              onSeekInput={mediaController.previewSeek}
              onSeekCommit={mediaController.commitSeek}
            />
          </div>

          <div
            role="tabpanel"
            aria-labelledby="dock-tab-settings"
            class="[grid-area:1/1] min-h-0"
            hidden={activeTab !== "settings"}
          >
            <DockSettingsPanel
              theme={preferences.theme}
              systemScheme={preferences.systemScheme}
              dynamicWidth={preferences.dynamicWidth}
              onSelectTheme={preferences.setTheme}
              onChangeDynamicWidth={preferences.setDynamicWidth}
            />
          </div>
        </div>
      </div>
    </div>
  </section>

  {#if !isTauriRuntime}
    <div
      class="pointer-events-auto fixed bottom-6 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-lg border border-line bg-dock p-1 font-mono text-xs"
      role="group"
      aria-label="Preview media state"
    >
      {#each (["playing", "paused", "idle"] as const) as mode}
        <button
          type="button"
          class={`rounded-md px-3 py-1.5 uppercase tracking-wider transition-colors duration-150 ${
            previewMode === mode
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:text-fg"
          }`}
          onclick={() => selectPreviewMode(mode)}
        >
          {mode}
        </button>
      {/each}
    </div>
  {/if}
</main>
