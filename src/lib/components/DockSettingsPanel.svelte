<script lang="ts">
  import { dev } from "$app/environment";
  import { MASCOT } from "$lib/assets/mascot";
  import type {
    DisplayMode,
    DockStyle,
    MascotMode,
    ThemeMode,
  } from "$lib/types/dock";

  interface Props {
    theme: ThemeMode;
    systemScheme: "light" | "dark";
    dynamicWidth: boolean;
    dockStyle: DockStyle;
    displayMode: DisplayMode;
    mascotMode: MascotMode;
    autostart: boolean;
    autostartPending: boolean;
    autostartError: string | null;
    onSelectTheme: (mode: ThemeMode) => void;
    onChangeDynamicWidth: (enabled: boolean) => void;
    onSelectDockStyle: (style: DockStyle) => void;
    onSelectDisplayMode: (mode: DisplayMode) => void;
    onSelectMascotMode: (mode: MascotMode) => void;
    onChangeAutostart: (enabled: boolean) => void;
    onReplayWelcome?: () => void;
    onOpenGithub: () => void;
  }

  let {
    theme,
    systemScheme,
    dynamicWidth,
    dockStyle,
    displayMode,
    mascotMode,
    autostart,
    autostartPending,
    autostartError,
    onSelectTheme,
    onChangeDynamicWidth,
    onSelectDockStyle,
    onSelectDisplayMode,
    onSelectMascotMode,
    onChangeAutostart,
    onReplayWelcome,
    onOpenGithub,
  }: Props = $props();

  const styleOptions: readonly { id: DockStyle; label: string }[] = [
    { id: "notch", label: "Notch" },
    { id: "capsule", label: "Capsule" },
  ];

  const displayOptions: readonly { id: DisplayMode; label: string }[] = [
    { id: "primary", label: "Primary" },
    { id: "follow", label: "Follow" },
    { id: "all", label: "All" },
  ];

  const themeOptions: readonly { id: ThemeMode; label: string }[] = [
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
    { id: "system", label: "System" },
  ];

  const mascotOptions: readonly { id: MascotMode; label: string }[] = [
    { id: "all", label: "All" },
    { id: "panels", label: "Panels" },
    { id: "off", label: "Off" },
  ];

  let styleRefs: Partial<Record<DockStyle, HTMLButtonElement | null>> = {};
  let displayRefs: Partial<Record<DisplayMode, HTMLButtonElement | null>> = {};
  let themeRefs: Partial<Record<ThemeMode, HTMLButtonElement | null>> = {};
  let mascotRefs: Partial<Record<MascotMode, HTMLButtonElement | null>> = {};

  function handleDynamicChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onChangeDynamicWidth(target.checked);
  }

  function handleAutostartChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onChangeAutostart(target.checked);
  }

  function handleStyleKeydown(event: KeyboardEvent) {
    const idx = styleOptions.findIndex((option) => option.id === dockStyle);
    if (idx === -1) {
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      const next = styleOptions[(idx + 1) % styleOptions.length];
      onSelectDockStyle(next.id);
      styleRefs[next.id]?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = styleOptions[(idx - 1 + styleOptions.length) % styleOptions.length];
      onSelectDockStyle(next.id);
      styleRefs[next.id]?.focus();
    }
  }

  function handleDisplayKeydown(event: KeyboardEvent) {
    const idx = displayOptions.findIndex((option) => option.id === displayMode);
    if (idx === -1) {
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      const next = displayOptions[(idx + 1) % displayOptions.length];
      onSelectDisplayMode(next.id);
      displayRefs[next.id]?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      const next =
        displayOptions[(idx - 1 + displayOptions.length) % displayOptions.length];
      onSelectDisplayMode(next.id);
      displayRefs[next.id]?.focus();
    }
  }

  function handleThemeKeydown(event: KeyboardEvent) {
    const idx = themeOptions.findIndex((option) => option.id === theme);
    if (idx === -1) {
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      const next = themeOptions[(idx + 1) % themeOptions.length];
      onSelectTheme(next.id);
      themeRefs[next.id]?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = themeOptions[(idx - 1 + themeOptions.length) % themeOptions.length];
      onSelectTheme(next.id);
      themeRefs[next.id]?.focus();
    }
  }

  function handleMascotKeydown(event: KeyboardEvent) {
    const idx = mascotOptions.findIndex((option) => option.id === mascotMode);
    if (idx === -1) {
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      const next = mascotOptions[(idx + 1) % mascotOptions.length];
      onSelectMascotMode(next.id);
      mascotRefs[next.id]?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = mascotOptions[(idx - 1 + mascotOptions.length) % mascotOptions.length];
      onSelectMascotMode(next.id);
      mascotRefs[next.id]?.focus();
    }
  }
</script>

<div class="dock-scroll flex h-full w-full flex-col overflow-y-auto px-5 py-2.5">
  <div class="my-auto flex w-full flex-col gap-1.5">
  <div class="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1">
    <div class="min-w-0">
      <h2 class="text-[12px] leading-snug font-medium text-fg">
        Dock style
      </h2>
      <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
        {dockStyle === "capsule"
          ? "Floating capsule detached from top edge"
          : "Attached notch flush with top screen edge"}
      </p>
    </div>

    <div
      role="radiogroup"
      aria-label="Dock style"
      class="flex shrink-0 items-center gap-1 rounded-lg border border-line bg-dock p-0.5"
    >
      {#each styleOptions as option (option.id)}
        {@const selected = dockStyle === option.id}
        <button
          bind:this={styleRefs[option.id]}
          type="button"
          role="radio"
          aria-checked={selected}
          tabindex={selected ? 0 : -1}
          class={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] leading-none font-medium transition-colors duration-150 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
            selected
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:bg-surface-hover hover:text-fg"
          }`}
          onclick={() => onSelectDockStyle(option.id)}
          onkeydown={handleStyleKeydown}
        >
          {#if option.id === "notch"}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M2 5h20" />
              <path d="M6 5v4a3 3 0 0 0 3 3h6a3 3 0 0 0 3-3V5" />
            </svg>
          {:else}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M3 5h18" opacity="0.45" />
              <rect x="5" y="10" width="14" height="6" rx="3" />
            </svg>
          {/if}
          <span>{option.label}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1">
    <div class="min-w-0">
      <h2 class="text-[12px] leading-snug font-medium text-fg">
        Display
      </h2>
      <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
        {#if displayMode === "follow"}
          Single dock follows the active cursor display
        {:else if displayMode === "all"}
          Show dock simultaneously on all active displays
        {:else}
          Show only on primary display with auto-fallback
        {/if}
      </p>
    </div>

    <div
      role="radiogroup"
      aria-label="Display mode"
      class="flex shrink-0 items-center gap-1 rounded-lg border border-line bg-dock p-0.5"
    >
      {#each displayOptions as option (option.id)}
        {@const selected = displayMode === option.id}
        <button
          bind:this={displayRefs[option.id]}
          type="button"
          role="radio"
          aria-checked={selected}
          tabindex={selected ? 0 : -1}
          class={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] leading-none font-medium transition-colors duration-150 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
            selected
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:bg-surface-hover hover:text-fg"
          }`}
          onclick={() => onSelectDisplayMode(option.id)}
          onkeydown={handleDisplayKeydown}
        >
          {#if option.id === "primary"}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="2" y="3" width="20" height="14" rx="2" />
              <path d="M8 21h8" />
              <path d="M12 17v4" />
            </svg>
          {:else if option.id === "follow"}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M5 3l14 9-6.5 1.5L9 20 5 3Z" />
            </svg>
          {:else}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="2" y="4" width="9" height="11" rx="1.5" />
              <rect x="13" y="4" width="9" height="11" rx="1.5" />
              <path d="M5 19h3" />
              <path d="M16 19h3" />
            </svg>
          {/if}
          <span>{option.label}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1">
    <div class="min-w-0">
      <h2 class="text-[12px] leading-snug font-medium text-fg">
        Theme
      </h2>
      <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
        {theme === "system"
          ? `Following system (${systemScheme})`
          : `Pinned to ${theme}`}
      </p>
    </div>

    <div
      role="radiogroup"
      aria-label="Dock theme"
      class="flex shrink-0 items-center gap-1 rounded-lg border border-line bg-dock p-0.5"
    >
      {#each themeOptions as option (option.id)}
        {@const selected = theme === option.id}
        <button
          bind:this={themeRefs[option.id]}
          type="button"
          role="radio"
          aria-checked={selected}
          tabindex={selected ? 0 : -1}
          class={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] leading-none font-medium transition-colors duration-150 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
            selected
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:bg-surface-hover hover:text-fg"
          }`}
          onclick={() => onSelectTheme(option.id)}
          onkeydown={handleThemeKeydown}
        >
          {#if option.id === "light"}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <circle cx="12" cy="12" r="4" />
              <path d="M12 2v2" />
              <path d="M12 20v2" />
              <path d="m4.93 4.93 1.41 1.41" />
              <path d="m17.66 17.66 1.41 1.41" />
              <path d="M2 12h2" />
              <path d="M20 12h2" />
              <path d="m6.34 17.66-1.41 1.41" />
              <path d="m19.07 4.93-1.41 1.41" />
            </svg>
          {:else if option.id === "dark"}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
            </svg>
          {:else}
            <svg
              class="size-3.5 shrink-0"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="2" y="3" width="20" height="14" rx="2" />
              <path d="M8 21h8" />
              <path d="M12 17v4" />
            </svg>
          {/if}
          <span>{option.label}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1">
    <div class="min-w-0">
      <h2 class="text-[12px] leading-snug font-medium text-fg">
        Mascot
      </h2>
      <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
        {#if mascotMode === "all"}
          Shown in collapsed clock and dock panels
        {:else if mascotMode === "panels"}
          Hidden in collapsed clock, shown inside panels
        {:else}
          Hidden across the clock and all dock panels
        {/if}
      </p>
    </div>

    <div
      role="radiogroup"
      aria-label="Mascot visibility"
      class="flex shrink-0 items-center gap-1 rounded-lg border border-line bg-dock p-0.5"
    >
      {#each mascotOptions as option (option.id)}
        {@const selected = mascotMode === option.id}
        <button
          bind:this={mascotRefs[option.id]}
          type="button"
          role="radio"
          aria-checked={selected}
          tabindex={selected ? 0 : -1}
          class={`flex items-center rounded-md px-2.5 py-1 text-[11px] leading-none font-medium transition-colors duration-150 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
            selected
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:bg-surface-hover hover:text-fg"
          }`}
          onclick={() => onSelectMascotMode(option.id)}
          onkeydown={handleMascotKeydown}
        >
          <span>{option.label}</span>
        </button>
      {/each}
    </div>
  </div>

  <label
    for="dynamic-width-switch"
    class="flex cursor-pointer items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1"
  >
    <div class="min-w-0">
      <span class="block text-[12px] leading-snug font-medium text-fg">
        Dynamic dock width
      </span>
      <span class="block truncate text-[10.5px] leading-snug text-fg-subtle">
        Adapt collapsed {dockStyle} width to fit active content
      </span>
    </div>

    <div class="flex shrink-0 items-center gap-2.5">
      <span class="font-mono text-[11px] leading-none text-fg-muted">
        {dynamicWidth ? "On" : "Off"}
      </span>
      <input
        id="dynamic-width-switch"
        type="checkbox"
        role="switch"
        class="dock-switch"
        checked={dynamicWidth}
        onchange={handleDynamicChange}
      />
    </div>
  </label>

  <label
    for="autostart-switch"
    class="flex cursor-pointer items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1"
  >
    <div class="min-w-0">
      <span class="block text-[12px] leading-snug font-medium text-fg">
        Launch at startup
      </span>
      <span class="block truncate text-[10.5px] leading-snug text-fg-subtle">
        {#if autostartError}
          {autostartError}
        {:else if autostart}
          Starts automatically in the system tray on sign-in
        {:else}
          Manual launch only (runs in system tray, off taskbar)
        {/if}
      </span>
    </div>

    <div class="flex shrink-0 items-center gap-2.5">
      <span class="font-mono text-[11px] leading-none text-fg-muted">
        {autostart ? "On" : "Off"}
      </span>
      <input
        id="autostart-switch"
        type="checkbox"
        role="switch"
        class="dock-switch"
        checked={autostart}
        disabled={autostartPending}
        onchange={handleAutostartChange}
      />
    </div>
  </label>

  <div class="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-3.5 py-1">
    <div class="flex min-w-0 items-center gap-2.5">
      {#if mascotMode !== "off"}
        <img
          src={MASCOT["shy-love"]}
          alt="Noku mascot"
          class="size-8 shrink-0 select-none object-contain"
          draggable="false"
        />
      {/if}
      <div class="min-w-0">
        <h2 class="text-[12px] leading-snug font-medium text-fg">
          Noku <span class="font-mono text-[10.5px] font-normal text-fg-subtle">v0.1.3</span>
        </h2>
        <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
          Open-source utility dock · Apache-2.0
        </p>
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-1.5">
      {#if dev && onReplayWelcome}
        <button
          type="button"
          class="rounded-md border border-line bg-dock px-2.5 py-1 text-[11px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onReplayWelcome}
        >
          Replay welcome
        </button>
      {/if}
      <button
        type="button"
        class="rounded-md bg-accent px-2.5 py-1 text-[11px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
        onclick={onOpenGithub}
      >
        Star on GitHub
      </button>
    </div>
  </div>
  </div>
</div>
