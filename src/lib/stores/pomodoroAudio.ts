import {
  POMODORO_SOUND_LIMITS,
  presetPlaybackDurationMs,
  type PomodoroSoundPreset,
} from "$lib/types/pomodoro";

export interface DecodedCustomAudio {
  durationMs: number;
  peaks: number[];
}

interface ActivePlayback {
  stop: () => void;
}

function extractWaveformPeaks(buffer: AudioBuffer, barCount: number): number[] {
  const channel = buffer.getChannelData(0);
  if (channel.length === 0 || barCount <= 0) {
    return Array.from({ length: barCount }, () => 0.25);
  }
  const blockSize = Math.max(1, Math.floor(channel.length / barCount));
  const raw: number[] = [];
  let maxPeak = 0;

  for (let bar = 0; bar < barCount; bar++) {
    const start = bar * blockSize;
    const end = Math.min(channel.length, start + blockSize);
    const step = Math.max(1, Math.floor((end - start) / 64));
    let sumSq = 0;
    let count = 0;
    for (let i = start; i < end; i += step) {
      const sample = channel[i];
      sumSq += sample * sample;
      count++;
    }
    const rms = count > 0 ? Math.sqrt(sumSq / count) : 0;
    raw.push(rms);
    if (rms > maxPeak) {
      maxPeak = rms;
    }
  }

  if (maxPeak <= 0.0001) {
    return Array.from({ length: barCount }, () => 0.2);
  }

  return raw.map((value) => {
    const normalized = Math.pow(value / maxPeak, 0.72);
    return Math.min(1, Math.max(0.14, normalized));
  });
}

export function createPomodoroAudioEngine() {
  let audioContext: AudioContext | null = null;
  let customBuffer: AudioBuffer | null = null;
  let customPeaks: number[] = [];
  let activePlayback: ActivePlayback | null = null;

  function ensureContext(): AudioContext | null {
    if (typeof window === "undefined") {
      return null;
    }
    if (!audioContext) {
      audioContext = new window.AudioContext();
    }
    return audioContext;
  }

  async function prepare(): Promise<AudioContext | null> {
    const context = ensureContext();
    if (!context) {
      return null;
    }
    if (context.state === "suspended") {
      await context.resume().catch(() => {});
    }
    return context;
  }

  function stop() {
    if (activePlayback) {
      const current = activePlayback;
      activePlayback = null;
      current.stop();
    }
  }

  async function decodeCustomBuffer(
    bytes: ArrayBuffer
  ): Promise<DecodedCustomAudio> {
    const context = ensureContext();
    if (!context) {
      throw new Error("Audio playback is unavailable.");
    }
    const copy = bytes.slice(0);
    const decoded = await context
      .decodeAudioData(copy)
      .catch(() => {
        throw new Error("Unable to decode the selected audio file.");
      });

    const durationMs = Math.round(decoded.duration * 1000);
    if (
      !Number.isFinite(durationMs) ||
      durationMs < POMODORO_SOUND_LIMITS.minAudioDurationMs
    ) {
      throw new Error("Audio file is too short (minimum 0.5 seconds).");
    }
    if (durationMs > POMODORO_SOUND_LIMITS.maxAudioDurationMs) {
      throw new Error("Audio file must be 5 minutes or shorter.");
    }

    const peaks = extractWaveformPeaks(
      decoded,
      POMODORO_SOUND_LIMITS.waveformBars
    );
    customBuffer = decoded;
    customPeaks = peaks;
    return { durationMs, peaks };
  }

  function clearCustomBuffer() {
    customBuffer = null;
    customPeaks = [];
  }

  function playPreset(
    preset: Exclude<PomodoroSoundPreset, "custom">,
    volumePercent: number,
    onEnded?: () => void
  ): boolean {
    stop();
    const context = ensureContext();
    if (!context || context.state !== "running") {
      return false;
    }

    const volume = Math.min(1, Math.max(0, volumePercent / 100));
    if (volume <= 0) {
      return false;
    }

    const start = context.currentTime;
    const masterGain = context.createGain();
    masterGain.gain.setValueAtTime(1, start);
    masterGain.connect(context.destination);

    const oscillators: OscillatorNode[] = [];
    const durationMs = presetPlaybackDurationMs(preset);

    const scheduleTone = (
      freq: number,
      offsetSec: number,
      lengthSec: number,
      peakGain: number,
      type: OscillatorType = "sine"
    ) => {
      const toneStart = start + offsetSec;
      const gain = context.createGain();
      gain.gain.setValueAtTime(0.0001, toneStart);
      gain.gain.linearRampToValueAtTime(peakGain * volume, toneStart + 0.018);
      gain.gain.exponentialRampToValueAtTime(0.0001, toneStart + lengthSec);
      gain.connect(masterGain);

      const osc = context.createOscillator();
      osc.type = type;
      osc.frequency.setValueAtTime(freq, toneStart);
      osc.connect(gain);
      osc.start(toneStart);
      osc.stop(toneStart + lengthSec + 0.03);
      oscillators.push(osc);
    };

    if (preset === "bell") {
      scheduleTone(784, 0, 1.45, 0.14, "sine");
      scheduleTone(1568, 0, 0.95, 0.055, "sine");
      scheduleTone(2352, 0, 0.55, 0.025, "triangle");
    } else if (preset === "marimba") {
      scheduleTone(523.25, 0, 0.34, 0.15, "triangle");
      scheduleTone(659.25, 0.14, 0.36, 0.15, "triangle");
      scheduleTone(783.99, 0.28, 0.52, 0.16, "triangle");
      scheduleTone(1046.5, 0.44, 0.72, 0.13, "sine");
    } else if (preset === "pulse") {
      scheduleTone(698.46, 0, 0.24, 0.14, "sine");
      scheduleTone(698.46, 0.32, 0.24, 0.14, "sine");
      scheduleTone(880, 0.68, 0.34, 0.15, "sine");
      scheduleTone(880, 1.12, 0.48, 0.15, "sine");
    } else {
      scheduleTone(660, 0, 0.34, 0.13, "sine");
      scheduleTone(880, 0.18, 0.65, 0.14, "sine");
    }

    let ended = false;
    const finishTimer = window.setTimeout(() => {
      if (ended) {
        return;
      }
      ended = true;
      activePlayback = null;
      onEnded?.();
    }, durationMs);

    activePlayback = {
      stop: () => {
        if (ended) {
          return;
        }
        ended = true;
        window.clearTimeout(finishTimer);
        const now = context.currentTime;
        masterGain.gain.cancelScheduledValues(now);
        masterGain.gain.setValueAtTime(masterGain.gain.value, now);
        masterGain.gain.linearRampToValueAtTime(0.0001, now + 0.05);
        window.setTimeout(() => {
          for (const osc of oscillators) {
            try {
              osc.stop();
            } catch {}
          }
          masterGain.disconnect();
        }, 70);
      },
    };

    return true;
  }

  function playCustomClip(
    startMs: number,
    durationMs: number,
    volumePercent: number,
    onProgress?: (ratio: number) => void,
    onEnded?: () => void
  ): boolean {
    stop();
    const context = ensureContext();
    if (!context || context.state !== "running" || !customBuffer) {
      return false;
    }

    const volume = Math.min(1, Math.max(0, volumePercent / 100));
    if (volume <= 0) {
      return false;
    }

    const totalSec = customBuffer.duration;
    const offsetSec = Math.min(Math.max(0, startMs / 1000), Math.max(0, totalSec - 0.1));
    const maxPlayableSec = Math.max(0.1, totalSec - offsetSec);
    const playSec = Math.min(Math.max(0.1, durationMs / 1000), maxPlayableSec);

    const now = context.currentTime;
    const gain = context.createGain();
    const fadeInSec = Math.min(0.12, playSec * 0.2);
    const fadeOutSec = Math.min(0.35, playSec * 0.3);

    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(volume, now + fadeInSec);
    gain.gain.setValueAtTime(volume, Math.max(now + fadeInSec, now + playSec - fadeOutSec));
    gain.gain.linearRampToValueAtTime(0.0001, now + playSec);
    gain.connect(context.destination);

    const source = context.createBufferSource();
    source.buffer = customBuffer;
    source.connect(gain);
    source.start(now, offsetSec, playSec);

    let ended = false;
    let rafId = 0;
    const startedAtPerf = performance.now();
    const playMs = playSec * 1000;

    const tickProgress = () => {
      if (ended) {
        return;
      }
      const elapsed = performance.now() - startedAtPerf;
      const ratio = Math.min(1, Math.max(0, elapsed / playMs));
      onProgress?.(ratio);
      if (ratio < 1) {
        rafId = window.requestAnimationFrame(tickProgress);
      }
    };
    rafId = window.requestAnimationFrame(tickProgress);

    const finishTimer = window.setTimeout(() => {
      if (ended) {
        return;
      }
      ended = true;
      window.cancelAnimationFrame(rafId);
      onProgress?.(1);
      activePlayback = null;
      gain.disconnect();
      onEnded?.();
    }, playMs + 30);

    activePlayback = {
      stop: () => {
        if (ended) {
          return;
        }
        ended = true;
        window.cancelAnimationFrame(rafId);
        window.clearTimeout(finishTimer);
        const stopAt = context.currentTime;
        gain.gain.cancelScheduledValues(stopAt);
        gain.gain.setValueAtTime(gain.gain.value, stopAt);
        gain.gain.linearRampToValueAtTime(0.0001, stopAt + 0.05);
        window.setTimeout(() => {
          try {
            source.stop();
          } catch {}
          gain.disconnect();
        }, 70);
      },
    };

    return true;
  }

  return {
    get hasCustomBuffer() {
      return customBuffer !== null;
    },
    get customPeaks() {
      return customPeaks;
    },
    prepare,
    stop,
    decodeCustomBuffer,
    clearCustomBuffer,
    playPreset,
    playCustomClip,
  };
}
