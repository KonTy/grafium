import { describe, expect, it } from "vitest";
import { advanceReviews, adventureQuestion, arithmeticQuestion, completeReview, mathLevel, questionText, scheduleMissedReview } from "./numberRush";
import { ADVENTURE_PACES, nextLevel, type AdventureGame } from "./adventure";
import { boardFill, rescueBlocks, newBlocks, placeBlock, canPlace, blocksOver, BLOCK_SHAPES, dealBlocks, snapBlockAnchor, type BlockPiece, type BlockState } from "./blockBloom";
import { ADVENTURE_CUES, adventurePattern, nBackLevel, nBackOutcome, nBackTrials, scoreNBack, spanLevel, spanSequence, expectedSpan, patternQuestion } from "./memoryGames";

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
  it("produces exact integer answers, and grows into multi-term sums", () => {
    const random = randomSeed(77);
    let sawLongSum = false;
    for (const difficulty of [1, 4, 8, 12]) {
      for (let i = 0; i < 100; i++) {
        const question = adventureQuestion(difficulty, random);
        expect(Number.isInteger(question.answer)).toBe(true);
        expect(question.answer).toBeGreaterThanOrEqual(0);
        if (question.operands) {
          sawLongSum = true;
          expect(question.operands.length).toBeGreaterThanOrEqual(3);
        }
      }
    }
    expect(sawLongSum).toBe(true);
  });
  it("returns a missed question after its gap, then at longer gaps, and retires it", () => {
    const missed = { left: 96, right: 12, operation: "÷" as const, answer: 8 };
    const other = { left: 1, right: 1, operation: "+" as const, answer: 2 };
    let reviews = advanceReviews(scheduleMissedReview([], missed), missed);
    expect(questionText(reviews[0].question)).toBe("96 ÷ 12");
    for (const gap of [2, 4, 8]) {
      for (let i = 0; i < gap; i++) {
        expect(reviews[0].dueIn).toBe(gap - i);
        reviews = advanceReviews(reviews, other);
      }
      expect(reviews[0].dueIn).toBe(0);
      reviews = advanceReviews(completeReview(reviews, missed), missed);
    }
    expect(reviews).toEqual([]);
  });
  it("restarts at the shortest gap when a review is missed again", () => {
    const missed = { left: 7, right: 8, operation: "×" as const, answer: 56 };
    const later = completeReview(scheduleMissedReview([], missed), missed);
    expect(later[0].dueIn).toBe(4);
    const again = scheduleMissedReview(later, missed);
    expect(again).toHaveLength(1);
    expect(again[0].dueIn).toBe(2);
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
  it("snaps a dragged piece to the closest valid slot and cancels far off-board", () => {
    const board = Array<number>(64).fill(0);
    const square = { shape: 9, color: 3 }; // 2x2
    // Slightly off-center around (2, 3) snaps to (2, 3) -> anchor 19.
    expect(snapBlockAnchor(board, square, 2.35, 2.7)).toBe(2 * 8 + 3);
    // Block (2, 3) so the 2x2 can no longer sit at (2, 3); snaps to nearest valid neighbor (1, 3) or (2, 4).
    board[2 * 8 + 3] = 1;
    expect(snapBlockAnchor(board, square, 2.1, 3.4)).toBe(2 * 8 + 4);
    // Dragged well outside the board returns null so release cancels cleanly.
    expect(snapBlockAnchor(board, square, 9.5, 3.0)).toBeNull();
  });
  it("always deals a solvable combination of 3 pieces even on tightly packed boards", () => {
    function canSolveAll(board: readonly number[], pieces: readonly BlockPiece[]): boolean {
      if (pieces.length === 0) return true;
      for (let i = 0; i < pieces.length; i++) {
        const piece = pieces[i];
        const rest = pieces.filter((_, idx) => idx !== i);
        for (let a = 0; a < 64; a++) {
          if (!canPlace(board, piece, a)) continue;
          const move = placeBlock({ board: [...board], tray: [piece, null, null], score: 0, combo: 0 }, 0, a, () => 0);
          if (move && canSolveAll(move.state.board, rest)) return true;
        }
      }
      return false;
    }

    const random = randomSeed(42);
    // Test 30 tight boards with 8 scattered open cells (1 per row/col).
    for (let trial = 0; trial < 30; trial++) {
      const board = Array<number>(64).fill(1);
      for (let r = 0; r < 8; r++) board[r * 8 + ((r + trial) % 8)] = 0;
      const tray = dealBlocks(board, random);
      expect(tray).toHaveLength(3);
      expect(canSolveAll(board, tray)).toBe(true);
    }
    // Test dead-end trap boards: only a 2x2 pocket open, so picking Square first
    // would fill all 4 cells and dead-end without backtracking.
    for (let trial = 0; trial < 20; trial++) {
      const tiny = Array<number>(64).fill(1);
      tiny[0] = 0; tiny[1] = 0; tiny[8] = 0; tiny[9] = 0;
      const tray = dealBlocks(tiny, random);
      expect(tray).toHaveLength(3);
      expect(canSolveAll(tiny, tray)).toBe(true);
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

describe("adventure difficulty", () => {
  const games = Object.keys(ADVENTURE_PACES) as AdventureGame[];
  it.each(games)("%s rises on success, faster in a streak, eases on failure and stays in range", game => {
    const { max } = ADVENTURE_PACES[game];
    expect(nextLevel(game, 5, true, 1)).toBeGreaterThan(5);
    expect(nextLevel(game, 5, true, 3)).toBeGreaterThanOrEqual(nextLevel(game, 5, true, 1));
    expect(nextLevel(game, 5, false, 0)).toBeLessThan(5);
    expect(nextLevel(game, 5, false, 0)).toBeGreaterThanOrEqual(4);
    expect(nextLevel(game, max, true, 9)).toBe(max);
    expect(nextLevel(game, 1, false, 0)).toBe(1);
  });
  it.each(games)("%s settles near a player's ability instead of running away", game => {
    const random = randomSeed(9), ability = 5;
    let level = 1, streak = 0, total = 0;
    for (let i = 0; i < 3000; i++) {
      const success = random() < 1 / (1 + Math.exp((level - ability) * 1.5));
      streak = success ? streak + 1 : 0;
      level = nextLevel(game, level, success, streak);
      if (i >= 1000) total += level;
    }
    expect(Math.abs(total / 2000 - ability)).toBeLessThan(1.5);
  });
  it("deals larger blocks at higher levels and always recovers a stuck board", () => {
    const random = randomSeed(3), empty = Array<number>(64).fill(0);
    const size = (level: number) => {
      let cells = 0;
      for (let i = 0; i < 200; i++) for (const p of dealBlocks(empty, random, level)) cells += BLOCK_SHAPES[p.shape].cells.length;
      return cells / 600;
    };
    expect(size(10)).toBeGreaterThan(size(1) + 1.5);
    const stuck: BlockState = { board: Array(64).fill(1), tray: [{ shape: 10, color: 1 }, null, null], score: 90, combo: 2 };
    const saved = rescueBlocks(stuck, 4, random);
    expect(blocksOver(saved)).toBe(false);
    expect(saved.score).toBe(90);
    expect(boardFill(saved.board)).toBe(40 / 64);
  });
  it("maps levels to steadily harder memory rounds", () => {
    expect(nBackLevel(1)).toEqual({ n: 1, cueMs: 3000 });
    expect(nBackLevel(3)).toEqual({ n: 1, cueMs: 2200 });
    expect(nBackLevel(4)).toEqual({ n: 2, cueMs: 3000 });
    expect([95, 70, 50].map(nBackOutcome)).toEqual([true, null, false]);
    expect(nBackTrials(2, randomSeed(1), ADVENTURE_CUES)).toHaveLength(14);
    expect(spanLevel(1, () => .99)).toEqual({ length: 3, cueMs: 600, mode: "spatial" });
    expect(spanLevel(20, () => .99)).toEqual({ length: 12, cueMs: 420, mode: "reverse" });
  });
  it("generates valid patterns at every level", () => {
    const random = randomSeed(5);
    for (let level = 1; level <= 12; level += .5) for (let i = 0; i < 60; i++) {
      const q = adventurePattern(level, random);
      expect(new Set(q.choices).size).toBe(4);
      expect(q.choices).toContain(q.answer);
      if (level < 2) expect(q.explanation).toMatch(/^Add/);
      if (q.kind === "numbers") expect(q.answer).toBeGreaterThan(q.sequence.at(-1)!);
    }
  });
});
