import { invoke } from "@tauri-apps/api/core";

export interface PowerStatus {
  hasBattery: boolean;
  onBattery: boolean;
  percent: number | null;
  isLow: boolean;
}

const DEFAULT_POWER_STATUS: PowerStatus = {
  hasBattery: false,
  onBattery: false,
  percent: null,
  isLow: false,
};

const POLL_INTERVAL_MS = 60_000;

export function createPowerController(isTauriRuntime: boolean) {
  let status = $state<PowerStatus>(DEFAULT_POWER_STATUS);
  let previewLow = $state(false);

  async function refresh() {
    if (!isTauriRuntime) {
      return;
    }
    try {
      const next = await invoke<PowerStatus>("get_power_status");
      status = next;
    } catch {}
  }

  function setPreviewLowBattery(enabled: boolean) {
    previewLow = enabled;
    if (!isTauriRuntime) {
      status = enabled
        ? { hasBattery: true, onBattery: true, percent: 15, isLow: true }
        : DEFAULT_POWER_STATUS;
    }
  }

  function mount(): () => void {
    if (!isTauriRuntime || typeof window === "undefined") {
      return () => {};
    }
    refresh();
    const timer = window.setInterval(refresh, POLL_INTERVAL_MS);
    return () => {
      window.clearInterval(timer);
    };
  }

  return {
    get status() {
      return status;
    },
    get isLow() {
      return status.isLow;
    },
    get percent() {
      return status.percent;
    },
    get previewLow() {
      return previewLow;
    },
    setPreviewLowBattery,
    mount,
  };
}
