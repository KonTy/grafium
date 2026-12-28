import { Chess, type Move, type Square } from "chess.js";
import source from "./matePuzzles.txt?raw";

/** Checkmate puzzles from real games: the opponent has just moved, and the player mates in a fixed number of moves. */
export interface MatePuzzle {
  id: string;
  mate: number;
  /** Position in its book, from 1. Books run from easy to hard and never change order. */
  number: number;
  rating: number;
  fen: string;
  /** The opponent's last move, then the player's and the opponent's moves in turn. */
  moves: readonly string[];
}

const parsed = source.split("\n").filter(line => line && !line.startsWith("#")).map(line => {
  const [mate, rating, id, board, side, castling, passant, moves] = line.split(" ");
  return { id, mate: Number(mate), rating: Number(rating), fen: `${board} ${side} ${castling} ${passant} 0 1`, moves: moves.split(",") };
});
export const MATE_LENGTHS = [1, 2, 3, 4, 5] as const;
export type MateLength = (typeof MATE_LENGTHS)[number];
const book = (mate: MateLength): readonly MatePuzzle[] => parsed.filter(puzzle => puzzle.mate === mate).map((puzzle, i) => ({ ...puzzle, number: i + 1 }));
export const MATE_BOOKS: Readonly<Record<MateLength, readonly MatePuzzle[]>> = { 1: book(1), 2: book(2), 3: book(3), 4: book(4), 5: book(5) };
export const MATE_PUZZLES: readonly MatePuzzle[] = MATE_LENGTHS.flatMap(mate => MATE_BOOKS[mate]);

export const PROMOTIONS = ["q", "r", "b", "n"] as const;
const unpack = (move: string) => ({ from: move.slice(0, 2), to: move.slice(2, 4), promotion: move[4] });

/** The position after the first `played` moves of the puzzle; 1 is where the player starts. */
export function matePosition(puzzle: MatePuzzle, played: number): Chess {
  const chess = new Chess(puzzle.fen);
  for (const move of puzzle.moves.slice(0, played)) chess.move(unpack(move));
  return chess;
}
export const legalMoves = (chess: Chess, from: Square): Move[] => chess.moves({ square: from, verbose: true });

/** Every move but the last has one answer; any checkmate finishes the puzzle. */
export function judgeMove(puzzle: MatePuzzle, played: number, move: Move): "mate" | "right" | "wrong" {
  if (new Chess(move.after).isCheckmate()) return "mate";
  return move.lan === puzzle.moves[played] ? "right" : "wrong";
}

const EASIEST = 400, STEP = 100, NEAREST = 12;
/** A random puzzle rated close to the Adventure level. */
export function chooseMate(level: number, seen: ReadonlySet<string>, random = Math.random): MatePuzzle {
  const fresh = MATE_PUZZLES.filter(({ id }) => !seen.has(id));
  const target = EASIEST + STEP * level;
  const nearest = [...(fresh.length ? fresh : MATE_PUZZLES)].sort((a, b) => Math.abs(a.rating - target) - Math.abs(b.rating - target)).slice(0, NEAREST);
  return nearest[Math.floor(random() * nearest.length)];
}
