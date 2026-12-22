export type ArithmeticOperation = "+" | "−" | "×" | "÷";
export interface ArithmeticQuestion {
  left: number;
  right: number;
  operation: ArithmeticOperation;
  answer: number;
  expression?: string;
  operands?: number[];
}
/** Text shown to the player; also identifies a calculation in the review queue. */
export const questionText = (question: ArithmeticQuestion) =>
  question.expression ?? `${question.left} ${question.operation} ${question.right}`;
export const mathLevel = (correct: number) => 1 + Math.floor(correct / 5);
export const levelLabel = (level: number) =>
  level === 1 ? "Addition" : level === 2 ? "Subtraction" : level === 3 ? "Multiplication"
    : level === 4 ? "Division" : "Mixed arithmetic";

export function arithmeticQuestion(level: number, random = Math.random): ArithmeticQuestion {
  const integer = (min: number, max: number) => min + Math.floor(random() * (max - min + 1));
  const operation = level === 1 ? "+" : level === 2 ? "−" : level === 3 ? "×" : level === 4 ? "÷"
    : (["+", "−", "×", "÷"] as const)[integer(0, 3)];
  const range = Math.min(100, 10 + Math.max(0, level - 4) * 10);
  let left = integer(1, level === 1 ? 10 : range);
  let right = integer(1, level === 1 ? 10 : range);
  if (operation === "−") [left, right] = [Math.max(left, right), Math.min(left, right)];
  if (operation === "×" || operation === "÷") {
    left = integer(2, Math.min(25, 12 + Math.max(0, level - 5)));
    right = integer(2, Math.min(25, 12 + Math.max(0, level - 5)));
    if (operation === "÷") left *= right;
  }
  return { left, right, operation, answer: operation === "+" ? left + right
    : operation === "−" ? left - right : operation === "×" ? left * right : left / right };
}

/** Generate a progressively broader question while keeping every answer an integer. */
export function adventureQuestion(difficulty: number, random = Math.random): ArithmeticQuestion {
  const tier = Math.max(1, Math.min(12, Math.round(difficulty)));
  const integer = (min: number, max: number) => min + Math.floor(random() * (max - min + 1));
  const operations: readonly ArithmeticOperation[] = tier <= 1 ? ["+"]
    : tier <= 2 ? ["+", "−"]
    : tier <= 4 ? ["+", "−", "×"]
    : ["+", "−", "×", "÷"];
  const operation = operations[integer(0, operations.length - 1)];

  if (operation === "+" && tier >= 7) {
    const count = tier >= 10 ? 4 : 3;
    const max = 12 + tier * 4;
    const operands = Array.from({ length: count }, () => integer(2, max));
    return {
      left: operands[0], right: operands[1], operation, answer: operands.reduce((a, b) => a + b, 0),
      expression: operands.join(" + "), operands,
    };
  }

  const max = 8 + tier * 3;
  let left = integer(2, max);
  let right = integer(2, max);
  if (operation === "−") [left, right] = [Math.max(left, right), Math.min(left, right)];
  if (operation === "×") {
    left = integer(2, 6 + tier * 2);
    right = integer(2, 6 + tier * 2);
  }
  if (operation === "÷") {
    right = integer(2, 6 + tier);
    left = right * integer(2, 5 + tier);
  }
  return {
    left, right, operation,
    answer: operation === "+" ? left + right : operation === "−" ? left - right
      : operation === "×" ? left * right : left / right,
  };
}

export function updateAdventureDifficulty(difficulty: number, correct: boolean, streak: number): number {
  if (correct) return Math.min(12, difficulty + (streak >= 4 ? 0.35 : 0.14));
  return Math.max(1, difficulty - 0.8);
}

export interface AdventureReview {
  question: ArithmeticQuestion;
  dueIn: number;
  stage: number;
}
/** Other questions answered before each successive recall of a missed one. */
export const REVIEW_GAPS = [2, 4, 8] as const;

const sameQuestion = (review: AdventureReview, question: ArithmeticQuestion) =>
  questionText(review.question) === questionText(question);

/** A miss always restarts the question at the shortest gap. */
export function scheduleMissedReview(reviews: readonly AdventureReview[], question: ArithmeticQuestion): AdventureReview[] {
  return [...reviews.filter(item => !sameQuestion(item, question)), { question, dueIn: REVIEW_GAPS[0], stage: 0 }];
}

/** A clean recall moves the question to the next longer gap, then retires it. */
export function completeReview(reviews: readonly AdventureReview[], question: ArithmeticQuestion): AdventureReview[] {
  return reviews.flatMap(item => {
    if (!sameQuestion(item, question)) return [item];
    const stage = item.stage + 1;
    return stage < REVIEW_GAPS.length ? [{ ...item, stage, dueIn: REVIEW_GAPS[stage] }] : [];
  });
}

/** Count one answered question against every waiting review except its own. */
export function advanceReviews(reviews: readonly AdventureReview[], answered: ArithmeticQuestion): AdventureReview[] {
  return reviews.map(item => sameQuestion(item, answered) ? item : { ...item, dueIn: Math.max(0, item.dueIn - 1) });
}
