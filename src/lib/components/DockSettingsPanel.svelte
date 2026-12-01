<script lang="ts">
  import type { ThemeMode } from "$lib/types/dock";

  interface Props {
    theme: ThemeMode;
    systemScheme: "light" | "dark";
    dynamicWidth: boolean;
    onSelectTheme: (mode: ThemeMode) => void;
    onChangeDynamicWidth: (enabled: boolean) => void;
  }

  let {
    theme,
    systemScheme,
    dynamicWidth,
    onSelectTheme,
    onChangeDynamicWidth,
  }: Props = $props();

  const options: readonly { id: ThemeMode; label: string }[] = [
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
    { id: "system", label: "System" },
  ];

  function handleDynamicChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    onChangeDynamicWidth(target.checked);
  }
</script>

<div class="flex h-full w-full flex-col justify-center gap-2.5 px-6 py-3.5">
  <div class="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-4 py-2.5">
    <div class="min-w-0 space-y-0.5">
      <h2 class="text-[13px] leading-tight font-medium text-fg">
        Theme
      </h2>
      <p class="truncate text-[11px] leading-tight text-fg-subtle">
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
      {#each options as option (option.id)}
        {@const selected = theme === option.id}
        <button
          type="button"
          role="radio"
          aria-checked={selected}
          class={`flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-[11px] leading-none font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg ${
            selected
              ? "bg-accent text-accent-fg"
              : "text-fg-muted hover:bg-surface-hover hover:text-fg"
          }`}
          onclick={() => onSelectTheme(option.id)}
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

  <label
    for="dynamic-width-switch"
    class="flex cursor-pointer items-center justify-between gap-4 rounded-xl border border-line bg-surface-subtle px-4 py-2.5"
  >
    <div class="min-w-0 space-y-0.5">
      <span class="block text-[13px] leading-tight font-medium text-fg">
        Dynamic dock width
      </span>
      <span class="block truncate text-[11px] leading-tight text-fg-subtle">
        Adapt collapsed notch width to fit active content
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
</div>
