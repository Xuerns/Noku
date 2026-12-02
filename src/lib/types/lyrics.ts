export interface LyricLine {
  timeMs: number;
  text: string;
}

export interface LyricsResponse {
  found: boolean;
  instrumental: boolean;
  synced: boolean;
  lines: LyricLine[];
  plainLines: string[];
}

export const EMPTY_LYRICS: LyricsResponse = {
  found: false,
  instrumental: false,
  synced: false,
  lines: [],
  plainLines: [],
};

export const PREVIEW_LYRICS: LyricsResponse = {
  found: true,
  instrumental: false,
  synced: true,
  lines: [
    { timeMs: 0, text: "City lights fading past the window glass" },
    { timeMs: 38_000, text: "Tape reels spinning through the quiet night" },
    { timeMs: 52_000, text: "Holding every signal till the morning comes" },
    { timeMs: 68_000, text: "Soft static drifting across the skyline" },
    { timeMs: 84_000, text: "Every heartbeat synced to the midnight groove" },
    { timeMs: 102_000, text: "Chasing echoes down an empty avenue" },
    { timeMs: 122_000, text: "Let the vinyl turn until the dawn breaks through" },
  ],
  plainLines: [],
};

export function findActiveLyricIndex(
  lines: readonly LyricLine[],
  positionMs: number
): number {
  if (lines.length === 0) {
    return -1;
  }
  let low = 0;
  let high = lines.length - 1;
  let result = -1;
  while (low <= high) {
    const mid = (low + high) >> 1;
    if (lines[mid].timeMs <= positionMs) {
      result = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }
  return result;
}
