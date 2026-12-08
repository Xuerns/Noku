import { invoke } from "@tauri-apps/api/core";
import type { MascotExpression } from "$lib/assets/mascot";

const WELCOME_COMPLETED_STORAGE_KEY = "noku.onboarding.v1.completed";
const TOTAL_WELCOME_STEPS = 3;

function readWelcomeCompleted(): boolean {
  if (typeof window === "undefined") {
    return true;
  }
  try {
    return window.localStorage.getItem(WELCOME_COMPLETED_STORAGE_KEY) === "true";
  } catch {
    return false;
  }
}

function writeWelcomeCompleted() {
  if (typeof window === "undefined") {
    return;
  }
  try {
    window.localStorage.setItem(WELCOME_COMPLETED_STORAGE_KEY, "true");
  } catch {}
}

export function createWelcomeController(
  isTauriRuntime: boolean,
  onExpandRequest?: () => void,
  isPrimaryWindow = true
) {
  let active = $state<boolean>(isPrimaryWindow && !readWelcomeCompleted());
  let step = $state<number>(0);
  let styleInteracted = $state<boolean>(false);

  function requestOpen() {
    onExpandRequest?.();
    if (isTauriRuntime) {
      invoke("set_dock_pinned", { pinned: true }).catch(() => {});
      invoke("set_dock_expanded", { expanded: true }).catch(() => {});
    }
  }

  function next() {
    if (step < TOTAL_WELCOME_STEPS - 1) {
      step += 1;
      return;
    }
    complete();
  }

  function previous() {
    if (step > 0) {
      step -= 1;
    }
  }

  function goToStep(index: number) {
    step = Math.max(0, Math.min(TOTAL_WELCOME_STEPS - 1, index));
  }

  function markStyleInteracted() {
    styleInteracted = true;
  }

  function complete() {
    writeWelcomeCompleted();
    active = false;
    step = 0;
    styleInteracted = false;
  }

  function replay() {
    step = 0;
    styleInteracted = false;
    active = true;
    requestOpen();
  }

  function expressionFor(autostartEnabled: boolean): MascotExpression {
    if (step === 0) {
      return "peek-happy-anim";
    }
    if (step === 1) {
      return styleInteracted ? "sparkling-joy" : "idea";
    }
    return autostartEnabled ? "hugging-heart" : "cheering";
  }

  function mount(): () => void {
    if (active) {
      requestOpen();
    }
    if (typeof window === "undefined") {
      return () => {};
    }
    const handleStorage = (event: StorageEvent) => {
      if (event.key === WELCOME_COMPLETED_STORAGE_KEY && readWelcomeCompleted()) {
        active = false;
        step = 0;
        styleInteracted = false;
      }
    };
    window.addEventListener("storage", handleStorage);
    return () => {
      window.removeEventListener("storage", handleStorage);
    };
  }

  return {
    get active() {
      return active;
    },
    get step() {
      return step;
    },
    get totalSteps() {
      return TOTAL_WELCOME_STEPS;
    },
    expressionFor,
    next,
    previous,
    goToStep,
    markStyleInteracted,
    complete,
    replay,
    mount,
  };
}
