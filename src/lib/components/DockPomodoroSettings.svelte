<script lang="ts">
  import {
    POMODORO_BOUNDS,
    type PomodoroSettings,
  } from "$lib/types/pomodoro";

  interface Props {
    settings: PomodoroSettings;
    interactive: boolean;
    errorMessage?: string | null;
    timerActive: boolean;
    onBack: () => void;
    onUpdate: (settings: PomodoroSettings) => void;
  }

  let {
    settings,
    interactive,
    errorMessage = null,
    timerActive,
    onBack,
    onUpdate,
  }: Props = $props();

  type NumberField =
    | "focusMinutes"
    | "shortBreakMinutes"
    | "longBreakMinutes"
    | "sessionsBeforeLongBreak";

  interface FieldDefinition {
    key: NumberField;
    label: string;
    suffix: string;
    min: number;
    max: number;
  }

  const fields: readonly FieldDefinition[] = [
    {
      key: "focusMinutes",
      label: "Focus",
      suffix: "min",
      ...POMODORO_BOUNDS.focusMinutes,
    },
    {
      key: "shortBreakMinutes",
      label: "Short break",
      suffix: "min",
      ...POMODORO_BOUNDS.shortBreakMinutes,
    },
    {
      key: "longBreakMinutes",
      label: "Long break",
      suffix: "min",
      ...POMODORO_BOUNDS.longBreakMinutes,
    },
    {
      key: "sessionsBeforeLongBreak",
      label: "Long break after",
      suffix: "sessions",
      ...POMODORO_BOUNDS.sessionsBeforeLongBreak,
    },
  ];

  let volumeDraft = $state(0);

  $effect(() => {
    volumeDraft = settings.volume;
  });

  function withNumber(
    key: NumberField,
    value: number,
    base: PomodoroSettings
  ): PomodoroSettings {
    switch (key) {
      case "focusMinutes":
        return { ...base, focusMinutes: value };
      case "shortBreakMinutes":
        return { ...base, shortBreakMinutes: value };
      case "longBreakMinutes":
        return { ...base, longBreakMinutes: value };
      case "sessionsBeforeLongBreak":
        return { ...base, sessionsBeforeLongBreak: value };
    }
  }

  function clampField(field: FieldDefinition, value: number): number {
    return Math.min(field.max, Math.max(field.min, value));
  }

  function adjustField(field: FieldDefinition, delta: number) {
    const next = clampField(field, settings[field.key] + delta);
    if (next !== settings[field.key]) {
      onUpdate(withNumber(field.key, next, settings));
    }
  }

  function handleNumberChange(field: FieldDefinition, event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const value = Number(input.value.trim());
    if (
      !Number.isInteger(value) ||
      value < field.min ||
      value > field.max
    ) {
      input.value = String(settings[field.key]);
      return;
    }
    if (value !== settings[field.key]) {
      onUpdate(withNumber(field.key, value, settings));
    }
  }

  function handleNumberKeydown(field: FieldDefinition, event: KeyboardEvent) {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") {
      return;
    }
    event.preventDefault();
    const input = event.currentTarget as HTMLInputElement;
    const current = Number(input.value.trim());
    const base = Number.isInteger(current) ? current : settings[field.key];
    const next = clampField(
      field,
      base + (event.key === "ArrowUp" ? 1 : -1)
    );
    input.value = String(next);
    if (next !== settings[field.key]) {
      onUpdate(withNumber(field.key, next, settings));
    }
  }

  function handleSoundChange(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    onUpdate({ ...settings, soundEnabled: input.checked });
  }

  function handleVolumeInput(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    volumeDraft = Number(input.value);
  }

  function handleVolumeCommit() {
    onUpdate({ ...settings, volume: volumeDraft });
  }
</script>

<div class="flex h-full min-h-0 w-full flex-col justify-between px-6 py-3.5">
  <div class="grid grid-cols-[1fr_auto_1fr] items-center gap-3">
    <div class="justify-self-start">
      <button
        type="button"
        class="group inline-flex items-center gap-1 rounded-md py-1 pr-1.5 text-[12px] leading-none font-medium text-fg-muted transition-colors duration-150 hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg"
        aria-label="Back to timer"
        onclick={onBack}
      >
        <svg
          class="size-3.5 transition-transform duration-150 group-hover:-translate-x-0.5"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="m15 18-6-6 6-6" />
        </svg>
        Back
      </button>
    </div>

    <h2 class="text-[13px] leading-none font-semibold tracking-[-0.01em] text-fg">
      Pomodoro settings
    </h2>

    <div class="min-w-0 justify-self-end">
      {#if errorMessage}
        <p
          class="truncate text-[10.5px] leading-none text-fg-muted"
          title={errorMessage}
        >
          {errorMessage}
        </p>
      {:else if timerActive}
        <p class="truncate text-[10.5px] leading-none text-fg-subtle">
          Applies next phase
        </p>
      {/if}
    </div>
  </div>

  <div
    role="group"
    aria-label="Timer durations"
    class="grid min-w-0 grid-cols-4 gap-3"
  >
    {#each fields as field (field.key)}
      <div class="min-w-0">
        <div class="flex items-baseline justify-between gap-1.5 px-0.5">
          <span class="truncate text-[11px] leading-none font-medium text-fg-muted">
            {field.label}
          </span>
          <span class="shrink-0 text-[10px] leading-none text-fg-subtle">
            {field.suffix}
          </span>
        </div>

        <div class="mt-1.5 flex h-9 items-center rounded-xl bg-surface-subtle p-1 transition-shadow duration-150 focus-within:ring-1 focus-within:ring-accent/60">
          <button
            type="button"
            class="flex size-7 shrink-0 items-center justify-center rounded-lg text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-35"
            disabled={!interactive || settings[field.key] <= field.min}
            aria-label={`Decrease ${field.label.toLowerCase()}`}
            onclick={() => adjustField(field, -1)}
          >
            <svg
              class="size-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              aria-hidden="true"
            >
              <path d="M5 12h14" />
            </svg>
          </button>

          <input
            type="text"
            inputmode="numeric"
            pattern="[0-9]*"
            maxlength={3}
            spellcheck="false"
            autocomplete="off"
            class="min-w-0 flex-1 bg-transparent px-1 text-center font-mono text-[13px] leading-none font-semibold tabular-nums text-fg focus-visible:outline-none disabled:cursor-default disabled:opacity-50"
            value={settings[field.key]}
            disabled={!interactive}
            aria-label={field.label}
            onchange={(event) => handleNumberChange(field, event)}
            onkeydown={(event) => handleNumberKeydown(field, event)}
            onfocus={(event) => event.currentTarget.select()}
          />

          <button
            type="button"
            class="flex size-7 shrink-0 items-center justify-center rounded-lg text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-default disabled:opacity-35"
            disabled={!interactive || settings[field.key] >= field.max}
            aria-label={`Increase ${field.label.toLowerCase()}`}
            onclick={() => adjustField(field, 1)}
          >
            <svg
              class="size-3.5"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              aria-hidden="true"
            >
              <path d="M12 5v14" />
              <path d="M5 12h14" />
            </svg>
          </button>
        </div>
      </div>
    {/each}
  </div>

  <div class="flex items-center justify-between gap-6 rounded-xl bg-surface-subtle px-3.5 py-2">
    <label
      for="pomodoro-sound-switch"
      class="flex shrink-0 cursor-pointer items-center gap-3"
    >
      <span class="text-[12px] leading-none font-medium text-fg">
        Alert sound
      </span>
      <input
        id="pomodoro-sound-switch"
        type="checkbox"
        role="switch"
        class="dock-switch"
        checked={settings.soundEnabled}
        disabled={!interactive}
        onchange={handleSoundChange}
      />
    </label>

    <div class="flex min-w-0 flex-1 items-center gap-2.5">
      <svg
        class={`size-3.5 shrink-0 transition-colors duration-150 ${
          settings.soundEnabled && volumeDraft > 0
            ? "text-fg-muted"
            : "text-fg-subtle"
        }`}
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M11 5 6 9H2v6h4l5 4V5Z" />
        {#if settings.soundEnabled && volumeDraft > 0}
          <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
          {#if volumeDraft > 50}
            <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
          {/if}
        {:else}
          <path d="m22 9-6 6" />
          <path d="m16 9 6 6" />
        {/if}
      </svg>

      <input
        type="range"
        class="media-seek min-w-0 flex-1"
        style={`--slider-progress: ${volumeDraft}%;`}
        min="0"
        max="100"
        step="1"
        value={volumeDraft}
        disabled={!interactive || !settings.soundEnabled}
        aria-label="Pomodoro alert volume"
        oninput={handleVolumeInput}
        onchange={handleVolumeCommit}
      />

      <span class="w-8 shrink-0 text-right font-mono text-[11px] leading-none tabular-nums text-fg-muted">
        {volumeDraft}%
      </span>
    </div>
  </div>
</div>
