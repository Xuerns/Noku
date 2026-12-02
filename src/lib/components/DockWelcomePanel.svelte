<script lang="ts">
  import { MASCOT, type MascotExpression } from "$lib/assets/mascot";
  import type { DockStyle, ThemeMode } from "$lib/types/dock";

  interface Props {
    step: number;
    totalSteps: number;
    mascot: MascotExpression;
    dockStyle: DockStyle;
    theme: ThemeMode;
    systemScheme: "light" | "dark";
    autostart: boolean;
    autostartPending: boolean;
    autostartError: string | null;
    onSelectDockStyle: (style: DockStyle) => void;
    onSelectTheme: (mode: ThemeMode) => void;
    onChangeAutostart: (enabled: boolean) => void;
    onNext: () => void;
    onPrevious: () => void;
    onSkip: () => void;
    onFinish: () => void;
  }

  let {
    step,
    totalSteps,
    mascot,
    dockStyle,
    theme,
    systemScheme,
    autostart,
    autostartPending,
    autostartError,
    onSelectDockStyle,
    onSelectTheme,
    onChangeAutostart,
    onNext,
    onPrevious,
    onSkip,
    onFinish,
  }: Props = $props();

  const styleOptions: readonly { id: DockStyle; label: string }[] = [
    { id: "notch", label: "Notch" },
    { id: "capsule", label: "Capsule" },
  ];

  const themeOptions: readonly { id: ThemeMode; label: string }[] = [
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
    { id: "system", label: "System" },
  ];

  let styleRefs: Partial<Record<DockStyle, HTMLButtonElement | null>> = {};
  let themeRefs: Partial<Record<ThemeMode, HTMLButtonElement | null>> = {};

  const mascotAltByExpression: Record<MascotExpression, string> = {
    "peek-happy": "Noku mascot peeking happily",
    "peek-happy-anim": "Noku mascot peeking happily with ear twitch",
    idea: "Noku mascot with an idea",
    "sparkling-joy": "Noku mascot sparkling with joy",
    cheering: "Noku mascot cheering",
    "hugging-heart": "Noku mascot hugging a heart",
    angry: "Noku mascot",
    "blowing-bubble": "Noku mascot",
    confused: "Noku mascot",
    crying: "Noku mascot",
    "facing-away": "Noku mascot",
    nervous: "Noku mascot",
    "peek-curious": "Noku mascot",
    "peek-wall": "Noku mascot",
    rushing: "Noku mascot",
    "shy-love": "Noku mascot",
    sleeping: "Noku mascot",
    surprised: "Noku mascot",
    tired: "Noku mascot",
    "tired-compact": "Noku mascot",
  };

  let isLastStep = $derived(step >= totalSteps - 1);

  let stepHeading = $derived(
    step === 0
      ? "Hi, I'm Noku"
      : step === 1
        ? "Pick your dock style and theme"
        : "You're all set"
  );

  function handleStyleKeydown(event: KeyboardEvent) {
    const idx = styleOptions.findIndex((option) => option.id === dockStyle);
    if (idx === -1) {
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      event.stopPropagation();
      const next = styleOptions[(idx + 1) % styleOptions.length];
      onSelectDockStyle(next.id);
      styleRefs[next.id]?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      event.stopPropagation();
      const next =
        styleOptions[(idx - 1 + styleOptions.length) % styleOptions.length];
      onSelectDockStyle(next.id);
      styleRefs[next.id]?.focus();
    }
  }

  function handleThemeKeydown(event: KeyboardEvent) {
    const idx = themeOptions.findIndex((option) => option.id === theme);
    if (idx === -1) {
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      event.stopPropagation();
      const next = themeOptions[(idx + 1) % themeOptions.length];
      onSelectTheme(next.id);
      themeRefs[next.id]?.focus();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      event.stopPropagation();
      const next =
        themeOptions[(idx - 1 + themeOptions.length) % themeOptions.length];
      onSelectTheme(next.id);
      themeRefs[next.id]?.focus();
    }
  }

  function handleAutostartChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onChangeAutostart(target.checked);
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onSkip();
      return;
    }

    const active = document.activeElement;
    const isInteractiveControl =
      active instanceof HTMLInputElement ||
      active instanceof HTMLTextAreaElement ||
      active?.getAttribute("role") === "radio" ||
      active?.getAttribute("role") === "switch";

    if (isInteractiveControl) {
      return;
    }

    if (event.key === "ArrowRight") {
      event.preventDefault();
      if (isLastStep) {
        onFinish();
      } else {
        onNext();
      }
    } else if (event.key === "ArrowLeft" && step > 0) {
      event.preventDefault();
      onPrevious();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<section
  class="flex h-full w-full items-center gap-6 px-6 py-5"
  aria-label="Welcome to Noku"
>
  <div class="flex w-[144px] shrink-0 items-center justify-center">
    <picture class="flex size-[132px] items-center justify-center">
      {#if mascot === "peek-happy-anim"}
        <source
          srcset={MASCOT["peek-happy"]}
          media="(prefers-reduced-motion: reduce)"
        />
      {/if}
      <img
        src={MASCOT[mascot]}
        alt={mascotAltByExpression[mascot]}
        class="size-[132px] select-none object-contain"
        draggable="false"
      />
    </picture>
  </div>

  <div class="flex h-full min-w-0 flex-1 flex-col justify-between gap-2.5">
    <div class="flex items-center justify-between gap-3">
      <h1 class="truncate text-[16px] leading-tight font-semibold tracking-[-0.015em] text-fg">
        {#if step === 0}
          Hi, I'm <span class="text-accent">Noku</span>
        {:else}
          {stepHeading}
        {/if}
      </h1>

      <div class="flex shrink-0 items-center gap-3">
        <div
          class="flex items-center gap-1"
          role="progressbar"
          aria-label="Welcome progress"
          aria-valuemin={1}
          aria-valuemax={totalSteps}
          aria-valuenow={step + 1}
        >
          {#each Array.from({ length: totalSteps }, (_, index) => index) as index (index)}
            <span
              class={`h-1 w-6 rounded-sm transition-colors duration-150 ${
                index <= step ? "bg-accent" : "bg-line-strong"
              }`}
            ></span>
          {/each}
        </div>

        {#if !isLastStep}
          <button
            type="button"
            class="rounded-md px-2 py-0.5 text-[11px] font-medium text-fg-subtle transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
            onclick={onSkip}
          >
            Skip
          </button>
        {/if}
      </div>
    </div>

    <div class="flex min-h-0 flex-1 flex-col justify-center gap-2.5">
      {#if step === 0}
        <p class="text-[12px] leading-relaxed text-fg-muted">
          Your top-screen utility dock for Windows. Hover the top edge anytime to expand. I stay tucked in the System Tray, off your taskbar.
        </p>

        <div class="grid grid-cols-2 gap-x-5 gap-y-2 border-t border-line pt-2.5">
          <div class="min-w-0">
            <p class="truncate text-[11.5px] font-medium text-fg">Media & Lyrics</p>
            <p class="truncate text-[10.5px] text-fg-subtle">
              SMTC controls and synced LRC
            </p>
          </div>
          <div class="min-w-0">
            <p class="truncate text-[11.5px] font-medium text-fg">Image Converter</p>
            <p class="truncate text-[10.5px] text-fg-subtle">
              Parallel drag-and-drop conversion
            </p>
          </div>
          <div class="min-w-0">
            <p class="truncate text-[11.5px] font-medium text-fg">Clipboard</p>
            <p class="truncate text-[10.5px] text-fg-subtle">
              Filtered history and scratchpad
            </p>
          </div>
          <div class="min-w-0">
            <p class="truncate text-[11.5px] font-medium text-fg">Wallpapers</p>
            <p class="truncate text-[10.5px] text-fg-subtle">
              Folder browser and fit previews
            </p>
          </div>
        </div>
      {:else if step === 1}
        <p class="text-[12px] leading-snug text-fg-muted">
          Changes apply live so you can preview how Noku feels right now.
        </p>

        <div class="divide-y divide-line border-t border-line">
          <div class="flex items-center justify-between gap-3 py-2">
            <div class="min-w-0">
              <p class="text-[12px] leading-snug font-medium text-fg">Dock style</p>
              <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
                {dockStyle === "capsule"
                  ? "Floating capsule below top edge"
                  : "Flush notch attached to top edge"}
              </p>
            </div>

            <div
              role="radiogroup"
              aria-label="Dock style"
              class="flex shrink-0 items-center gap-1 rounded-lg border border-line bg-surface-subtle p-0.5"
            >
              {#each styleOptions as option (option.id)}
                {@const selected = dockStyle === option.id}
                <button
                  bind:this={styleRefs[option.id]}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  tabindex={selected ? 0 : -1}
                  class={`rounded-md px-2.5 py-1 text-[11px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                    selected
                      ? "bg-accent text-accent-fg"
                      : "text-fg-muted hover:bg-surface-hover hover:text-fg"
                  }`}
                  onclick={() => onSelectDockStyle(option.id)}
                  onkeydown={handleStyleKeydown}
                >
                  {option.label}
                </button>
              {/each}
            </div>
          </div>

          <div class="flex items-center justify-between gap-3 py-2">
            <div class="min-w-0">
              <p class="text-[12px] leading-snug font-medium text-fg">Theme</p>
              <p class="truncate text-[10.5px] leading-snug text-fg-subtle">
                {theme === "system"
                  ? `Following Windows (${systemScheme})`
                  : `Pinned to ${theme}`}
              </p>
            </div>

            <div
              role="radiogroup"
              aria-label="Dock theme"
              class="flex shrink-0 items-center gap-1 rounded-lg border border-line bg-surface-subtle p-0.5"
            >
              {#each themeOptions as option (option.id)}
                {@const selected = theme === option.id}
                <button
                  bind:this={themeRefs[option.id]}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  tabindex={selected ? 0 : -1}
                  class={`rounded-md px-2.5 py-1 text-[11px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
                    selected
                      ? "bg-accent text-accent-fg"
                      : "text-fg-muted hover:bg-surface-hover hover:text-fg"
                  }`}
                  onclick={() => onSelectTheme(option.id)}
                  onkeydown={handleThemeKeydown}
                >
                  {option.label}
                </button>
              {/each}
            </div>
          </div>
        </div>
      {:else}
        <p class="text-[12px] leading-relaxed text-fg-muted">
          Hover the top edge whenever you need a tool, or right-click the Noku System Tray icon to jump straight to any tab.
        </p>

        <label
          for="welcome-autostart-switch"
          class="flex cursor-pointer items-center justify-between gap-4 border-t border-line pt-3"
        >
          <div class="min-w-0">
            <span class="block text-[12px] leading-snug font-medium text-fg">
              Launch at startup
            </span>
            <span class="block truncate text-[10.5px] leading-snug text-fg-subtle">
              {#if autostartError}
                {autostartError}
              {:else if autostart}
                Noku will start quietly in the System Tray automatically
              {:else}
                Optional. You can change this anytime in Settings.
              {/if}
            </span>
          </div>

          <div class="flex shrink-0 items-center gap-2.5">
            <span class="font-mono text-[11px] leading-none text-fg-muted">
              {autostart ? "On" : "Off"}
            </span>
            <input
              id="welcome-autostart-switch"
              type="checkbox"
              role="switch"
              class="dock-switch"
              checked={autostart}
              disabled={autostartPending}
              onchange={handleAutostartChange}
            />
          </div>
        </label>
      {/if}
    </div>

    <div class="flex items-center justify-between gap-3 pt-0.5">
      {#if step > 0}
        <button
          type="button"
          class="rounded-lg border border-line bg-surface-subtle px-3 py-1.5 text-[11.5px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:bg-surface-hover hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onPrevious}
        >
          Back
        </button>
      {:else}
        <span aria-hidden="true"></span>
      {/if}

      {#if isLastStep}
        <button
          type="button"
          class="rounded-lg bg-accent px-4 py-1.5 text-[11.5px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onFinish}
        >
          Start using Noku
        </button>
      {:else}
        <button
          type="button"
          class="rounded-lg bg-accent px-4 py-1.5 text-[11.5px] leading-none font-medium text-accent-fg transition-colors duration-150 hover:bg-accent-hover focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
          onclick={onNext}
        >
          Next
        </button>
      {/if}
    </div>
  </div>
</section>
