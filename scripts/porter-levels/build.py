#!/usr/bin/env python3
"""Build ui/src/lib/porterLevels.txt, the rated map ladder for Tbilisi Porter.

usage: build.py SOURCE_DIR

SOURCE_DIR holds, extracted into folders of the same name, the archives
microban, microban2-4, sasquatch and sasquatch2-12 from http://sokobano.de/sets/
and, from google-deepmind/boxoban-levels, hard/000-003.txt as h0-h3.txt and
medium/train/000-005.txt as d0-d5.txt. Needs g++ with C++20.

Room names and the Adventure course in ui/src/lib/porter.ts follow from this file:
a different set of maps renames rooms that players have shared.
"""
import collections
import math
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUTPUT = HERE.parents[1] / "ui/src/lib/porterLevels.txt"
MAX_COLS, MAX_ROWS, MAX_BOXES = 16, 13, 12  # still comfortable on a phone
LEVELS, EASIEST, PER_LEVEL = 24, 5.0, 200
LEVEL_STEP = 1.25
MEDIUM_PER_FILE = 700
DIGITS = "0123456789abcdefghijklmnopqrstuvwxyz"
HEADER = """\
# Sokoban maps for Tbilisi Porter, rated by scripts/porter-levels. Generated; do not edit.
# m*, s*: Microban and Sasquatch by David W. Skinner, freely distributable with credit.
# h*, d*: Boxoban hard and medium levels by DeepMind, Apache License 2.0.
# id level cols map solution (map: run-length, '-' is floor; solution: box cell, direction, count)
"""


def normalise(rows):
    """Keep what the player can reach inside a solid border, or None if the map is unsuitable."""
    width = max(map(len, rows))
    cells = {(x, y): c for y, row in enumerate(rows) for x, c in enumerate(row.ljust(width))}
    players = [at for at, c in cells.items() if c in "@+"]
    if len(players) != 1:
        return None
    inside, queue = {players[0]}, [players[0]]
    for x, y in queue:
        for at in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if at not in cells:
                return None
            if at not in inside and cells[at] != "#":
                inside.add(at)
                queue.append(at)
    xs, ys = [x for x, _ in inside], [y for _, y in inside]
    cols, height = max(xs) - min(xs) + 3, max(ys) - min(ys) + 3
    text = "".join(
        cells[x, y] if (x, y) in inside else "#"
        for y in range(min(ys) - 1, max(ys) + 2) for x in range(min(xs) - 1, max(xs) + 2))
    boxes = text.count("$") + text.count("*")
    goals = text.count(".") + text.count("*") + text.count("+")
    if boxes != goals or boxes > MAX_BOXES or "$" not in text or cols > MAX_COLS or height > MAX_ROWS:
        return None
    return cols, height, text


def read_maps(source):
    for prefix, name, count in (("m", "microban", 4), ("s", "sasquatch", 12)):
        for number in range(1, count + 1):
            path = next((source / f"{name}{number if number > 1 else ''}").iterdir())
            index, rows = 0, []
            for line in path.read_text("latin1").splitlines() + [""]:
                if re.fullmatch(r"[ #@+$*.]*#[ #@+$*.]*", line):
                    rows.append(line)
                elif rows:
                    index += 1
                    yield f"{prefix}{number}-{index}", rows
                    rows = []
    for path in sorted(source.glob("[hd][0-9].txt")):
        for part in path.read_text().split(";")[1:]:
            number, *rows = part.strip("\n").split("\n")
            if path.stem[0] == "h" or int(number) < MEDIUM_PER_FILE:
                yield f"{path.stem[0]}{int(path.stem[1]) * 1000 + int(number)}", [row for row in rows if row]


def solve(maps):
    with tempfile.TemporaryDirectory() as folder:
        solver = f"{folder}/solver"
        subprocess.run(["g++", "-O3", "-std=c++20", "-pthread", "-o", solver, HERE / "solver.cpp"], check=True)
        lines = "".join(f"{key}\t{cols}\t{rows}\t{text}\n" for key, (cols, rows, text) in maps.items())
        result = subprocess.run([solver], input=lines, capture_output=True, text=True, check=True).stdout
    for line in result.splitlines():
        key, expanded, bound, pushes = line.split("\t")
        yield key, int(expanded), int(bound), [tuple(map(int, push.split(","))) for push in pushes.split()]


def rate(cols, expanded, bound, pushes):
    """Search effort, changes of box or direction, and pushes that lead away from the goals."""
    step = (-cols, 1, cols, -1)
    runs = []
    for cell, direction in pushes:
        if runs and runs[-1][1] == direction and runs[-1][0] + step[direction] * runs[-1][2] == cell:
            runs[-1][2] += 1
        else:
            runs.append([cell, direction, 1])
    switches = sum(a[0] + step[a[1]] * a[2] != b[0] for a, b in zip(runs, runs[1:]))
    rating = math.log2(expanded + 1) + 1.5 * math.log2(switches + 1) + 0.25 * min(len(pushes) - bound, 24)
    return rating, runs


def main():
    maps, seen = {}, set()
    for key, rows in read_maps(Path(sys.argv[1])):
        level = normalise(rows)
        if level and level[2] not in seen:
            seen.add(level[2])
            maps[key] = level
    ladder = collections.defaultdict(list)
    for key, expanded, bound, pushes in solve(maps):
        cols, _, text = maps[key]
        rating, runs = rate(cols, expanded, bound, pushes)
        level = max(1, min(LEVELS, 1 + int((rating - EASIEST) / LEVEL_STEP)))
        packed = re.sub(r"(.)\1+", lambda m: f"{len(m[0])}{m[1]}", text.replace(" ", "-"))
        solution = "".join(
            DIGITS[cell // 36] + DIGITS[cell % 36] + "urdl"[direction] + DIGITS[count] for cell, direction, count in runs)
        ladder[level].append((key, f"{key} {level} {cols} {packed} {solution}\n"))
    with OUTPUT.open("w") as output:
        output.write(HEADER)
        for level in sorted(ladder):
            # Hand-made maps first, then the hard Boxoban set, then medium.
            chosen = sorted(ladder[level], key=lambda item: ("mshd".index(item[0][0]), item[0]))[:PER_LEVEL]
            output.writelines(line for _, line in chosen)
            print(level, len(chosen), collections.Counter(key[0] for key, _ in chosen))


if __name__ == "__main__":
    main()
