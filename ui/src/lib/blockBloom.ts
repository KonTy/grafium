import { shuffled } from "./shuffle";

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

function applyPlacement(board: readonly number[], cells: readonly number[], color: number) {
  const next = [...board];
  for (const index of cells) next[index] = color;
  const axis = Array.from({ length: BOARD_SIZE }, (_, i) => i);
  const rows = axis.filter(r => axis.every(c => next[r * BOARD_SIZE + c]));
  const cols = axis.filter(c => axis.every(r => next[r * BOARD_SIZE + c]));
  // Detect both axes before clearing, so intersections clear simultaneously.
  const cleared = rows.length + cols.length === 0 ? [] : next.flatMap((_, i) =>
    rows.includes(Math.floor(i / BOARD_SIZE)) || cols.includes(i % BOARD_SIZE) ? [i] : []);
  for (const index of cleared) next[index] = 0;
  return { board: next, cleared, lines: rows.length + cols.length };
}

/** Easy levels favour small pieces; hard ones favour large, awkward pieces. */
function preferSizes<T extends { shape: number }>(items: readonly T[], level: number, random: () => number): T[] {
  const target = 1.5 + level * 0.4;
  return items
    .map(item => {
      const size = Math.min(6, BLOCK_SHAPES[item.shape].cells.length);
      const weight = 0.02 + Math.exp(-1.5 * Math.abs(size - target));
      return { item, key: Math.max(random(), Number.EPSILON) ** (1 / weight) };
    })
    .sort((a, b) => b.key - a.key)
    .map(({ item }) => item);
}

function findSolvableDeal(
  simBoard: readonly number[],
  remaining: number,
  random: () => number,
  level?: number,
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

  for (const candidate of level === undefined ? shuffled(eligible, random) : preferSizes(eligible, level, random)) {
    const piece: BlockPiece = { shape: candidate.shape, color };
    if (remaining === 1) return [piece];
    const anchors = shuffled(candidate.anchors, random);
    // Exhaust all anchors on crowded boards; sample up to 4 on open boards.
    const limit = anchors.length <= 8 ? anchors.length : 4;
    for (let idx = 0; idx < limit; idx++) {
      const { board: nextBoard } = applyPlacement(simBoard, placementCells(piece, anchors[idx]), color);
      const rest = findSolvableDeal(nextBoard, remaining - 1, random, level);
      if (rest) return [piece, ...rest];
    }
  }
  return null;
}

/**
 * Deal 3 pieces that are guaranteed to have at least one valid 3-step placement
 * sequence on `board` (including intermediate row/column clears), backtracking
 * out of dead ends on crowded boards, then shuffle the tray order so slot 1
 * isn't always the first required move. An Adventure `level` sets the piece sizes.
 */
export function dealBlocks(board: readonly number[], random = Math.random, level?: number): BlockPiece[] {
  const solved = findSolvableDeal(board, 3, random, level);
  if (solved) return shuffled(solved, random);
  // Only reachable on an artificially 100% full 64-cell board.
  return Array.from({ length: 3 }, () => ({ shape: 0, color: 1 + Math.floor(random() * 6) }));
}
export function newBlocks(random = Math.random, level?: number): BlockState {
  const board = Array<number>(64).fill(0);
  return { board, tray: dealBlocks(board, random, level), score: 0, combo: 0 };
}
export interface BlockMove { state: BlockState; cleared: number[]; lines: number; points: number }
export function placeBlock(state: BlockState, slot: number, anchor: number, random = Math.random, level?: number): BlockMove | null {
  const piece = state.tray[slot];
  if (!piece || !canPlace(state.board, piece, anchor)) return null;
  const cells = placementCells(piece, anchor);
  const { board, cleared, lines } = applyPlacement(state.board, cells, piece.color);
  const combo = lines ? state.combo + 1 : 0;
  const points = cells.length + lines * lines * 10 + (lines ? (combo - 1) * 5 : 0);
  let tray = state.tray.map((p, i) => i === slot ? null : p);
  if (tray.every(p => p === null)) tray = dealBlocks(board, random, level);
  return { state: { board, tray, score: state.score + points, combo }, cleared, lines, points };
}

export const boardFill = (board: readonly number[]) => board.filter(Boolean).length / board.length;

const RESCUE_ROWS = 3;
/** Keeps an Adventure run going: empties the fullest adjacent rows and deals again. */
export function rescueBlocks(state: BlockState, level: number, random = Math.random): BlockState {
  let start = 0, most = -1;
  for (let row = 0; row <= BOARD_SIZE - RESCUE_ROWS; row++) {
    const filled = state.board.slice(row * BOARD_SIZE, (row + RESCUE_ROWS) * BOARD_SIZE).filter(Boolean).length;
    if (filled > most) { most = filled; start = row; }
  }
  const board = state.board.map((cell, i) => {
    const row = Math.floor(i / BOARD_SIZE);
    return row >= start && row < start + RESCUE_ROWS ? 0 : cell;
  });
  return { board, tray: dealBlocks(board, random, level), score: state.score, combo: 0 };
}
