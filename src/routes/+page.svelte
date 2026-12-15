<script lang="ts">
  import { onMount } from "svelte";
  import { dev } from "$app/environment";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
  import { MASCOT } from "$lib/assets/mascot";
  import DockClipboardPanel from "$lib/components/DockClipboardPanel.svelte";
  import DockClockCompact from "$lib/components/DockClockCompact.svelte";
  import DockConvertPanel from "$lib/components/DockConvertPanel.svelte";
  import DockMediaCompact from "$lib/components/DockMediaCompact.svelte";
  import DockMediaExpanded from "$lib/components/DockMediaExpanded.svelte";
  import DockMenuBar from "$lib/components/DockMenuBar.svelte";
  import DockPomodoroCompact from "$lib/components/DockPomodoroCompact.svelte";
  import DockPomodoroPanel, {
    type PomodoroPanelView,
  } from "$lib/components/DockPomodoroPanel.svelte";
  import DockSavedCompact from "$lib/components/DockSavedCompact.svelte";
  import DockSavedToast from "$lib/components/DockSavedToast.svelte";
  import DockSettingsPanel from "$lib/components/DockSettingsPanel.svelte";
  import DockWallpaperPanel from "$lib/components/DockWallpaperPanel.svelte";
  import DockWelcomePanel from "$lib/components/DockWelcomePanel.svelte";
  import { createClipboardController } from "$lib/stores/clipboard.svelte";
  import { createConverterController } from "$lib/stores/converter.svelte";
  import { createLyricsController } from "$lib/stores/lyrics.svelte";
  import {
    createMediaController,
    type PreviewMediaMode,
  } from "$lib/stores/media.svelte";
  import { createDockPreferences } from "$lib/stores/preferences.svelte";
  import { createPomodoroController } from "$lib/stores/pomodoro.svelte";
  import { createPowerController } from "$lib/stores/power.svelte";
  import { createWallpaperController } from "$lib/stores/wallpaper.svelte";
  import { createWelcomeController } from "$lib/stores/welcome.svelte";
  import {
    getDockExpandedDimensions,
    getWelcomeExpandedDimensions,
    type DockTabId,
  } from "$lib/types/dock";

  const DEFAULT_COLLAPSED_WIDTH = 340;
  const MIN_DYNAMIC_WIDTH = 104;
  const MAX_DYNAMIC_WIDTH = 380;

  const isTauriRuntime =
    typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  const isPrimaryWindow =
    !isTauriRuntime || getCurrentWebviewWindow().label === "main";

  let expanded = $state(false);
  let activeTab = $state<DockTabId>("media");
  let pomodoroView = $state<PomodoroPanelView>("timer");
  let previewMode = $state<PreviewMediaMode>("playing");
  let measuredCompactWidth = $state(DEFAULT_COLLAPSED_WIDTH);
  let browserDragDepth = 0;

  const mediaController = createMediaController(isTauriRuntime);
  const lyricsController = createLyricsController(isTauriRuntime);
  const preferences = createDockPreferences(isTauriRuntime);
  const converterController = createConverterController(isTauriRuntime, () => {
    activeTab = "convert";
  });
  const clipboardController = createClipboardController(isTauriRuntime);
  const wallpaperController = createWallpaperController(isTauriRuntime);
  const pomodoroController = createPomodoroController(
    isTauriRuntime,
    isPrimaryWindow
  );
  const powerController = createPowerController(isTauriRuntime);
  const welcomeController = createWelcomeController(
    isTauriRuntime,
    () => {
      expanded = true;
    },
    isPrimaryWindow
  );

  let dockPinned = $derived(
    welcomeController.active ||
      converterController.needsPin ||
      wallpaperController.needsPin ||
      pomodoroController.needsPin ||
      (activeTab === "clipboard" && clipboardController.needsPin)
  );

  let activeLyricLine = $derived(
    lyricsController.showLyrics
      ? lyricsController.activeLineText(mediaController.currentPositionMs)
      : null
  );

  let activeLyricIndex = $derived(
    lyricsController.activeLineIndex(mediaController.currentPositionMs)
  );

  $effect(() => {
    const pinned = dockPinned;
    if (!isTauriRuntime) {
      return;
    }
    invoke("set_dock_pinned", { pinned }).catch(() => {});
  });

  $effect(() => {
    const visible = Boolean(
      expanded && converterController.savedNotice && !converterController.isDraggingOver
    );
    if (!isTauriRuntime) {
      return;
    }
    invoke("set_toast_visible", { visible }).catch(() => {});
  });

  $effect(() => {
    lyricsController.syncTrack(mediaController.state);
  });

  let collapsedWidth = $derived(
    preferences.dynamicWidth
      ? Math.min(
          MAX_DYNAMIC_WIDTH,
          Math.max(MIN_DYNAMIC_WIDTH, Math.ceil(measuredCompactWidth) + 6)
        )
      : DEFAULT_COLLAPSED_WIDTH
  );

  let isCapsule = $derived(preferences.dockStyle === "capsule");

  let expandedDimensions = $derived(
    welcomeController.active
      ? getWelcomeExpandedDimensions(preferences.dockStyle)
      : getDockExpandedDimensions(
          activeTab,
          preferences.dockStyle,
          pomodoroView
        )
  );

  let welcomeMascot = $derived(
    welcomeController.expressionFor(preferences.autostart)
  );

  $effect(() => {
    const width = collapsedWidth;
    if (!isTauriRuntime) {
      return;
    }
    invoke("set_collapsed_width", { width }).catch(() => {});
  });

  $effect(() => {
    const { width, height } = expandedDimensions;
    if (!isTauriRuntime) {
      return;
    }
    invoke("set_expanded_size", { width, height }).catch(() => {});
  });

  $effect(() => {
    const style = preferences.dockStyle;
    if (!isTauriRuntime) {
      return;
    }
    invoke("set_dock_style", { style }).catch(() => {});
  });

  $effect(() => {
    if (activeTab === "wallpaper") {
      wallpaperController.ensureLoaded();
    }
  });

  onMount(() => {
    if (!isTauriRuntime) {
      document.documentElement.dataset.preview = "browser";
    }

    let unlistenHover: (() => void) | undefined;
    let unlistenOpenTab: (() => void) | undefined;
    const stopMedia = mediaController.mount();
    const stopLyrics = lyricsController.mount();
    const stopPreferences = preferences.mount();
    const stopConverter = converterController.mount();
    const stopClipboard = clipboardController.mount();
    const stopWallpaper = wallpaperController.mount();
    const stopPomodoro = pomodoroController.mount();
    const stopPower = powerController.mount();
    const stopWelcome = welcomeController.mount();

    if (isTauriRuntime) {
      const currentWindow = getCurrentWebviewWindow();
      if (isPrimaryWindow) {
        invoke("set_display_mode", { mode: preferences.displayMode }).catch(
          () => {}
        );
      }

      currentWindow
        .listen<boolean>("dock-hover", (event) => {
          expanded = event.payload;
        })
        .then((unlisten) => {
          unlistenHover = unlisten;
        });

      currentWindow
        .listen<DockTabId>("dock-open-tab", (event) => {
          if (welcomeController.active) {
            welcomeController.complete();
          }
          activeTab = event.payload;
        })
        .then((unlisten) => {
          unlistenOpenTab = unlisten;
        });
    }

    return () => {
      stopMedia();
      stopLyrics();
      stopPreferences();
      stopConverter();
      stopClipboard();
      stopWallpaper();
      stopPomodoro();
      stopPower();
      stopWelcome();
      unlistenHover?.();
      unlistenOpenTab?.();
      if (isTauriRuntime) {
        invoke("set_dock_pinned", { pinned: false }).catch(() => {});
      }
    };
  });

  function handlePointerEnter() {
    expanded = true;
  }

  function handlePointerLeave() {
    if (!isTauriRuntime && !converterController.isDraggingOver && !dockPinned) {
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

  function openGithubRepo() {
    if (isTauriRuntime) {
      invoke("open_github_repo").catch(() => {});
      return;
    }
    window.open("https://github.com/Xuerns/Noku", "_blank", "noopener,noreferrer");
  }

  function handleBrowserDragEnter(event: DragEvent) {
    if (isTauriRuntime) {
      return;
    }
    event.preventDefault();
    browserDragDepth += 1;
    expanded = true;
    converterController.setDraggingOver(true);
  }

  function handleBrowserDragOver(event: DragEvent) {
    if (isTauriRuntime) {
      return;
    }
    event.preventDefault();
  }

  function handleBrowserDragLeave(event: DragEvent) {
    if (isTauriRuntime) {
      return;
    }
    event.preventDefault();
    browserDragDepth = Math.max(0, browserDragDepth - 1);
    if (browserDragDepth === 0) {
      converterController.setDraggingOver(false);
    }
  }

  function handleBrowserDrop(event: DragEvent) {
    if (isTauriRuntime) {
      return;
    }
    event.preventDefault();
    browserDragDepth = 0;
    converterController.setDraggingOver(false);
    const files = event.dataTransfer?.files;
    if (files && files.length > 0) {
      converterController.ingestBrowserFiles(files, false);
    }
  }
</script>

<main class="pointer-events-none grid h-screen w-screen items-start justify-items-center">
  <section
    class={`group dock-spring pointer-events-auto relative w-[var(--dock-collapsed-w)] overflow-visible bg-dock text-dock data-[expanded=true]:h-[var(--dock-expanded-h)] data-[expanded=true]:w-[var(--dock-expanded-w)] ${
      isCapsule
        ? "mt-[10px] h-[34px] rounded-[17px] border border-line-strong data-[expanded=true]:rounded-[20px] data-[expanded=true]:bg-dock data-[expanded=true]:text-dock"
        : "mt-0 h-8 rounded-b-[16px] border-0 data-[expanded=true]:rounded-b-[26px] data-[expanded=true]:bg-dock-expanded data-[expanded=true]:text-dock-expanded"
    }`}
    style={`--dock-collapsed-w: ${collapsedWidth}px; --dock-expanded-w: ${expandedDimensions.width}px; --dock-expanded-h: ${expandedDimensions.height}px`}
    data-expanded={expanded}
    data-style={preferences.dockStyle}
    aria-label="Noku Dock"
    onpointerenter={handlePointerEnter}
    onpointerleave={handlePointerLeave}
    ondragenter={handleBrowserDragEnter}
    ondragover={handleBrowserDragOver}
    ondragleave={handleBrowserDragLeave}
    ondrop={handleBrowserDrop}
  >
    <svg
      class="dock-shoulder pointer-events-none absolute top-0 right-[calc(100%-0.5px)] block size-[11px] origin-top-right group-data-[expanded=true]:size-[18px]"
      viewBox="0 0 24 24"
      aria-hidden="true"
    >
      <path d="M24 0H0C13.2548 0 24 10.7452 24 24V0Z" fill="currentColor" />
    </svg>
    <svg
      class="dock-shoulder pointer-events-none absolute top-0 left-[calc(100%-0.5px)] block size-[11px] origin-top-left group-data-[expanded=true]:size-[18px]"
      viewBox="0 0 24 24"
      aria-hidden="true"
    >
      <path d="M0 0H24C10.7452 0 0 10.7452 0 24V0Z" fill="currentColor" />
    </svg>

    <div
      class={`relative size-full overflow-hidden text-fg ${
        isCapsule
          ? "rounded-[16px] group-data-[expanded=true]:rounded-[19px]"
          : "rounded-b-[inherit]"
      }`}
    >
      <div
        class="dock-panel absolute inset-0"
        class:opacity-100={!expanded}
        class:translate-y-0={!expanded}
        class:opacity-0={expanded}
        class:-translate-y-1={expanded}
        class:pointer-events-none={expanded}
        aria-hidden={expanded}
      >
        {#if converterController.savedNotice}
          <DockSavedCompact
            text={converterController.savedNotice.compactText}
            onNaturalWidth={handleCompactWidth}
          />
        {:else if pomodoroController.activeNotification}
          <DockPomodoroCompact
            phaseLabel={pomodoroController.phaseLabel}
            timeText={pomodoroController.timeText}
            status={pomodoroController.state.status}
            notification={pomodoroController.activeNotification}
            alertDurationMs={pomodoroController.alertDurationMs}
            showMascot={preferences.showCompactMascot}
            onDismissAlert={pomodoroController.dismissAlert}
            onNaturalWidth={handleCompactWidth}
          />
        {:else if pomodoroController.isActive}
          <DockPomodoroCompact
            phaseLabel={pomodoroController.phaseLabel}
            timeText={pomodoroController.timeText}
            status={pomodoroController.state.status}
            showMascot={preferences.showCompactMascot}
            onNaturalWidth={handleCompactWidth}
          />
        {:else if mediaController.state.active}
          <DockMediaCompact
            media={mediaController.state}
            currentPositionMs={mediaController.currentPositionMs}
            {activeLyricLine}
            onNaturalWidth={handleCompactWidth}
          />
        {:else}
          <DockClockCompact
            lowBattery={powerController.isLow}
            batteryPercent={powerController.percent}
            showMascot={preferences.showCompactMascot}
            onNaturalWidth={handleCompactWidth}
          />
        {/if}
      </div>

      <div
        class={`dock-panel absolute inset-0 flex flex-col ${
          isCapsule && !welcomeController.active ? "gap-[6px] p-[7px]" : ""
        }`}
        class:opacity-100={expanded}
        class:translate-y-0={expanded}
        class:delay-75={expanded}
        class:opacity-0={!expanded}
        class:-translate-y-1.5={!expanded}
        class:pointer-events-none={!expanded}
        aria-hidden={!expanded}
      >
        {#if welcomeController.active}
          <DockWelcomePanel
            step={welcomeController.step}
            totalSteps={welcomeController.totalSteps}
            mascot={welcomeMascot}
            dockStyle={preferences.dockStyle}
            theme={preferences.theme}
            systemScheme={preferences.systemScheme}
            autostart={preferences.autostart}
            autostartPending={preferences.autostartPending}
            autostartError={preferences.autostartError}
            onSelectDockStyle={(style) => {
              preferences.setDockStyle(style);
              welcomeController.markStyleInteracted();
            }}
            onSelectTheme={(mode) => {
              preferences.setTheme(mode);
              welcomeController.markStyleInteracted();
            }}
            onChangeAutostart={preferences.setAutostart}
            onNext={welcomeController.next}
            onPrevious={welcomeController.previous}
            onSkip={welcomeController.complete}
            onFinish={welcomeController.complete}
          />
        {:else}
          <DockMenuBar
            {activeTab}
            dockStyle={preferences.dockStyle}
            onSelect={(tab) => {
              activeTab = tab;
            }}
          />

          <div
            class={`relative grid min-h-0 min-w-0 flex-1 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)] ${
              isCapsule
                ? "overflow-hidden rounded-xl border border-line bg-dock-expanded"
                : ""
            }`}
          >
          <div
            role="tabpanel"
            aria-labelledby="dock-tab-media"
            class="[grid-area:1/1] min-h-0 min-w-0 overflow-hidden"
            hidden={activeTab !== "media"}
          >
            <DockMediaExpanded
              media={mediaController.state}
              currentPositionMs={mediaController.currentPositionMs}
              progressPercent={mediaController.progressPercent}
              lyrics={lyricsController.state}
              lyricsLoading={lyricsController.loading}
              showLyrics={lyricsController.showLyrics}
              showMascot={preferences.showPanelMascot}
              {activeLyricIndex}
              onToggleLyrics={lyricsController.toggleLyrics}
              onTogglePlayPause={mediaController.togglePlayPause}
              onNext={mediaController.next}
              onPrevious={mediaController.previous}
              onSeekInput={mediaController.previewSeek}
              onSeekCommit={mediaController.commitSeek}
            />
          </div>

          <div
            role="tabpanel"
            aria-labelledby="dock-tab-convert"
            class="[grid-area:1/1] min-h-0 min-w-0 overflow-hidden"
            hidden={activeTab !== "convert"}
          >
            <DockConvertPanel
              {isTauriRuntime}
              status={converterController.status}
              items={converterController.items}
              skippedCount={converterController.skippedCount}
              targetFormat={converterController.targetFormat}
              quality={converterController.quality}
              resizePreset={converterController.resizePreset}
              progress={converterController.progress}
              errorMessage={converterController.errorMessage}
              errorKind={converterController.errorKind}
              showMascot={preferences.showPanelMascot}
              onSelectFormat={converterController.setTargetFormat}
              onChangeQuality={converterController.setQuality}
              onSelectResize={converterController.setResizePreset}
              onPickFiles={converterController.pickFiles}
              onBrowserFiles={converterController.ingestBrowserFiles}
              onConvert={converterController.convert}
              onClear={converterController.clearQueue}
            />
          </div>

          <div
            role="tabpanel"
            aria-labelledby="dock-tab-clipboard"
            class="[grid-area:1/1] min-h-0 min-w-0 overflow-hidden"
            hidden={activeTab !== "clipboard"}
          >
            <DockClipboardPanel
              items={clipboardController.items}
              filteredItems={clipboardController.filteredItems}
              selectedItem={clipboardController.selectedItem}
              selectedDetail={clipboardController.selectedDetail}
              detailLoading={clipboardController.detailLoading}
              totalCount={clipboardController.items.length}
              capacity={clipboardController.capacity}
              paused={clipboardController.paused}
              filter={clipboardController.filter}
              copiedItemId={clipboardController.copiedItemId}
              copyAnnouncement={clipboardController.copyAnnouncement}
              previewEnabled={clipboardController.previewEnabled}
              scratchpadOpen={clipboardController.scratchpadOpen}
              scratchpadText={clipboardController.scratchpadText}
              scratchpadCopied={clipboardController.scratchpadCopied}
              nowMs={clipboardController.nowMs}
              errorMessage={clipboardController.errorMessage}
              showMascot={preferences.showPanelMascot}
              onSelectFilter={clipboardController.setFilter}
              onSelectItem={clipboardController.selectItem}
              onCopyItem={clipboardController.copyItem}
              onRemoveItem={clipboardController.removeItem}
              onClearHistory={clipboardController.clearHistory}
              onTogglePaused={clipboardController.togglePaused}
              onOpenUrl={clipboardController.openUrl}
              onTogglePreview={clipboardController.togglePreview}
              onToggleScratchpad={clipboardController.toggleScratchpad}
              onScratchpadInput={clipboardController.setScratchpadText}
              onScratchpadFocusChange={clipboardController.setScratchpadFocused}
              onCopyScratchpad={clipboardController.copyScratchpad}
              onClearScratchpad={clipboardController.clearScratchpad}
            />
          </div>

          <div
            role="tabpanel"
            aria-labelledby="dock-tab-wallpaper"
            class="[grid-area:1/1] min-h-0 min-w-0 overflow-hidden"
            hidden={activeTab !== "wallpaper"}
          >
            <DockWallpaperPanel
              {isTauriRuntime}
              directory={wallpaperController.directory}
              directoryName={wallpaperController.directoryName}
              items={wallpaperController.items}
              totalItems={wallpaperController.totalItems}
              page={wallpaperController.page}
              pageSize={wallpaperController.pageSize}
              totalPages={wallpaperController.totalPages}
              sort={wallpaperController.sort}
              activePath={wallpaperController.activePath}
              fitMode={wallpaperController.fitMode}
              selectedItem={wallpaperController.selectedItem}
              previewUrl={wallpaperController.previewUrl}
              previewLoading={wallpaperController.previewLoading}
              loading={wallpaperController.loading}
              applyingPath={wallpaperController.applyingPath}
              errorMessage={wallpaperController.errorMessage}
              statusMessage={wallpaperController.statusMessage}
              showMascot={preferences.showPanelMascot}
              onPickDirectory={wallpaperController.pickDirectory}
              onOpenDirectory={wallpaperController.openDirectory}
              onRefresh={wallpaperController.refresh}
              onSelectSort={wallpaperController.setSort}
              onGoToPage={wallpaperController.goToPage}
              onSelectItem={wallpaperController.selectItem}
              onSelectFitMode={wallpaperController.setFitMode}
              onApplyWallpaper={wallpaperController.applyWallpaper}
            />
          </div>

          <div
            role="tabpanel"
            aria-labelledby="dock-tab-pomodoro"
            class="[grid-area:1/1] min-h-0 min-w-0 overflow-hidden"
            hidden={activeTab !== "pomodoro"}
          >
            <DockPomodoroPanel
              state={pomodoroController.state}
              timeText={pomodoroController.timeText}
              phaseLabel={pomodoroController.phaseLabel}
              progress={pomodoroController.progress}
              interactive={isTauriRuntime}
              errorMessage={pomodoroController.errorMessage}
              customPeaks={pomodoroController.customPeaks}
              customAudioLoading={pomodoroController.customAudioLoading}
              pickingSound={pomodoroController.pickingSound}
              previewPlaying={pomodoroController.previewPlaying}
              previewProgress={pomodoroController.previewProgress}
              alertPlaying={pomodoroController.alertPlaying}
              alertDurationMs={pomodoroController.alertDurationMs}
              onStart={pomodoroController.start}
              onPause={pomodoroController.pause}
              onResume={pomodoroController.resume}
              onSkip={pomodoroController.skip}
              onReset={pomodoroController.reset}
              onResetCycle={pomodoroController.resetCycle}
              onUpdateSettings={pomodoroController.updateSettings}
              onPickCustomSound={pomodoroController.pickCustomSound}
              onRemoveCustomSound={pomodoroController.removeCustomSound}
              onTogglePreview={pomodoroController.togglePreview}
              onStopPreview={pomodoroController.stopPreview}
              onDismissAlert={pomodoroController.dismissAlert}
              onViewChange={(view) => (pomodoroView = view)}
            />
          </div>

          <div
            role="tabpanel"
            aria-labelledby="dock-tab-settings"
            class="[grid-area:1/1] min-h-0 min-w-0 overflow-hidden"
            hidden={activeTab !== "settings"}
          >
            <DockSettingsPanel
              theme={preferences.theme}
              systemScheme={preferences.systemScheme}
              dynamicWidth={preferences.dynamicWidth}
              dockStyle={preferences.dockStyle}
              displayMode={preferences.displayMode}
              mascotMode={preferences.mascotMode}
              autostart={preferences.autostart}
              autostartPending={preferences.autostartPending}
              autostartError={preferences.autostartError}
              onSelectTheme={preferences.setTheme}
              onChangeDynamicWidth={preferences.setDynamicWidth}
              onSelectDockStyle={preferences.setDockStyle}
              onSelectDisplayMode={preferences.setDisplayMode}
              onSelectMascotMode={preferences.setMascotMode}
              onChangeAutostart={preferences.setAutostart}
              onReplayWelcome={dev ? welcomeController.replay : undefined}
              onOpenGithub={openGithubRepo}
            />
          </div>

          {#if converterController.isDraggingOver}
            <div
              class={`pointer-events-none absolute inset-0 z-20 flex items-center gap-5 bg-dock-expanded px-6 py-4 ${
                preferences.showPanelMascot ? "" : "justify-center text-center"
              }`}
            >
              {#if preferences.showPanelMascot}
                <div class="flex size-[110px] shrink-0 items-center justify-center">
                  <img
                    src={MASCOT.surprised}
                    alt="Noku surprised by dropped files"
                    class="size-[104px] select-none object-contain"
                    draggable="false"
                  />
                </div>
              {/if}

              <div class="min-w-0 space-y-1">
                <p class="truncate text-[16px] leading-tight font-semibold tracking-[-0.015em] text-fg">
                  Release to convert to {converterController.targetFormat.toUpperCase()}
                </p>
                <p class="truncate text-[12px] leading-snug text-fg-muted">
                  Supports PNG, JPG, WebP, SVG, ICO, TIFF, GIF, BMP, and QOI
                </p>
              </div>
            </div>
          {/if}
          </div>
        {/if}
      </div>
    </div>

    {#if expanded && converterController.savedNotice && !converterController.isDraggingOver}
      <DockSavedToast
        notice={converterController.savedNotice}
        canReveal={isTauriRuntime}
        showMascot={preferences.showPanelMascot}
        onCopyImage={() =>
          converterController.copyOutput(
            converterController.savedNotice?.primaryOutputPath ?? null
          )}
        onOpenFolder={() =>
          converterController.revealOutput(
            converterController.savedNotice?.primaryOutputPath ?? null
          )}
        onDismiss={converterController.dismissSavedNotice}
        onPause={converterController.pauseSavedNotice}
        onResume={converterController.resumeSavedNotice}
      />
    {/if}
  </section>

  {#if !isTauriRuntime}
    <div class="pointer-events-auto fixed bottom-6 left-1/2 flex -translate-x-1/2 items-center gap-2 font-mono text-xs">
      <div
        class="flex items-center gap-1 rounded-lg border border-line bg-dock p-1"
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

      <div
        class="flex items-center gap-1 rounded-lg border border-line bg-dock p-1"
        role="group"
        aria-label="Preview dock style"
      >
        {#each (["notch", "capsule"] as const) as style}
          <button
            type="button"
            class={`rounded-md px-3 py-1.5 uppercase tracking-wider transition-colors duration-150 ${
              preferences.dockStyle === style
                ? "bg-accent text-accent-fg"
                : "text-fg-muted hover:text-fg"
            }`}
            onclick={() => preferences.setDockStyle(style)}
          >
            {style}
          </button>
        {/each}
      </div>
      <div
        class="flex items-center gap-1 rounded-lg border border-line bg-dock p-1"
        role="group"
        aria-label="Preview welcome and battery"
      >
        <button
          type="button"
          class={`rounded-md px-3 py-1.5 uppercase tracking-wider transition-colors duration-150 ${
            welcomeController.active
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:text-fg"
          }`}
          onclick={() => welcomeController.replay()}
        >
          Welcome
        </button>
        <button
          type="button"
          class={`rounded-md px-3 py-1.5 uppercase tracking-wider transition-colors duration-150 ${
            powerController.previewLow
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:text-fg"
          }`}
          onclick={() =>
            powerController.setPreviewLowBattery(!powerController.previewLow)}
        >
          Low bat
        </button>
      </div>
    </div>
  {/if}
</main>
