<script lang="ts">
  import { onMount } from "svelte";

  interface Props {
    onNaturalWidth?: (width: number) => void;
  }

  let { onNaturalWidth }: Props = $props();

  let now = $state(new Date());
  let mirrorEl = $state<HTMLDivElement | null>(null);

  let timeText = $derived(
    now.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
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

  $effect(() => {
    void timeText;
    if (!mirrorEl || !onNaturalWidth) {
      return;
    }
    const width = mirrorEl.offsetWidth;
    if (width > 0) {
      onNaturalWidth(width);
    }
  });
</script>

<div class="relative flex h-full w-full items-center justify-center px-5">
  <span class="font-mono text-[12px] leading-none font-bold tabular-nums tracking-[0.03em] text-fg">
    {timeText}
  </span>

  <div
    bind:this={mirrorEl}
    aria-hidden="true"
    class="pointer-events-none invisible absolute top-0 left-0 inline-flex h-8 w-max items-center justify-center px-5"
  >
    <span class="font-mono text-[12px] leading-none font-bold tabular-nums tracking-[0.03em]">
      {timeText}
    </span>
  </div>
</div>
