export function shuffled<T>(values: readonly T[], random = Math.random): T[] {
  const result = [...values];
  for (let i = result.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [result[i], result[j]] = [result[j], result[i]];
  }
  return result;
}

export interface NBackTrial { position: number; tone: number }
export interface NBackResponse { position: boolean; tone: boolean }
export interface ChannelResult { hits: number; misses: number; falseAlarms: number; correctRejections: number; balancedAccuracy: number }

export function nBackTrials(n: number, random = Math.random): NBackTrial[] {
  const targetIndices = () => new Set(shuffled(Array.from({ length: 20 }, (_, i) => n + i), random).slice(0, 6));
  const positionTargets = targetIndices(), toneTargets = targetIndices();
  const trials: NBackTrial[] = [];
  for (let i = 0; i < n + 20; i++) {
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

export interface PatternQuestion {
  kind: "numbers" | "matrix";
  prompt: string;
  sequence: number[];
  choices: number[];
  answer: number;
  explanation: string;
}

export function patternQuestion(round: number, random = Math.random): PatternQuestion {
  const integer = (min: number, max: number) => min + Math.floor(random() * (max - min + 1));
  if (round % 2 === 0) {
    const start = integer(1, 15), step = integer(2, 9);
    const type = Math.min(3, Math.floor(round / 2));
    const sequence = [start];
    for (let i = 1; i <= 5; i++) {
      sequence.push(type === 0 ? sequence[i - 1] + step
        : type === 1 ? sequence[i - 1] + (i % 2 ? step : step + 3)
        : type === 2 ? sequence[i - 1] + step * i : sequence[i - 1] * 2 + step);
    }
    const answer = sequence.pop()!;
    const choices = shuffled([answer, answer + 1, answer - 1, answer + step + 2], random);
    const explanation = type === 0 ? `Add ${step} each time.`
      : type === 1 ? `Alternate adding ${step} and ${step + 3}.`
      : type === 2 ? `The gaps are ${step}, ${step * 2}, ${step * 3}, ${step * 4}, ${step * 5}.`
      : `Double the previous number, then add ${step}.`;
    return { kind: "numbers", prompt: "Which number comes next?", sequence, choices, answer, explanation };
  }
  const exclusive = round >= 5;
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
