import { describe, expect, it } from "vitest";
import { chooseMate, judgeMove, MATE_BOOKS, MATE_LENGTHS, MATE_PUZZLES, matePosition } from "./mates";

describe("checkmate puzzles", () => {
  it("fills five books that run from easy to hard", () => {
    for (const mate of MATE_LENGTHS) {
      const book = MATE_BOOKS[mate];
      expect(book).toHaveLength(600);
      expect(book.every((puzzle, i) => puzzle.number === i + 1 && puzzle.moves.length === mate * 2 && (!i || puzzle.rating >= book[i - 1].rating))).toBe(true);
    }
    expect(new Set(MATE_PUZZLES.map(({ id }) => id)).size).toBe(3000);
  });
  it("ends every puzzle in checkmate by legal moves", () => {
    for (const puzzle of MATE_PUZZLES) expect(matePosition(puzzle, puzzle.moves.length).isCheckmate(), puzzle.id).toBe(true);
  }, 60_000);
  it("accepts the answer and any mate, and refuses other moves", () => {
    const puzzle = MATE_BOOKS[3][299];
    const verdicts = matePosition(puzzle, 1).moves({ verbose: true }).map(move => [move.lan, judgeMove(puzzle, 1, move)]);
    expect(verdicts.filter(([, verdict]) => verdict !== "wrong")).toEqual([[puzzle.moves[1], "right"]]);
    const mates = MATE_BOOKS[1].map(item => matePosition(item, 1).moves({ verbose: true }).filter(move => judgeMove(item, 1, move) === "mate").length);
    expect(Math.min(...mates)).toBeGreaterThan(0);
  }, 60_000);
  it("chooses unseen puzzles near the level", () => {
    const easy = chooseMate(1, new Set(), () => 0), hard = chooseMate(20, new Set(), () => 0);
    expect(easy.rating).toBeLessThan(600);
    expect(hard.rating).toBeGreaterThan(2300);
    expect(chooseMate(1, new Set([easy.id]), () => 0).id).not.toBe(easy.id);
    expect(chooseMate(1, new Set(MATE_PUZZLES.map(({ id }) => id)), () => 0)).toBeDefined();
  });
});
