<script lang="ts">
  import { onMount } from "svelte";
  import { DOCK_TABS, type DockTabId } from "$lib/types/dock";

  interface Props {
    activeTab: DockTabId;
    onSelect: (tab: DockTabId) => void;
  }

  let { activeTab, onSelect }: Props = $props();

  let now = $state(new Date());
  let tabRefs: Partial<Record<DockTabId, HTMLButtonElement | null>> = {};

  let timeText = $derived(
    now.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    })
  );

  let dateText = $derived(
    now.toLocaleDateString("en-US", {
      weekday: "short",
      month: "short",
      day: "numeric",
    })
  );

  onMount(() => {
    const timer = window.setInterval(() => {
      now = new Date();
    }, 15_000);

    return () => {
      window.clearInterval(timer);
    };
  });

  function focusAndSelect(index: number) {
    const nextTab = DOCK_TABS[index];
    if (!nextTab) {
      return;
    }
    onSelect(nextTab.id);
    tabRefs[nextTab.id]?.focus();
  }

  function handleKeydown(event: KeyboardEvent) {
    const currentIndex = DOCK_TABS.findIndex((tab) => tab.id === activeTab);
    if (currentIndex === -1) {
      return;
    }

    if (event.key === "ArrowRight") {
      event.preventDefault();
      focusAndSelect((currentIndex + 1) % DOCK_TABS.length);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      focusAndSelect((currentIndex - 1 + DOCK_TABS.length) % DOCK_TABS.length);
    } else if (event.key === "Home") {
      event.preventDefault();
      focusAndSelect(0);
    } else if (event.key === "End") {
      event.preventDefault();
      focusAndSelect(DOCK_TABS.length - 1);
    }
  }
</script>

<header class="flex h-[38px] shrink-0 items-center justify-between border-b border-line px-6">
  <div
    role="tablist"
    aria-label="Dock menu"
    class="dock-tablist relative flex h-full items-stretch gap-1"
  >
    {#each DOCK_TABS as tab (tab.id)}
      <button
        bind:this={tabRefs[tab.id]}
        type="button"
        role="tab"
        id={`dock-tab-${tab.id}`}
        aria-selected={activeTab === tab.id}
        tabindex={activeTab === tab.id ? 0 : -1}
        class="dock-tab relative flex items-center gap-1.5 px-2.5 text-[12px] font-medium tracking-[-0.01em] text-fg-muted transition-colors duration-150 hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-fg"
        onclick={() => onSelect(tab.id)}
        onkeydown={handleKeydown}
      >
        {#if tab.id === "media"}
          <svg class="size-3.5 shrink-0" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6Z" />
          </svg>
        {:else if tab.id === "convert"}
          <svg class="size-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="3" width="18" height="18" rx="2" />
            <circle cx="9" cy="9" r="1.5" />
            <path d="m21 15-4.5-4.5L6 21" />
          </svg>
        {:else if tab.id === "clipboard"}
          <svg class="size-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="8" y="2" width="8" height="4" rx="1" />
            <path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" />
          </svg>
        {:else}
          <svg class="size-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
          </svg>
        {/if}
        <span>{tab.label}</span>
      </button>
    {/each}
  </div>

  <div class="flex shrink-0 items-center gap-2 text-[11px] leading-none">
    <span class="text-fg-subtle">{dateText}</span>
    <span class="font-mono font-bold tabular-nums text-fg">{timeText}</span>
  </div>
</header>
