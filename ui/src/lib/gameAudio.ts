/**
 * Offline Web Audio reward-sound synthesizer for Grafium Games.
 *
 * Uses psychoacoustic patterns common in high-retention puzzle games
 * (Block Blast, Candy Crush, Tetris Effect, Duolingo):
 * - Major pentatonic pitch escalation for streaks and combos (never clashes,
 *   creates rising anticipation and momentum).
 * - Accelerating inter-note timing on line clears and level-ups (intervals
 *   compress into a bright harmonic climax chord).
 * - Tactile low-end transient + warm marimba/bell overtones so sounds feel
 *   crisp and gratifying on tablet speakers without harshness.
 */

const SOUND_KEY = "grafium.games.sound";

// Major pentatonic scale from C5 upward (Hz) — bright, consonant, never clashes.
export const PENTATONIC_HZ = [
  523.25, // C5
  587.33, // D5
  659.25, // E5
  783.99, // G5
  880.0,  // A5
  1046.5, // C6
  1174.66, // D6
  1318.51, // E6
  1567.98, // G6
  1760.0, // A6
  2093.0, // C7
] as const;

export interface ScheduledNote {
  freq: number;
  offsetSec: number;
  durationSec: number;
  gain: number;
  type: OscillatorType;
}

let ctx: AudioContext | null = null;
let mutedCache: boolean | null = null;

export function isGameSoundMuted(): boolean {
  if (mutedCache !== null) return mutedCache;
  try {
    mutedCache = typeof localStorage !== "undefined" && localStorage.getItem(SOUND_KEY) === "muted";
  } catch {
    mutedCache = false;
  }
  return mutedCache;
}

export function setGameSoundMuted(muted: boolean): void {
  mutedCache = muted;
  try {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(SOUND_KEY, muted ? "muted" : "on");
    }
  } catch {
    // Ignore storage errors in restricted environments.
  }
}

function getAudioContext(): AudioContext | null {
  if (isGameSoundMuted()) return null;
  if (typeof window === "undefined") return null;
  const AudioCtor = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!AudioCtor) return null;
  try {
    if (!ctx || ctx.state === "closed") {
      ctx = new AudioCtor();
    }
    if (ctx.state === "suspended") {
      void ctx.resume().catch(() => {});
    }
    return ctx;
  } catch {
    return null;
  }
}

/** Stop the audio device between games; an idle running context drains battery. */
export function suspendGameAudio(): void {
  if (ctx?.state === "running") void ctx.suspend().catch(() => {});
}

function playNotes(notes: readonly ScheduledNote[]): void {
  const audio = getAudioContext();
  if (!audio) return;
  const base = audio.currentTime + 0.005;
  for (const n of notes) {
    const osc = audio.createOscillator();
    const env = audio.createGain();
    const start = base + n.offsetSec;
    const end = start + n.durationSec;
    osc.type = n.type;
    osc.frequency.setValueAtTime(n.freq, start);
    env.gain.setValueAtTime(0.0001, start);
    env.gain.linearRampToValueAtTime(n.gain, start + Math.min(0.012, n.durationSec * 0.25));
    env.gain.exponentialRampToValueAtTime(0.0001, end);
    osc.connect(env);
    env.connect(audio.destination);
    osc.onended = () => {
      osc.disconnect();
      env.disconnect();
    };
    osc.start(start);
    osc.stop(end + 0.01);
  }
}

function playPitchSweep(
  startHz: number,
  endHz: number,
  durationSec: number,
  gainPeak: number,
  type: OscillatorType = "sine",
  offsetSec = 0,
): void {
  const audio = getAudioContext();
  if (!audio) return;
  const start = audio.currentTime + 0.005 + offsetSec;
  const end = start + durationSec;
  const osc = audio.createOscillator();
  const env = audio.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(startHz, start);
  osc.frequency.exponentialRampToValueAtTime(Math.max(20, endHz), end);
  env.gain.setValueAtTime(0.0001, start);
  env.gain.linearRampToValueAtTime(gainPeak, start + Math.min(0.008, durationSec * 0.25));
  env.gain.exponentialRampToValueAtTime(0.0001, end);
  osc.connect(env);
  env.connect(audio.destination);
  osc.onended = () => {
    osc.disconnect();
    env.disconnect();
  };
  osc.start(start);
  osc.stop(end + 0.01);
}

/**
 * Pure note-plan builder for an accelerating line-clear cascade.
 * Inter-note gaps compress (multiply by 0.78 per step) so the arpeggio
 * accelerates into a shimmering apex chord. Higher `lines` add more notes;
 * higher `combo` transposes the root upward along the pentatonic scale and
 * appends a sparkling high-octave combo burst.
 */
export function buildLineClearPlan(lines: number, combo: number): ScheduledNote[] {
  const safeLines = Math.max(1, Math.min(6, Math.round(lines)));
  const safeCombo = Math.max(1, Math.min(8, Math.round(combo)));
  const rootIdx = Math.min(safeCombo - 1, 4);
  const steps = Math.min(3 + safeLines, PENTATONIC_HZ.length - rootIdx);

  const notes: ScheduledNote[] = [];
  let t = 0;
  let gap = 0.064;
  for (let i = 0; i < steps; i++) {
    const freq = PENTATONIC_HZ[rootIdx + i];
    const isApex = i === steps - 1;
    notes.push({
      freq,
      offsetSec: t,
      durationSec: isApex ? 0.34 : 0.16,
      gain: isApex ? 0.18 : 0.13,
      type: "triangle",
    });
    // Bell-like harmonic overtone for sparkle
    notes.push({
      freq: freq * 2,
      offsetSec: t,
      durationSec: isApex ? 0.26 : 0.1,
      gain: isApex ? 0.075 : 0.04,
      type: "sine",
    });
    t += gap;
    gap = Math.max(0.022, gap * 0.78);
  }

  // Apex shimmer chord for multi-line clears or combos
  const apexFreq = PENTATONIC_HZ[rootIdx + steps - 1];
  if (safeLines >= 2 || safeCombo >= 2) {
    notes.push({
      freq: apexFreq * 1.25, // major third sparkle
      offsetSec: t - gap * 0.4,
      durationSec: 0.36,
      gain: 0.085,
      type: "sine",
    });
  }
  if (safeCombo >= 2) {
    // Extra combo sparkle burst stepping rapidly upward
    const burstStart = t + 0.015;
    const burstCount = Math.min(safeCombo, 4);
    for (let b = 0; b < burstCount; b++) {
      const idx = Math.min(PENTATONIC_HZ.length - 1, rootIdx + steps - 1 + b);
      notes.push({
        freq: PENTATONIC_HZ[idx] * (b === burstCount - 1 ? 1.5 : 1),
        offsetSec: burstStart + b * 0.032,
        durationSec: 0.22,
        gain: 0.075,
        type: "sine",
      });
    }
  }
  return notes;
}

/**
 * Pure note-plan builder for escalating streak hits (Number Rush, Pattern Lab).
 */
export function buildStreakPlan(streak: number): ScheduledNote[] {
  const s = Math.max(1, Math.round(streak));
  const idx = Math.min(s - 1, PENTATONIC_HZ.length - 2);
  const root = PENTATONIC_HZ[idx];
  const notes: ScheduledNote[] = [
    { freq: root, offsetSec: 0, durationSec: 0.14, gain: 0.14, type: "triangle" },
    { freq: root * 2, offsetSec: 0, durationSec: 0.09, gain: 0.045, type: "sine" },
  ];
  if (s >= 3) {
    notes.push({
      freq: PENTATONIC_HZ[Math.min(idx + 1, PENTATONIC_HZ.length - 1)],
      offsetSec: 0.045,
      durationSec: 0.16,
      gain: 0.1,
      type: "sine",
    });
  }
  if (s >= 5) {
    notes.push({
      freq: PENTATONIC_HZ[Math.min(idx + 2, PENTATONIC_HZ.length - 1)],
      offsetSec: 0.08,
      durationSec: 0.22,
      gain: 0.09,
      type: "sine",
    });
  }
  return notes;
}

/**
 * Pure note-plan builder for level-ups & milestone completions.
 * Higher `tier` (level or span length) lifts the key and adds extra shimmer.
 */
export function buildLevelUpPlan(tier: number): ScheduledNote[] {
  const t = Math.max(1, Math.min(10, Math.round(tier)));
  const shift = Math.min(Math.floor((t - 1) / 2), 3);
  const indices = [0, 2, 3, 5, 7].map(i => Math.min(PENTATONIC_HZ.length - 1, i + shift));
  const notes: ScheduledNote[] = [];
  let offset = 0;
  let gap = 0.075;
  for (let i = 0; i < indices.length; i++) {
    const freq = PENTATONIC_HZ[indices[i]];
    const isLast = i === indices.length - 1;
    notes.push({
      freq,
      offsetSec: offset,
      durationSec: isLast ? 0.44 : 0.17,
      gain: isLast ? 0.18 : 0.13,
      type: "triangle",
    });
    notes.push({
      freq: freq * 2,
      offsetSec: offset,
      durationSec: isLast ? 0.34 : 0.1,
      gain: isLast ? 0.08 : 0.04,
      type: "sine",
    });
    offset += gap;
    gap = Math.max(0.032, gap * 0.8);
  }
  // Harmonic fifth on the final chord for a triumphant finish
  const finalFreq = PENTATONIC_HZ[indices[indices.length - 1]];
  notes.push({
    freq: finalFreq * 0.75,
    offsetSec: offset - gap,
    durationSec: 0.42,
    gain: 0.09,
    type: "sine",
  });
  return notes;
}

/** Crisp tactile pop when picking up a block piece. */
export function playBlockPickup(): void {
  playPitchSweep(310, 510, 0.045, 0.09, "sine");
}

/** Warm grounded marimba "thock" when snapping a block onto the board. */
export function playBlockPlace(): void {
  playPitchSweep(230, 125, 0.06, 0.13, "triangle");
  playPitchSweep(460, 320, 0.035, 0.045, "sine");
}

/** Accelerating dopamine cascade on clearing lines + combo pitch escalation. */
export function playLineClear(lines: number, combo: number): void {
  // Punchy sub-thump for tactile weight
  playPitchSweep(140 + Math.min(combo, 5) * 12, 56, 0.09, 0.16, "sine");
  playNotes(buildLineClearPlan(lines, combo));
}

/** Ascending pentatonic chime for correct answers / streaks. */
export function playStreakHit(streak: number): void {
  playNotes(buildStreakPlan(streak));
}

/** Triumphant accelerating fanfare for leveling up or recalling a longer span. */
export function playLevelUp(tier = 1): void {
  playPitchSweep(160, 80, 0.08, 0.12, "sine");
  playNotes(buildLevelUpPlan(tier));
}

/** Subtle pentatonic marimba note for Memory Trail grid cues & taps (1..9). */
export function playPadTone(pad: number, subtle = false): void {
  const idx = Math.max(0, Math.min(PENTATONIC_HZ.length - 1, pad - 1));
  const freq = PENTATONIC_HZ[idx];
  playNotes([
    { freq, offsetSec: 0, durationSec: subtle ? 0.11 : 0.15, gain: subtle ? 0.08 : 0.12, type: "triangle" },
  ]);
}

/** A clear held note to sing back. */
export function playTone(freq: number, durationSec: number, offsetSec = 0): void {
  // Overtones let small phone speakers carry low notes.
  playNotes([1, 2, 3].map(partial => ({ freq: freq * partial, offsetSec, durationSec, gain: 0.2 / partial, type: "sine" as const })));
}

/** Soft, non-punishing low double-thud on a mistake. */
export function playMiss(): void {
  playPitchSweep(200, 145, 0.09, 0.11, "triangle", 0);
  playPitchSweep(155, 115, 0.12, 0.1, "triangle", 0.075);
}

/** Celebratory completion flourish; extra sparkle when beating a personal best. */
export function playRunComplete(isNewBest: boolean, strongResult = true): void {
  if (isNewBest) {
    playPitchSweep(170, 72, 0.1, 0.15, "sine");
    const fanfare = buildLevelUpPlan(5);
    // Add an extra triumphant octave-high sparkle chord
    const endT = fanfare.reduce((m, n) => Math.max(m, n.offsetSec), 0) + 0.08;
    playNotes([
      ...fanfare,
      { freq: 1567.98, offsetSec: endT, durationSec: 0.45, gain: 0.11, type: "sine" },
      { freq: 2093.0, offsetSec: endT + 0.04, durationSec: 0.5, gain: 0.12, type: "sine" },
    ]);
  } else if (strongResult) {
    playNotes(buildLevelUpPlan(2));
  } else {
    playNotes([
      { freq: 523.25, offsetSec: 0, durationSec: 0.18, gain: 0.11, type: "triangle" },
      { freq: 659.25, offsetSec: 0.08, durationSec: 0.22, gain: 0.11, type: "triangle" },
      { freq: 783.99, offsetSec: 0.16, durationSec: 0.3, gain: 0.12, type: "triangle" },
    ]);
  }
}
