#!/usr/bin/env python3
"""Build ui/src/lib/matePuzzles.txt, the puzzle books for Checkmate.

usage: zstd -dc lichess_db_puzzle.csv.zst | build.py STOCKFISH > ui/src/lib/matePuzzles.txt

The puzzles come from https://database.lichess.org/#puzzles (CC0). Stockfish confirms that
every move but the last is the only one that mates in time; the game accepts any final mate.
Players share puzzles by book and number, so a rebuilt file changes what a number means.
"""
import collections
import csv
import re
import subprocess
import sys

BOOK_SIZE, BANDS, MAX_PIECES, DEPTH = 600, 20, 16, 16
HEADER = """\
# Checkmate puzzles from https://database.lichess.org/#puzzles (CC0), chosen by scripts/chess-mates. Generated; do not edit.
# mate-in rating lichess-id board side castling en-passant moves (the first move is the opponent's)
"""


class Engine:
    def __init__(self, path):
        self.process = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.send("setoption name MultiPV value 2")

    def send(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def mates(self, fen, moves):
        """Moves to mate for the best two lines; None where a line does not mate."""
        self.send(f"position fen {fen} moves {' '.join(moves)}")
        self.send(f"go depth {DEPTH}")
        lines = {}
        for output in self.process.stdout:
            if output.startswith("bestmove"):
                return lines.get("1"), lines.get("2")
            line = re.search(r" multipv (\d) score (\w+) (-?\d+)", output)
            if line:
                lines[line[1]] = int(line[3]) if line[2] == "mate" and int(line[3]) > 0 else None


def sound(engine, fen, moves):
    for played in range(1, len(moves) - 1, 2):
        left = (len(moves) - played + 1) // 2
        first, second = engine.mates(fen, moves[:played])
        if first != left or (second is not None and second <= left):
            return False
    return True


def main():
    engine = Engine(sys.argv[1])
    books = collections.defaultdict(list)
    for key, fen, moves, rating, deviation, popularity, plays, themes, *_ in csv.reader(sys.stdin):
        mate = re.search(r"\bmateIn([1-5])\b", themes)
        # A settled rating and good votes: many people played these and liked them.
        if not mate or int(deviation) >= 90 or int(popularity) < 88 or int(plays) < 300:
            continue
        pieces = sum(map(str.isalpha, fen.split()[0]))
        if pieces <= MAX_PIECES and len(moves.split()) == 2 * int(mate[1]):
            books[int(mate[1])].append((int(rating), pieces, key, fen, moves.split()))
    sys.stdout.write(HEADER)
    for mate, puzzles in sorted(books.items()):
        # Even steps from easy to hard; within a step the emptiest boards, as in endgame books.
        puzzles.sort()
        low, high = puzzles[len(puzzles) // 100][0], puzzles[-1 - len(puzzles) // 100][0]
        bands = collections.defaultdict(list)
        for puzzle in puzzles:
            bands[max(0, min(BANDS - 1, (puzzle[0] - low) * BANDS // (high - low + 1)))].append(puzzle)
        chosen, open_bands, refused = [], sorted(bands.values(), key=len), 0
        for i, band in enumerate(open_bands):
            share = (BOOK_SIZE - len(chosen)) // (len(open_bands) - i)
            for puzzle in sorted(band, key=lambda puzzle: (puzzle[1], puzzle[2])):
                if not share:
                    break
                if sound(engine, puzzle[3], puzzle[4]):
                    chosen.append(puzzle)
                    share -= 1
                else:
                    refused += 1
        for rating, _, key, fen, moves in sorted(chosen):
            print(mate, rating, key, *fen.split()[:4], ",".join(moves))
        print(f"mate in {mate}: {len(puzzles)} candidates, {refused} refused, {len(chosen)} chosen", file=sys.stderr)
    engine.send("quit")


if __name__ == "__main__":
    main()
