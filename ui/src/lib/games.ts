import { invoke } from "@tauri-apps/api/core";

export type GameRecords = Record<string, number>;
export const loadGameRecords = () => invoke<GameRecords>("games_get_records");
export const saveGameRecord = (game: string, score: number) =>
  invoke<GameRecords>("games_save_record", { game, score });

export type ArithmeticOperation = "+" | "−" | "×" | "÷";
export interface ArithmeticQuestion {
  left: number;
  right: number;
  operation: ArithmeticOperation;
  answer: number;
  expression?: string;
  operands?: number[];
}
export interface AdventureQuestion extends ArithmeticQuestion {
  difficulty: number;
  isReview: boolean;
}
export interface AdventureReview {
  question: ArithmeticQuestion;
  dueIn: number;
  laps: number;
}
export const adventureQuestionKey = (question: ArithmeticQuestion) =>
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

/** Move review cards forward, scheduling a wrong answer again after a spacing gap. */
export function scheduleAdventureReview(reviews: AdventureReview[], question: ArithmeticQuestion): AdventureReview[] {
  const key = adventureQuestionKey(question);
  const existing = reviews.find(item => adventureQuestionKey(item.question) === key);
  if (existing) {
    return reviews.map(item => item === existing ? {
      ...item, question, dueIn: [2, 4, 8][Math.min(item.laps, 2)], laps: item.laps + 1,
    } : item);
  }
  return [...reviews, { question, dueIn: 2, laps: 1 }];
}

export function advanceAdventureReviews(
  reviews: AdventureReview[],
  currentQuestion?: ArithmeticQuestion,
): AdventureReview[] {
  const currentKey = currentQuestion ? adventureQuestionKey(currentQuestion) : "";
  return reviews.map(item => adventureQuestionKey(item.question) === currentKey
    ? item
    : { ...item, dueIn: Math.max(0, item.dueIn - 1) });
}

export const BOARD_SIZE = 8;
export type Cell = readonly [number, number];
export interface BlockShape { name: string; cells: readonly Cell[] }
export interface BlockPiece { shape: number; color: number }
export interface BlockState { board: number[]; tray: (BlockPiece | null)[]; score: number; combo: number }

// Original fixed-orientation pieces. Coordinates are row, column.
export const BLOCK_SHAPES: readonly BlockShape[] = [
  { name: "Single", cells: [[0, 0]] },
  { name: "Horizontal pair", cells: [[0, 0], [0, 1]] },
  { name: "Vertical pair", cells: [[0, 0], [1, 0]] },
  { name: "Horizontal three", cells: [[0, 0], [0, 1], [0, 2]] },
  { name: "Vertical three", cells: [[0, 0], [1, 0], [2, 0]] },
  { name: "Horizontal four", cells: [[0, 0], [0, 1], [0, 2], [0, 3]] },
  { name: "Vertical four", cells: [[0, 0], [1, 0], [2, 0], [3, 0]] },
  { name: "Horizontal five", cells: [[0, 0], [0, 1], [0, 2], [0, 3], [0, 4]] },
  { name: "Vertical five", cells: [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0]] },
  { name: "Square", cells: [[0, 0], [0, 1], [1, 0], [1, 1]] },
  { name: "Large square", cells: [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2], [2, 0], [2, 1], [2, 2]] },
  { name: "Corner down", cells: [[0, 0], [1, 0], [1, 1]] },
  { name: "Corner up", cells: [[0, 0], [0, 1], [1, 1]] },
  { name: "Long corner", cells: [[0, 0], [1, 0], [2, 0], [2, 1]] },
  { name: "Reverse corner", cells: [[0, 1], [1, 1], [2, 0], [2, 1]] },
  { name: "Tee", cells: [[0, 0], [0, 1], [0, 2], [1, 1]] },
  { name: "Zigzag", cells: [[0, 1], [0, 2], [1, 0], [1, 1]] },
];

export function shapeBounds(shapeIndex: number): { rows: number; cols: number } {
  const shape = BLOCK_SHAPES[shapeIndex];
  if (!shape || shape.cells.length === 0) return { rows: 0, cols: 0 };
  let maxR = 0, maxC = 0;
  for (const [r, c] of shape.cells) {
    if (r > maxR) maxR = r;
    if (c > maxC) maxC = c;
  }
  return { rows: maxR + 1, cols: maxC + 1 };
}

export function placementCells(piece: BlockPiece, anchor: number): number[] {
  if (!Number.isInteger(anchor) || anchor < 0 || anchor >= 64) return [];
  const row = Math.floor(anchor / BOARD_SIZE), col = anchor % BOARD_SIZE;
  const shape = BLOCK_SHAPES[piece.shape];
  if (!shape || shape.cells.some(([r, c]) => row + r >= BOARD_SIZE || col + c >= BOARD_SIZE)) return [];
  return shape.cells.map(([r, c]) => (row + r) * BOARD_SIZE + col + c);
}
export function canPlace(board: readonly number[], piece: BlockPiece, anchor: number): boolean {
  const cells = placementCells(piece, anchor);
  return cells.length > 0 && cells.every(index => board[index] === 0);
}

/**
 * Find the closest valid board anchor `(row * 8 + col)` to a continuous floating
 * piece top-left `(exactRow, exactCol)`. Returns `null` if no valid placement
 * exists within `maxDist` cells (so dropping outside the board cancels cleanly).
 */
export function snapBlockAnchor(
  board: readonly number[],
  piece: BlockPiece,
  exactRow: number,
  exactCol: number,
  maxDist = 1.65,
): number | null {
  const { rows, cols } = shapeBounds(piece.shape);
  if (rows === 0 || cols === 0) return null;
  const maxRow = BOARD_SIZE - rows;
  const maxCol = BOARD_SIZE - cols;
  const rStart = Math.max(0, Math.floor(exactRow - maxDist));
  const rEnd = Math.min(maxRow, Math.ceil(exactRow + maxDist));
  const cStart = Math.max(0, Math.floor(exactCol - maxDist));
  const cEnd = Math.min(maxCol, Math.ceil(exactCol + maxDist));

  let bestAnchor: number | null = null;
  let bestDist = maxDist;
  for (let r = rStart; r <= rEnd; r++) {
    for (let c = cStart; c <= cEnd; c++) {
      const dist = Math.hypot(r - exactRow, c - exactCol);
      if (dist > bestDist) continue;
      const anchor = r * BOARD_SIZE + c;
      if (canPlace(board, piece, anchor)) {
        bestDist = dist;
        bestAnchor = anchor;
      }
    }
  }
  return bestAnchor;
}
export const pieceFits = (board: readonly number[], piece: BlockPiece) => board.some((_, i) => canPlace(board, piece, i));
export const blocksOver = (state: BlockState) => !state.tray.some(p => p && pieceFits(state.board, p));

function simulatePlacement(board: readonly number[], piece: BlockPiece, anchor: number): number[] {
  const next = [...board];
  for (const index of placementCells(piece, anchor)) next[index] = piece.color;
  const rows = Array.from({ length: 8 }, (_, r) => r).filter(r => next.slice(r * 8, r * 8 + 8).every(Boolean));
  const cols = Array.from({ length: 8 }, (_, c) => c).filter(c => Array.from({ length: 8 }, (_, r) => next[r * 8 + c]).every(Boolean));
  for (let i = 0; i < 64; i++) {
    if (rows.includes(Math.floor(i / 8)) || cols.includes(i % 8)) next[i] = 0;
  }
  return next;
}

function shuffleInPlace<T>(items: T[], random: () => number): T[] {
  for (let i = items.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [items[i], items[j]] = [items[j], items[i]];
  }
  return items;
}

function findSolvableDeal(
  simBoard: readonly number[],
  remaining: number,
  random: () => number,
): BlockPiece[] | null {
  if (remaining === 0) return [];
  const color = 1 + Math.floor(random() * 6);
  const eligible: { shape: number; anchors: number[] }[] = [];
  for (let shape = 0; shape < BLOCK_SHAPES.length; shape++) {
    const piece = { shape, color };
    const anchors: number[] = [];
    for (let a = 0; a < 64; a++) {
      if (canPlace(simBoard, piece, a)) anchors.push(a);
    }
    if (anchors.length > 0) eligible.push({ shape, anchors });
  }
  if (eligible.length === 0) return null;
  shuffleInPlace(eligible, random);

  for (const candidate of eligible) {
    const piece: BlockPiece = { shape: candidate.shape, color };
    if (remaining === 1) return [piece];
    const anchors = shuffleInPlace([...candidate.anchors], random);
    // Exhaust all anchors on crowded boards; sample up to 4 on open boards.
    const limit = anchors.length <= 8 ? anchors.length : 4;
    for (let idx = 0; idx < limit; idx++) {
      const nextBoard = simulatePlacement(simBoard, piece, anchors[idx]);
      const rest = findSolvableDeal(nextBoard, remaining - 1, random);
      if (rest) return [piece, ...rest];
    }
  }
  return null;
}

/**
 * Deal 3 pieces that are guaranteed to have at least one valid 3-step placement
 * sequence on `board` (including intermediate row/column clears), backtracking
 * out of dead ends on crowded boards, then shuffle the tray order so slot 1
 * isn't always the first required move.
 */
export function dealBlocks(board: readonly number[], random = Math.random): BlockPiece[] {
  const solved = findSolvableDeal(board, 3, random);
  if (solved) return shuffleInPlace(solved, random);
  // Only reachable on an artificially 100% full 64-cell board.
  return Array.from({ length: 3 }, () => ({ shape: 0, color: 1 + Math.floor(random() * 6) }));
}
export function newBlocks(random = Math.random): BlockState {
  const board = Array<number>(64).fill(0);
  return { board, tray: dealBlocks(board, random), score: 0, combo: 0 };
}
export interface BlockMove { state: BlockState; cleared: number[]; lines: number; points: number }
export function placeBlock(state: BlockState, slot: number, anchor: number, random = Math.random): BlockMove | null {
  const piece = state.tray[slot];
  if (!piece || !canPlace(state.board, piece, anchor)) return null;
  const board = [...state.board];
  const cells = placementCells(piece, anchor);
  for (const index of cells) board[index] = piece.color;
  const rows = Array.from({ length: 8 }, (_, r) => r).filter(r => board.slice(r * 8, r * 8 + 8).every(Boolean));
  const cols = Array.from({ length: 8 }, (_, c) => c).filter(c => Array.from({ length: 8 }, (_, r) => board[r * 8 + c]).every(Boolean));
  // Detect both axes before clearing, so intersections clear simultaneously.
  const cleared = board.flatMap((_, i) => rows.includes(Math.floor(i / 8)) || cols.includes(i % 8) ? [i] : []);
  for (const index of cleared) board[index] = 0;
  const lines = rows.length + cols.length;
  const combo = lines ? state.combo + 1 : 0;
  const points = cells.length + lines * lines * 10 + (lines ? (combo - 1) * 5 : 0);
  let tray = state.tray.map((p, i) => i === slot ? null : p);
  if (tray.every(p => p === null)) tray = dealBlocks(board, random);
  return { state: { board, tray, score: state.score + points, combo }, cleared, lines, points };
}
