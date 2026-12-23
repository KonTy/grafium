import { shuffled } from "./shuffle";

export interface NBackTrial { position: number; tone: number }
export interface NBackResponse { position: boolean; tone: boolean }
export interface ChannelResult { hits: number; misses: number; falseAlarms: number; correctRejections: number; balancedAccuracy: number }

export function nBackTrials(n: number, random = Math.random, scored = 20): NBackTrial[] {
  const targetIndices = () => new Set(shuffled(Array.from({ length: scored }, (_, i) => n + i), random).slice(0, Math.round(scored * 0.3)));
  const positionTargets = targetIndices(), toneTargets = targetIndices();
  const trials: NBackTrial[] = [];
  for (let i = 0; i < n + scored; i++) {
    const value = (channel: keyof NBackTrial, targets: Set<number>) => {
      const previous = i >= n ? trials[i - n][channel] : -1;
      if (targets.has(i)) return previous;
      const options = Array.from({ length: 8 }, (_, j) => j).filter(j => j !== previous);
      return options[Math.floor(random() * options.length)];
    };
    trials.push({ position: value("position", positionTargets), tone: value("tone", toneTargets) });
  }
  return trials;
}

export function scoreNBack(trials: readonly NBackTrial[], responses: readonly NBackResponse[], n: number) {
  const channel = (key: keyof NBackTrial): ChannelResult => {
    let hits = 0, misses = 0, falseAlarms = 0, correctRejections = 0;
    for (let i = n; i < trials.length; i++) {
      const match = trials[i][key] === trials[i - n][key];
      const pressed = responses[i]?.[key] ?? false;
      if (match) { if (pressed) hits++; else misses++; }
      else if (pressed) falseAlarms++; else correctRejections++;
    }
    const hitRate = hits / Math.max(1, hits + misses);
    const rejectionRate = correctRejections / Math.max(1, correctRejections + falseAlarms);
    return { hits, misses, falseAlarms, correctRejections, balancedAccuracy: (hitRate + rejectionRate) / 2 };
  };
  const position = channel("position"), tone = channel("tone");
  return { position, tone, score: Math.round((position.balancedAccuracy + tone.balancedAccuracy) * 50) };
}

export const ADVENTURE_CUES = 12;
/** Three speeds per step back: each level first gets faster, then one step deeper. */
export function nBackLevel(level: number): { n: number; cueMs: number } {
  const step = Math.floor(level) - 1;
  return { n: 1 + Math.floor(step / 3), cueMs: 3000 - (step % 3) * 400 };
}
/** `null` keeps the level: good enough to stay, not yet to move up. Guessing scores 50. */
export const nBackOutcome = (score: number): boolean | null => score >= 80 ? true : score < 65 ? false : null;

export type SpanMode = "spatial" | "reverse" | "digits";
export function spanSequence(length: number, random = Math.random): number[] {
  const sequence: number[] = [];
  for (let i = 0; i < length; i++) {
    const options = Array.from({ length: 9 }, (_, j) => j + 1).filter(j => j !== sequence[i - 1]);
    sequence.push(options[Math.floor(random() * options.length)]);
  }
  return sequence;
}
export const expectedSpan = (sequence: readonly number[], mode: SpanMode) =>
  mode === "reverse" ? [...sequence].reverse() : [...sequence];

/** Every second level adds an item; the levels between play the same length faster. */
export function spanLevel(level: number, random = Math.random): { length: number; cueMs: number; mode: SpanMode } {
  const step = Math.floor(level) - 1;
  const modes: SpanMode[] = step < 2 ? ["spatial"] : step < 4 ? ["spatial", "digits"] : ["spatial", "digits", "reverse"];
  return {
    length: Math.min(12, 3 + Math.floor(step / 2)),
    cueMs: step % 2 ? 420 : 600,
    mode: modes[Math.floor(random() * modes.length)],
  };
}

export interface PatternQuestion {
  kind: "numbers" | "matrix";
  prompt: string;
  sequence: number[];
  choices: number[];
  answer: number;
  explanation: string;
}

type NumberRule = "add" | "alternate" | "growing" | "double" | "sum" | "triple";
interface Range { start: number; step: number }

function numberPattern(rule: NumberRule, range: Range, random: () => number): PatternQuestion {
  const integer = (min: number, max: number) => min + Math.floor(random() * (max - min + 1));
  const start = integer(1, range.start), step = integer(2, range.step);
  const sequence = rule === "sum" ? [start, start + step] : [rule === "triple" ? start + step : start];
  while (sequence.length < 6) {
    const i = sequence.length, last = sequence[i - 1];
    sequence.push(rule === "add" ? last + step
      : rule === "alternate" ? last + (i % 2 ? step : step + 3)
      : rule === "growing" ? last + step * i
      : rule === "double" ? last * 2 + step
      : rule === "sum" ? last + sequence[i - 2]
      : last * 3 - step);
  }
  const answer = sequence.pop()!;
  const choices = shuffled([answer, answer + 1, answer - 1, answer + step + 2], random);
  const explanation = {
    add: `Add ${step} each time.`,
    alternate: `Alternate adding ${step} and ${step + 3}.`,
    growing: `The gaps are ${step}, ${step * 2}, ${step * 3}, ${step * 4}, ${step * 5}.`,
    double: `Double the previous number, then add ${step}.`,
    sum: "Each number is the sum of the two before it.",
    triple: `Triple the previous number, then subtract ${step}.`,
  }[rule];
  return { kind: "numbers", prompt: "Which number comes next?", sequence, choices, answer, explanation };
}

function matrixPattern(exclusive: boolean, random: () => number): PatternQuestion {
  const combine = (a: number, b: number) => exclusive ? a ^ b : a | b;
  const sequence: number[] = [];
  for (let row = 0; row < 3; row++) {
    // Keep an overlap and a difference so union and exclusive rules diverge.
    const bits = shuffled(Array.from({ length: 9 }, (_, i) => 1 << i), random);
    const a = bits[0] | bits[1] | bits[2], b = bits[1] | bits[3] | bits[4];
    sequence.push(a, b, combine(a, b));
  }
  const answer = sequence.pop()!;
  const bits = Array.from({ length: 9 }, (_, i) => 1 << i);
  const present = bits.filter(bit => answer & bit), absent = bits.filter(bit => !(answer & bit));
  const distractors = shuffled(present.flatMap(from => absent.map(to => answer ^ from ^ to)), random).slice(0, 3);
  return {
    kind: "matrix", prompt: "Complete the last row.", sequence,
    choices: shuffled([answer, ...distractors], random), answer,
    explanation: exclusive
      ? "In each row, the third tile keeps dots present in exactly one of the first two tiles. Shared dots disappear."
      : "In each row, the third tile overlays all dots from the first two tiles. Shared dots stay.",
  };
}

const CLASSIC_NUMBER_RULES: readonly NumberRule[] = ["add", "alternate", "growing", "double"];
/** The fixed ten-puzzle classic session: numbers and matrices alternate. */
export function patternQuestion(round: number, random = Math.random): PatternQuestion {
  return round % 2 === 0
    ? numberPattern(CLASSIC_NUMBER_RULES[Math.min(3, Math.floor(round / 2))], { start: 15, step: 9 }, random)
    : matrixPattern(round >= 5, random);
}

type PatternRule = NumberRule | "overlay" | "exclusive";
const PATTERN_UNLOCKS: readonly (readonly [level: number, rule: PatternRule])[] = [
  [1, "add"], [2, "overlay"], [3, "alternate"], [4, "growing"], [5, "exclusive"], [6, "double"], [8, "sum"], [9, "triple"],
];
/** Draws from the hardest rules unlocked so far, with larger numbers at higher levels. */
export function adventurePattern(level: number, random = Math.random): PatternQuestion {
  const rules = PATTERN_UNLOCKS.filter(([unlock]) => unlock <= level).slice(-4);
  const [, rule] = rules[Math.floor(random() * rules.length)];
  if (rule === "overlay" || rule === "exclusive") return matrixPattern(rule === "exclusive", random);
  return numberPattern(rule, { start: 5 + Math.floor(level * 2), step: 4 + Math.floor(level) }, random);
}
