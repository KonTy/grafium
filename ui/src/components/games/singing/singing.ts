/** Notes, levels and songs for Singing Grasshopper. Notes count semitones above the player's own Do. */
export const NOTE_NAMES = ["Do", "Do♯", "Re", "Re♯", "Mi", "Fa", "Fa♯", "Sol", "Sol♯", "La", "La♯", "Ti", "High Do"] as const;
export const noteName = (note: number): string => NOTE_NAMES[note];
const SCALE = [0, 2, 4, 5, 7, 9, 11, 12], EVERY = NOTE_NAMES.map((_, note) => note);

export interface SingingLevel {
  title: string;
  notes: readonly number[];
  /** The widest jump, in semitones. */
  leap: number;
  /** Heard before singing: each note, only Do, or the whole phrase with its names hidden. */
  cue: "note" | "do" | "phrase";
  /** How far off a note may be, in semitones. */
  tolerance: number;
  /** Time to find each note, or null to wait for as long as it takes. */
  seconds: number | null;
}
export const SINGING_LEVELS: readonly SingingLevel[] = [
  { title: "Do and Re", notes: [0, 2], leap: 2, cue: "note", tolerance: 0.8, seconds: null },
  { title: "Do Re Mi", notes: [0, 2, 4], leap: 4, cue: "note", tolerance: 0.8, seconds: null },
  { title: "Up to Sol", notes: [0, 2, 4, 5, 7], leap: 3, cue: "note", tolerance: 0.7, seconds: null },
  { title: "The whole scale", notes: SCALE, leap: 2, cue: "note", tolerance: 0.65, seconds: null },
  { title: "Small jumps", notes: SCALE, leap: 5, cue: "note", tolerance: 0.6, seconds: null },
  { title: "Do, Mi, Sol, high Do", notes: [0, 4, 7, 12], leap: 12, cue: "note", tolerance: 0.6, seconds: 10 },
  { title: "Any jump", notes: SCALE, leap: 12, cue: "note", tolerance: 0.55, seconds: 9 },
  { title: "From memory up to Sol", notes: [0, 2, 4, 5, 7], leap: 7, cue: "do", tolerance: 0.55, seconds: 10 },
  { title: "Any jump from memory", notes: SCALE, leap: 12, cue: "do", tolerance: 0.5, seconds: 9 },
  { title: "Echo the tune", notes: SCALE, leap: 7, cue: "phrase", tolerance: 0.5, seconds: 8 },
  { title: "Sharps", notes: EVERY, leap: 7, cue: "note", tolerance: 0.45, seconds: 8 },
  { title: "Sharps from memory", notes: EVERY, leap: 12, cue: "do", tolerance: 0.4, seconds: 8 },
];
export const levelRules = (level: number): SingingLevel => SINGING_LEVELS[Math.max(0, Math.min(SINGING_LEVELS.length, Math.floor(level)) - 1)];

export const PHRASE = 4;
/** The next few notes after `from`; the same note never comes twice in a row. */
export function nextPhrase({ notes, leap }: SingingLevel, from: number, random = Math.random): number[] {
  const phrase: number[] = [];
  for (let last = from; phrase.length < PHRASE; last = phrase.at(-1)!) {
    const others = notes.filter(note => note !== last);
    const near = others.filter(note => Math.abs(note - last) <= leap);
    // After an easier level begins, the last note may be out of its reach.
    const choices = near.length ? near : [others.reduce((a, b) => Math.abs(a - last) <= Math.abs(b - last) ? a : b)];
    phrase.push(choices[Math.floor(random() * choices.length)]);
  }
  return phrase;
}

export interface Song { id: string; title: string; notes: readonly number[]; /** How long to hold each note, when not the usual hop. */ holdMs?: number }
/** Classic voice and ear exercises, easy to hard. Their IDs share one star list with the songs. */
export const EXERCISES: readonly Song[] = [
  { id: "ex-long", title: "Long notes: hold Do to Sol", notes: [0, 2, 4, 5, 7], holdMs: 2000 },
  { id: "ex-five", title: "Five notes up and down", notes: [0, 2, 4, 5, 7, 5, 4, 2, 0] },
  { id: "ex-scale", title: "The full scale up and down", notes: [0, 2, 4, 5, 7, 9, 11, 12, 11, 9, 7, 5, 4, 2, 0] },
  { id: "ex-arpeggio", title: "Arpeggio: Do Mi Sol high Do", notes: [0, 4, 7, 12, 7, 4, 0] },
  { id: "ex-thirds", title: "Thirds: skip a note", notes: [0, 4, 2, 5, 4, 7, 5, 9, 7, 11, 9, 12] },
  { id: "ex-up", title: "Every jump up from Do", notes: [0, 2, 0, 4, 0, 5, 0, 7, 0, 9, 0, 11, 0, 12] },
  { id: "ex-down", title: "Every jump down from high Do", notes: [12, 11, 12, 9, 12, 7, 12, 5, 12, 4, 12, 2, 12, 0] },
  { id: "ex-semitones", title: "Semitones: Do to Sol", notes: [0, 1, 2, 3, 4, 5, 6, 7] },
];
/** Traditional and public-domain tunes that stay between Do and high Do. */
export const SONGS: readonly Song[] = [
  { id: "mary", title: "Mary Had a Little Lamb", notes: [4, 2, 0, 2, 4, 4, 4, 2, 2, 2, 4, 7, 7] },
  { id: "saints", title: "When the Saints", notes: [0, 4, 5, 7, 0, 4, 5, 7, 0, 4, 5, 7, 4, 0, 4, 2] },
  { id: "ode", title: "Ode to Joy", notes: [4, 4, 5, 7, 7, 5, 4, 2, 0, 0, 2, 4, 4, 2, 2] },
  { id: "jacques", title: "Frère Jacques", notes: [0, 2, 4, 0, 0, 2, 4, 0, 4, 5, 7, 4, 5, 7, 7, 9, 7, 5, 4, 0] },
  { id: "twinkle", title: "Twinkle, Twinkle, Little Star", notes: [0, 0, 7, 7, 9, 9, 7, 5, 5, 4, 4, 2, 2, 0] },
  { id: "bridge", title: "London Bridge", notes: [7, 9, 7, 5, 4, 5, 7, 2, 4, 5, 4, 5, 7] },
  { id: "jingle", title: "Jingle Bells", notes: [4, 4, 4, 4, 4, 4, 4, 7, 0, 2, 4] },
  { id: "row", title: "Row, Row, Row Your Boat", notes: [0, 0, 0, 2, 4, 4, 2, 4, 5, 7, 12, 12, 12, 7, 7, 7, 4, 4, 4, 0, 0, 0, 7, 5, 4, 2, 0] },
];
const SONG_RULES: SingingLevel = { title: "", notes: SCALE, leap: 12, cue: "note", tolerance: 0.7, seconds: null };
/** Tunes with sharps need a finer ear, so a neighbouring note never passes. */
export const songRules = ({ notes }: Song): SingingLevel =>
  notes.every(note => SCALE.includes(note)) ? SONG_RULES : { ...SONG_RULES, notes: EVERY, tolerance: 0.45 };
/** Three stars for an average of 15 cents off or better; 100 cents are one semitone. */
export const songStars = (cents: number): number => cents <= 15 ? 3 : cents <= 30 ? 2 : 1;

/** Where Do comes from: the player's voice, or a C in standard tuning. */
export type Anchor = "voice" | "low" | "middle";
export const STANDARD_DO = { low: 48, middle: 60 } as const;

/** A comfortable note becomes Do. Limits keep the scale above it within reach and hearing. */
export const chooseDo = (midi: number): number => Math.max(40, Math.min(69, Math.round(midi)));
/** The average of about a second of steady singing, or null while it still wanders. */
export function steadyNote(readings: readonly number[], needed = 20): number | null {
  const recent = readings.slice(-needed);
  if (recent.length < needed || Math.max(...recent) - Math.min(...recent) > 1.2) return null;
  return recent.reduce((sum, midi) => sum + midi, 0) / recent.length;
}

export const HOLD_MS = 450;
/** Time held on the note. Slipping off loses it quickly, so sliding past never counts. */
export function holdNote(held: number, offBy: number | null, tolerance: number, elapsed: number, needed = HOLD_MS): number {
  return offBy !== null && Math.abs(offBy) <= tolerance ? Math.min(needed, held + elapsed) : Math.max(0, held - elapsed * 2);
}
