<script lang="ts">
  import {
    POMODORO_BOUNDS,
    type PomodoroSettings,
  } from "$lib/types/pomodoro";

  interface Props {
    settings: PomodoroSettings;
    interactive: boolean;
    errorMessage?: string | null;
    onUpdate: (settings: PomodoroSettings) => void;
  }

  let {
    settings,
    interactive,
    errorMessage = null,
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

<div class="border-t border-line px-6 py-2.5">
  <div class="flex items-stretch gap-5">
    <div
      role="group"
      aria-label="Timer durations"
      class="grid min-w-0 flex-1 grid-cols-4 gap-3"
    >
      {#each fields as field (field.key)}
        <div class="min-w-0">
          <div class="flex items-baseline justify-between gap-1.5">
            <span class="truncate text-[10.5px] leading-none text-fg-muted">
              {field.label}
            </span>
            <span class="shrink-0 text-[9px] leading-none text-fg-subtle">
              {field.suffix}
            </span>
          </div>

          <div class="mt-1 flex h-7 items-stretch overflow-hidden rounded-lg border border-line bg-dock">
            <button
              type="button"
              class="flex w-6 shrink-0 items-center justify-center text-[13px] leading-none text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-fg disabled:cursor-default disabled:opacity-40"
              disabled={!interactive || settings[field.key] <= field.min}
              aria-label={`Decrease ${field.label.toLowerCase()}`}
              onclick={() => adjustField(field, -1)}
            >
              −
            </button>

            <input
              type="text"
              inputmode="numeric"
              pattern="[0-9]*"
              maxlength={3}
              spellcheck="false"
              autocomplete="off"
              class="min-w-0 flex-1 border-x border-line bg-transparent px-1 text-center font-mono text-[11px] leading-none tabular-nums text-fg focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-fg disabled:cursor-default disabled:opacity-50"
              value={settings[field.key]}
              disabled={!interactive}
              aria-label={field.label}
              onchange={(event) => handleNumberChange(field, event)}
              onkeydown={(event) => handleNumberKeydown(field, event)}
              onfocus={(event) => event.currentTarget.select()}
            />

            <button
              type="button"
              class="flex w-6 shrink-0 items-center justify-center text-[13px] leading-none text-fg-muted transition-colors duration-150 hover:not-disabled:bg-surface-hover hover:not-disabled:text-fg focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-fg disabled:cursor-default disabled:opacity-40"
              disabled={!interactive || settings[field.key] >= field.max}
              aria-label={`Increase ${field.label.toLowerCase()}`}
              onclick={() => adjustField(field, 1)}
            >
              +
            </button>
          </div>
        </div>
      {/each}
    </div>

    <div class="w-px shrink-0 bg-line" aria-hidden="true"></div>

    <div class="flex w-48 shrink-0 flex-col justify-center gap-1.5">
      <label
        for="pomodoro-sound-switch"
        class="flex cursor-pointer items-center justify-between gap-2"
      >
        <span class="text-[10.5px] leading-none text-fg-muted">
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

      <div class="flex items-center gap-2">
        <span class="shrink-0 text-[9.5px] leading-none text-fg-subtle">
          Volume
        </span>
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
        <span class="w-6 shrink-0 text-right font-mono text-[10px] leading-none tabular-nums text-fg-subtle">
          {volumeDraft}
        </span>
      </div>
    </div>
  </div>

  {#if errorMessage}
    <p class="mt-2 truncate text-[10px] leading-none text-fg-muted" title={errorMessage}>
      {errorMessage}
    </p>
  {/if}
</div>
