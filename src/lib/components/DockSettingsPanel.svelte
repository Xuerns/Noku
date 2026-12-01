<script lang="ts">
  import type { ThemeMode } from "$lib/types/dock";

  interface Props {
    theme: ThemeMode;
    systemScheme: "light" | "dark";
    onSelectTheme: (mode: ThemeMode) => void;
  }

  let { theme, systemScheme, onSelectTheme }: Props = $props();

  const options: readonly { id: ThemeMode; label: string }[] = [
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
    { id: "system", label: "System" },
  ];
</script>

<div class="flex h-full w-full flex-col justify-center gap-3 px-6 py-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-[13px] font-semibold tracking-[-0.01em] text-fg">
      Theme
    </h2>
    <p class="text-[11px] text-fg-subtle">
      {theme === "system"
        ? `Following system (${systemScheme})`
        : `Pinned to ${theme}`}
    </p>
  </div>

  <div
    role="radiogroup"
    aria-label="Dock theme"
    class="grid grid-cols-3 gap-2.5"
  >
    {#each options as option (option.id)}
      {@const selected = theme === option.id}
      <button
        type="button"
        role="radio"
        aria-checked={selected}
        class={`flex flex-col items-start justify-between gap-3 rounded-xl border px-3.5 py-3 text-left transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg ${
          selected
            ? "border-line-strong bg-accent text-accent-fg"
            : "border-line bg-surface-subtle text-fg-muted hover:bg-surface-hover hover:text-fg"
        }`}
        onclick={() => onSelectTheme(option.id)}
      >
        {#if option.id === "light"}
          <svg
            class="size-4 shrink-0"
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
            class="size-4 shrink-0"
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
            class="size-4 shrink-0"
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

        <div class="space-y-0.5">
          <span class="block text-[12px] leading-none font-medium">
            {option.label}
          </span>
          <span
            class={`block text-[10px] leading-none ${
              selected ? "opacity-75" : "text-fg-subtle"
            }`}
          >
            {#if option.id === "system"}
              Currently {systemScheme}
            {:else if option.id === "light"}
              Bright matte
            {:else}
              Deep matte
            {/if}
          </span>
        </div>
      </button>
    {/each}
  </div>
</div>
