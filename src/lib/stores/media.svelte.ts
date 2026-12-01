import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EMPTY_MEDIA_STATE,
  PREVIEW_TRACKS,
  type MediaState,
} from "$lib/types/media";

export type PreviewMediaMode = "playing" | "paused" | "idle";

export function createMediaController(isTauriRuntime: boolean) {
  let previewIndex = $state(0);
  let media = $state<MediaState>(
    isTauriRuntime
      ? { ...EMPTY_MEDIA_STATE }
      : { ...PREVIEW_TRACKS[0], lastUpdatedMs: Date.now() }
  );
  let displayPositionMs = $state(
    isTauriRuntime ? 0 : PREVIEW_TRACKS[0].positionMs
  );
  let isSeeking = $state(false);
  let seekDraftMs = $state(0);

  function computeInterpolatedPosition(snapshot: MediaState): number {
    if (!snapshot.active) {
      return 0;
    }
    let next = snapshot.positionMs;
    if (snapshot.isPlaying && snapshot.lastUpdatedMs > 0) {
      const elapsed = Math.max(0, Date.now() - snapshot.lastUpdatedMs);
      next += elapsed;
    }
    if (snapshot.durationMs > 0) {
      return Math.min(snapshot.durationMs, Math.max(0, next));
    }
    return Math.max(0, next);
  }

  function applySnapshot(snapshot: MediaState) {
    media = snapshot;
    if (!isSeeking) {
      displayPositionMs = computeInterpolatedPosition(snapshot);
    }
  }

  function mount(): () => void {
    let unlistenMedia: (() => void) | undefined;
    let disposed = false;

    if (isTauriRuntime) {
      invoke<MediaState>("get_media_state")
        .then((initial) => {
          if (!disposed) {
            applySnapshot(initial);
          }
        })
        .catch(() => {});

      listen<MediaState>("media-state", (event) => {
        if (!disposed) {
          applySnapshot(event.payload);
        }
      })
        .then((unlisten) => {
          if (disposed) {
            unlisten();
          } else {
            unlistenMedia = unlisten;
          }
        })
        .catch(() => {});
    }

    const timer = window.setInterval(() => {
      if (!media.active || !media.isPlaying || isSeeking) {
        return;
      }
      displayPositionMs = computeInterpolatedPosition(media);
    }, 250);

    return () => {
      disposed = true;
      window.clearInterval(timer);
      unlistenMedia?.();
    };
  }

  async function togglePlayPause() {
    if (!media.active || !media.canPlayPause) {
      return;
    }
    if (!isTauriRuntime) {
      const currentPos = computeInterpolatedPosition(media);
      const nextPlaying = !media.isPlaying;
      applySnapshot({
        ...media,
        isPlaying: nextPlaying,
        status: nextPlaying ? "playing" : "paused",
        positionMs: currentPos,
        lastUpdatedMs: Date.now(),
      });
      return;
    }
    await invoke("media_toggle_play_pause").catch(() => {});
  }

  async function next() {
    if (!media.active || !media.canNext) {
      return;
    }
    if (!isTauriRuntime) {
      previewIndex = (previewIndex + 1) % PREVIEW_TRACKS.length;
      applySnapshot({
        ...PREVIEW_TRACKS[previewIndex],
        positionMs: 0,
        lastUpdatedMs: Date.now(),
      });
      return;
    }
    await invoke("media_next").catch(() => {});
  }

  async function previous() {
    if (!media.active || !media.canPrevious) {
      return;
    }
    if (!isTauriRuntime) {
      previewIndex =
        (previewIndex - 1 + PREVIEW_TRACKS.length) % PREVIEW_TRACKS.length;
      applySnapshot({
        ...PREVIEW_TRACKS[previewIndex],
        positionMs: 0,
        lastUpdatedMs: Date.now(),
      });
      return;
    }
    await invoke("media_previous").catch(() => {});
  }

  function previewSeek(positionMs: number) {
    isSeeking = true;
    seekDraftMs = positionMs;
  }

  async function commitSeek(positionMs: number) {
    const clamped = Math.max(0, Math.min(media.durationMs, Math.round(positionMs)));
    isSeeking = false;
    displayPositionMs = clamped;
    media = {
      ...media,
      positionMs: clamped,
      lastUpdatedMs: Date.now(),
    };
    if (!isTauriRuntime) {
      return;
    }
    await invoke("media_seek", { positionMs: clamped }).catch(() => {});
  }

  function setPreviewMode(mode: PreviewMediaMode) {
    if (isTauriRuntime) {
      return;
    }
    if (mode === "idle") {
      applySnapshot({ ...EMPTY_MEDIA_STATE });
      return;
    }
    const base = media.active ? media : PREVIEW_TRACKS[previewIndex];
    const currentPos = media.active
      ? computeInterpolatedPosition(media)
      : base.positionMs;
    applySnapshot({
      ...base,
      active: true,
      isPlaying: mode === "playing",
      status: mode,
      positionMs: currentPos,
      lastUpdatedMs: Date.now(),
    });
  }

  return {
    get state() {
      return media;
    },
    get currentPositionMs() {
      return isSeeking ? seekDraftMs : displayPositionMs;
    },
    get progressPercent() {
      if (!media.active || media.durationMs <= 0) {
        return 0;
      }
      const pos = isSeeking ? seekDraftMs : displayPositionMs;
      return Math.min(100, Math.max(0, (pos / media.durationMs) * 100));
    },
    mount,
    togglePlayPause,
    next,
    previous,
    previewSeek,
    commitSeek,
    setPreviewMode,
  };
}
