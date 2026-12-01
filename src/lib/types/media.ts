export interface MediaState {
  active: boolean;
  isPlaying: boolean;
  status: string;
  title: string;
  artist: string;
  album: string;
  sourceApp: string;
  thumbnail: string | null;
  positionMs: number;
  durationMs: number;
  lastUpdatedMs: number;
  canPlayPause: boolean;
  canNext: boolean;
  canPrevious: boolean;
  canSeek: boolean;
}

export const EMPTY_MEDIA_STATE: MediaState = {
  active: false,
  isPlaying: false,
  status: "closed",
  title: "",
  artist: "",
  album: "",
  sourceApp: "",
  thumbnail: null,
  positionMs: 0,
  durationMs: 0,
  lastUpdatedMs: 0,
  canPlayPause: false,
  canNext: false,
  canPrevious: false,
  canSeek: false,
};

export const PREVIEW_TRACKS: MediaState[] = [
  {
    active: true,
    isPlaying: true,
    status: "playing",
    title: "Midnight City",
    artist: "M83",
    album: "Hurry Up, We're Dreaming",
    sourceApp: "Spotify",
    thumbnail: null,
    positionMs: 68_000,
    durationMs: 243_000,
    lastUpdatedMs: 0,
    canPlayPause: true,
    canNext: true,
    canPrevious: true,
    canSeek: true,
  },
  {
    active: true,
    isPlaying: true,
    status: "playing",
    title: "Resonance",
    artist: "HOME",
    album: "Odyssey",
    sourceApp: "Chrome",
    thumbnail: null,
    positionMs: 42_000,
    durationMs: 212_000,
    lastUpdatedMs: 0,
    canPlayPause: true,
    canNext: true,
    canPrevious: true,
    canSeek: true,
  },
];

export function formatMediaTime(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const paddedSeconds = String(seconds).padStart(2, "0");

  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${paddedSeconds}`;
  }
  return `${minutes}:${paddedSeconds}`;
}
