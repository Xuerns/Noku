<script lang="ts">
  interface Props {
    text: string;
    onNaturalWidth?: (width: number) => void;
  }

  let { text, onNaturalWidth }: Props = $props();

  let mirrorEl = $state<HTMLDivElement | null>(null);

  $effect(() => {
    void text;
    if (!mirrorEl || !onNaturalWidth) {
      return;
    }
    const width = mirrorEl.offsetWidth;
    if (width > 0) {
      onNaturalWidth(width);
    }
  });
</script>

<div class="relative flex h-full w-full items-center justify-center gap-1.5 px-4">
  <svg
    class="size-3.5 shrink-0 text-fg"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2.2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M20 6 9 17l-5-5" />
  </svg>
  <span class="truncate text-[11px] leading-none font-medium text-fg">
    {text}
  </span>

  <div
    bind:this={mirrorEl}
    aria-hidden="true"
    class="pointer-events-none invisible absolute top-0 left-0 inline-flex h-8 w-max items-center justify-center gap-1.5 px-4"
  >
    <span class="size-3.5 shrink-0"></span>
    <span class="text-[11px] leading-none font-medium">{text}</span>
  </div>
</div>
