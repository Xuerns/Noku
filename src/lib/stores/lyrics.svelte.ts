import { invoke } from "@tauri-apps/api/core";
import {
  EMPTY_LYRICS,
  findActiveLyricIndex,
  PREVIEW_LYRICS,
  type LyricLine,
  type LyricsResponse,
} from "$lib/types/lyrics";
import type { MediaState } from "$lib/types/media";

const LYRICS_VISIBLE_STORAGE_KEY = "noku.lyrics.visible";

function readStoredShowLyrics(): boolean {
  if (typeof window === "undefined") {
    return false;
  }
  try {
    return window.localStorage.getItem(LYRICS_VISIBLE_STORAGE_KEY) === "true";
  } catch {
    return false;
  }
}

export function createLyricsController(isTauriRuntime: boolean) {
  let lyrics = $state<LyricsResponse>({ ...EMPTY_LYRICS });
  let loading = $state(false);
  let showLyrics = $state(readStoredShowLyrics());
  let lastTrackKey = "";
  let requestSeq = 0;

  function trackKeyOf(media: MediaState): string {
    if (!media.active || !media.title.trim()) {
      return "";
    }
    return `${media.artist.trim()}|${media.title.trim()}|${Math.floor(media.durationMs / 1000)}`;
  }

  function syncTrack(media: MediaState) {
    const key = trackKeyOf(media);
    if (key === lastTrackKey) {
      return;
    }
    lastTrackKey = key;
    requestSeq += 1;
    const currentSeq = requestSeq;

    if (!key) {
      lyrics = { ...EMPTY_LYRICS };
      loading = false;
      return;
    }

    if (!isTauriRuntime) {
      lyrics = { ...PREVIEW_LYRICS };
      loading = false;
      return;
    }

    loading = true;
    lyrics = { ...EMPTY_LYRICS };

    invoke<LyricsResponse>("get_track_lyrics", {
      query: {
        title: media.title,
        artist: media.artist,
        album: media.album,
        durationMs: media.durationMs,
      },
    })
      .then((result) => {
        if (currentSeq === requestSeq) {
          lyrics = result;
          loading = false;
        }
      })
      .catch(() => {
        if (currentSeq === requestSeq) {
          lyrics = { ...EMPTY_LYRICS };
          loading = false;
        }
      });
  }

  function toggleLyrics() {
    showLyrics = !showLyrics;
    if (typeof window === "undefined") {
      return;
    }
    try {
      window.localStorage.setItem(LYRICS_VISIBLE_STORAGE_KEY, String(showLyrics));
    } catch {}
  }

  function mount(): () => void {
    if (typeof window === "undefined") {
      return () => {};
    }
    const handleStorage = (event: StorageEvent) => {
      if (event.key === LYRICS_VISIBLE_STORAGE_KEY) {
        showLyrics = readStoredShowLyrics();
      }
    };
    window.addEventListener("storage", handleStorage);
    return () => {
      window.removeEventListener("storage", handleStorage);
    };
  }

  function activeLineIndex(positionMs: number): number {
    if (!lyrics.synced) {
      return -1;
    }
    return findActiveLyricIndex(lyrics.lines, positionMs);
  }

  function activeLineText(positionMs: number): string | null {
    const idx = activeLineIndex(positionMs);
    if (idx < 0) {
      return null;
    }
    const text = lyrics.lines[idx]?.text.trim();
    return text ? text : null;
  }

  function visibleLines(positionMs: number): {
    prev: LyricLine | null;
    current: LyricLine | null;
    next: LyricLine | null;
  } {
    if (!lyrics.synced || lyrics.lines.length === 0) {
      return { prev: null, current: null, next: null };
    }
    const idx = activeLineIndex(positionMs);
    if (idx < 0) {
      return {
        prev: null,
        current: null,
        next: lyrics.lines[0] ?? null,
      };
    }
    return {
      prev: idx > 0 ? lyrics.lines[idx - 1] : null,
      current: lyrics.lines[idx] ?? null,
      next: idx + 1 < lyrics.lines.length ? lyrics.lines[idx + 1] : null,
    };
  }

  return {
    get state() {
      return lyrics;
    },
    get loading() {
      return loading;
    },
    get showLyrics() {
      return showLyrics;
    },
    syncTrack,
    toggleLyrics,
    activeLineIndex,
    activeLineText,
    visibleLines,
    mount,
  };
}
