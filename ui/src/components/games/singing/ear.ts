/** Listening questions for Pitch Master. Notes are MIDI numbers and may fall between the keys of a piano. */
import { noteName } from "./singing";

export type EarKind = "compare" | "three" | "name";
export interface EarQuestion {
  kind: EarKind;
  prompt: string;
  notes: readonly number[];
  choices: readonly string[];
  /** Position of the right answer among the choices. */
  answer: number;
  /** What to say afterwards. */
  explanation: string;
}
export const EAR_LEVELS = 15;
/** The distance between notes at each level, in semitones. */
const GAPS = [7, 5, 4, 3, 2, 1.5, 1, 0.8, 0.6, 0.5, 0.4, 0.3, 0.2, 0.15, 0.1];
const SCALE = [0, 2, 4, 5, 7, 9, 11, 12];
const THREE_FROM = 3, SAME_FROM = 4, NAME_FROM = 5, SHARPS_FROM = 11;
const levelIndex = (level: number) => Math.max(1, Math.min(EAR_LEVELS, Math.floor(level)));
export const earGap = (level: number): number => GAPS[levelIndex(level) - 1];
export const describeGap = (semitones: number): string => {
  const rounded = Math.round(semitones * 100) / 100;
  return rounded < 1 ? `${Math.round(rounded * 100)} cents` : `${rounded} ${rounded === 1 ? "semitone" : "semitones"}`;
};

/** A fixed Do keeps every named note at its standard pitch, so it can be recognised again. */
export function earQuestion(level: number, random = Math.random, fixedDo: number | null = null): EarQuestion {
  const step = levelIndex(level), gap = earGap(level);
  const pick = <T,>(items: readonly T[]) => items[Math.floor(random() * items.length)];
  const kinds: EarKind[] = ["compare", ...(step >= THREE_FROM ? ["three" as const] : []), ...(step >= NAME_FROM ? ["name" as const] : [])];
  const kind = pick(kinds);
  // Notes small speakers play well.
  const base = kind === "name" && fixedDo !== null ? fixedDo : 57 + Math.floor(random() * 12);
  if (kind === "compare") {
    const choices = step >= SAME_FROM ? ["Higher", "Lower", "The same"] : ["Higher", "Lower"];
    const answer = Math.floor(random() * choices.length);
    return { kind, prompt: "Is the second note higher or lower?", notes: [base, base + [gap, -gap, 0][answer]], choices, answer,
      explanation: answer === 2 ? "Both notes were the same." : `The second note was ${describeGap(gap)} ${choices[answer].toLowerCase()}.` };
  }
  if (kind === "three") {
    const highest = random() < 0.5;
    const rest = [0, 1, 2], order: number[] = [];
    while (rest.length) order.push(rest.splice(Math.floor(random() * rest.length), 1)[0]);
    const answer = order.indexOf(highest ? 2 : 0);
    return { kind, prompt: `Which note is the ${highest ? "highest" : "lowest"}?`, notes: order.map(place => base + place * gap), choices: ["First", "Second", "Third"], answer,
      explanation: `The ${["first", "second", "third"][answer]} was the ${highest ? "highest" : "lowest"}. They were ${describeGap(gap)} apart.` };
  }
  const pool = (step >= SHARPS_FROM ? Array.from({ length: 12 }, (_, i) => i + 1) : SCALE.slice(1, step + 1));
  const note = pick(pool);
  const others = pool.filter(other => other !== note).sort((a, b) => Math.abs(a - note) - Math.abs(b - note)).slice(0, 3);
  const options = [note, ...others].sort((a, b) => a - b);
  return { kind, prompt: "The first note is Do. What is the second?", notes: [base, base + note], choices: options.map(noteName), answer: options.indexOf(note),
    explanation: `It was ${noteName(note)}, ${describeGap(note)} above Do.` };
}
