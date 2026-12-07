<script lang="ts">
  import { onMount } from "svelte";
  import { MASCOT } from "$lib/assets/mascot";

  interface Props {
    lowBattery?: boolean;
    batteryPercent?: number | null;
    showMascot?: boolean;
    onNaturalWidth?: (width: number) => void;
  }

  let {
    lowBattery = false,
    batteryPercent = null,
    showMascot = true,
    onNaturalWidth,
  }: Props = $props();

  let now = $state(new Date());
  let mirrorEl = $state<HTMLDivElement | null>(null);

  let timeText = $derived(
    now.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    })
  );

  let batteryText = $derived(
    lowBattery && batteryPercent !== null ? `${batteryPercent}%` : null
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
    void lowBattery;
    void batteryText;
    void showMascot;
    if (!mirrorEl || !onNaturalWidth) {
      return;
    }
    const width = mirrorEl.offsetWidth;
    if (width > 0) {
      onNaturalWidth(width);
    }
  });
</script>

<div
  class={`relative flex h-full w-full items-center justify-center gap-2 ${
    showMascot ? "pl-3 pr-4" : "px-4"
  }`}
>
  {#if showMascot}
    {#if lowBattery}
      <img
        src={MASCOT["tired-compact"]}
        alt=""
        aria-hidden="true"
        class="h-[21px] w-[32px] shrink-0 -translate-y-[0.5px] select-none object-contain"
        draggable="false"
      />
    {:else}
      <picture class="flex h-[21px] w-[30px] shrink-0 -translate-y-[0.5px] items-center justify-center">
        <source
          srcset={MASCOT["peek-happy"]}
          media="(prefers-reduced-motion: reduce)"
        />
        <img
          src={MASCOT["peek-happy-anim"]}
          alt=""
          aria-hidden="true"
          class="h-[21px] w-[30px] select-none object-contain"
          draggable="false"
        />
      </picture>
    {/if}
  {/if}

  {#if batteryText}
    <span class="font-mono text-[11px] leading-none font-semibold tabular-nums text-accent">
      {batteryText}
    </span>
  {/if}

  <span class="font-mono text-[13px] leading-none font-bold tabular-nums tracking-[0.03em] text-fg">
    {timeText}
  </span>

  <div
    bind:this={mirrorEl}
    aria-hidden="true"
    class={`pointer-events-none invisible absolute top-0 left-0 inline-flex h-8 w-max items-center justify-center gap-2 ${
      showMascot ? "pl-3 pr-4" : "px-4"
    }`}
  >
    {#if showMascot}
      <span class={lowBattery ? "block h-[21px] w-[32px] shrink-0" : "block h-[21px] w-[30px] shrink-0"}></span>
    {/if}
    {#if batteryText}
      <span class="font-mono text-[11px] leading-none font-semibold tabular-nums">
        {batteryText}
      </span>
    {/if}
    <span class="font-mono text-[13px] leading-none font-bold tabular-nums tracking-[0.03em]">
      {timeText}
    </span>
  </div>
</div>
