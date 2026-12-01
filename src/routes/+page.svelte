<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";

  const isTauriRuntime =
    typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

  let expanded = $state(false);

  onMount(() => {
    if (!isTauriRuntime) {
      document.documentElement.dataset.preview = "browser";
    }

    let unlistenHover: (() => void) | undefined;

    if (isTauriRuntime) {
      listen<boolean>("dock-hover", (event) => {
        expanded = event.payload;
      }).then((unlisten) => {
        unlistenHover = unlisten;
      });
    }

    return () => {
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
</script>

<main class="pointer-events-none grid h-screen w-screen items-start justify-items-center">
  <section
    class="group dock-spring pointer-events-auto relative h-8 w-[340px] overflow-visible rounded-b-[16px] border-0 bg-dock text-dock data-[expanded=true]:h-[192px] data-[expanded=true]:w-[680px] data-[expanded=true]:rounded-b-[26px] data-[expanded=true]:bg-dock-expanded data-[expanded=true]:text-dock-expanded"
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
  </section>
</main>
