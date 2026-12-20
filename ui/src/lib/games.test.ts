import { describe, expect, it } from "vitest";
import { arithmeticQuestion, mathLevel, newBlocks, placeBlock, canPlace, blocksOver, BLOCK_SHAPES, type BlockState } from "./games";
import { nBackTrials, scoreNBack, spanSequence, expectedSpan, patternQuestion } from "./memoryGames";

function randomSeed(seed: number) {
  return () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 0x100000000; };
}
describe("arithmetic progression", () => {
  it("unlocks operators every five correct answers and keeps division exact", () => {
    expect([0, 4, 5, 10, 15, 20].map(mathLevel)).toEqual([1, 1, 2, 3, 4, 5]);
    const random = randomSeed(4);
    for (let level = 1; level <= 20; level++) {
      for (let i = 0; i < 50; i++) {
        const q = arithmeticQuestion(level, random);
        expect(Number.isInteger(q.answer)).toBe(true);
        expect(q.answer).toBeGreaterThanOrEqual(0);
        if (level <= 4) expect(q.operation).toBe(["+", "−", "×", "÷"][level - 1]);
        const computed = q.operation === "+" ? q.left + q.right : q.operation === "−"
          ? q.left - q.right : q.operation === "×" ? q.left * q.right : q.left / q.right;
        expect(q.answer).toBe(computed);
        if (q.operation === "÷") expect(q.right).toBeGreaterThan(0);
      }
    }
  });
});

describe("block placement", () => {
  const single = { shape: 0, color: 2 };
  it("rejects overlap and edge wrapping without mutating the board", () => {
    const game = newBlocks(() => 0);
    const before = structuredClone(game);
    expect(canPlace(game.board, { shape: 1, color: 1 }, 7)).toBe(false);
    game.board[0] = 4;
    expect(placeBlock(game, 0, 0)).toBeNull();
    expect(game.tray).toEqual(before.tray);
    expect(game.score).toBe(0);
    expect(canPlace(game.board, single, -1)).toBe(false);
  });
  it("clears an intersecting row and column simultaneously, counts each line once", () => {
    const game: BlockState = { board: Array(64).fill(0), tray: [single, single, null], score: 0, combo: 1 };
    for (let i = 1; i < 8; i++) { game.board[i] = 1; game.board[i * 8] = 1; }
    const move = placeBlock(game, 0, 0)!;
    expect(move.lines).toBe(2);
    expect(move.cleared).toHaveLength(15);
    expect(move.points).toBe(46);
    expect(move.state.board.every(v => v === 0)).toBe(true);
    expect(game.board[1]).toBe(1);
    expect(move.state.tray).toEqual([null, single, null]);
    expect(move.state.combo).toBe(2);
  });
  it("refills only after the last piece and tests game over against every remaining piece", () => {
    const game: BlockState = { board: Array(64).fill(1), tray: [single, { shape: 9, color: 3 }, null], score: 0, combo: 2 };
    game.board[63] = 0;
    expect(blocksOver(game)).toBe(false);
    expect(blocksOver({ ...game, tray: [null, game.tray[1], null] })).toBe(true);
    const empty = { ...newBlocks(() => 0), tray: [null, null, single], combo: 2 };
    const move = placeBlock(empty, 2, 0, () => 0)!;
    expect(move.state.tray).toHaveLength(3);
    expect(move.state.tray.every(Boolean)).toBe(true);
    expect(move.state.combo).toBe(0);
    expect(move.points).toBe(1);
  });
  it("uses only in-bounds unique piece cells", () => {
    for (const shape of BLOCK_SHAPES) {
      expect(new Set(shape.cells.map(([r, c]) => r * 8 + c)).size).toBe(shape.cells.length);
      expect(shape.cells.every(([r, c]) => r >= 0 && c >= 0 && r < 8 && c < 8)).toBe(true);
    }
  });
});

describe("memory and reasoning engines", () => {
  it("generates exactly six independent N-back targets per channel without accidental matches", () => {
    for (let n = 1; n <= 4; n++) {
      const trials = nBackTrials(n, randomSeed(n));
      expect(trials).toHaveLength(20 + n);
      for (const key of ["position", "tone"] as const) {
        expect(trials.slice(n).filter((trial, i) => trial[key] === trials[i][key])).toHaveLength(6);
      }
      const perfect = trials.map((trial, i) => ({ position: i >= n && trial.position === trials[i - n].position, tone: i >= n && trial.tone === trials[i - n].tone }));
      expect(scoreNBack(trials, perfect, n).score).toBe(100);
      expect(scoreNBack(trials, trials.map(() => ({ position: false, tone: false })), n).score).toBe(50);
      const allPressed = scoreNBack(trials, trials.map(() => ({ position: true, tone: true })), n);
      expect(allPressed.score).toBe(50);
      expect(allPressed.tone.falseAlarms).toBe(14);
      expect(allPressed.position.hits).toBe(6);
    }
  });
  it("generates replayable spans and reverses the answer without changing the presentation", () => {
    const sequence = spanSequence(12, randomSeed(7));
    expect(sequence).toHaveLength(12);
    expect(sequence.every((v, i) => v >= 1 && v <= 9 && v !== sequence[i - 1])).toBe(true);
    expect(expectedSpan(sequence, "spatial")).toEqual(sequence);
    expect(expectedSpan(sequence, "reverse")).toEqual([...sequence].reverse());
    expect(expectedSpan(sequence, "digits")).toEqual(sequence);
  });
  it("produces unique choices containing the correct numeric or matrix continuation", () => {
    const random = randomSeed(17);
    for (let run = 0; run < 50; run++) {
      for (let round = 0; round < 10; round++) {
        const q = patternQuestion(round, random);
        expect(new Set(q.choices).size).toBe(4);
        expect(q.choices.filter(x => x === q.answer)).toHaveLength(1);
        if (q.kind === "matrix") {
          const count = (mask: number) => mask.toString(2).replaceAll("0", "").length;
          expect(q.choices.every(mask => count(mask) === count(q.answer))).toBe(true);
          const combined = (a: number, b: number) => round >= 5 ? a ^ b : a | b;
          expect(q.sequence[2]).toBe(combined(q.sequence[0], q.sequence[1]));
          expect(q.sequence[5]).toBe(combined(q.sequence[3], q.sequence[4]));
          expect(q.answer).toBe(combined(q.sequence[6], q.sequence[7]));
        } else {
          const all = [...q.sequence, q.answer], step = all[1] - all[0];
          for (let i = 1; i < all.length; i++) {
            const expected = round === 0 ? all[i - 1] + step : round === 2
              ? all[i - 1] + (i % 2 ? step : step + 3) : round === 4
              ? all[i - 1] + i * step : all[i - 1] * 2 + (all[1] - all[0] * 2);
            expect(all[i]).toBe(expected);
          }
        }
      }
    }
  });
});
