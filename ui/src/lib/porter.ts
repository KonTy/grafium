import { shuffled } from "./shuffle";

/** Chest-pushing rooms for Tbilisi Porter. Every room is searched backwards from its solved state. */
export type Direction = "up" | "right" | "down" | "left";
export const DIRECTIONS: readonly Direction[] = ["up", "right", "down", "left"];
const OPPOSITE: Record<Direction, Direction> = { up: "down", down: "up", left: "right", right: "left" };

interface Push { chest: number; direction: Direction }
export interface PorterRoom {
  cols: number;
  rows: number;
  floor: readonly boolean[];
  goals: readonly number[];
  chests: readonly number[];
  player: number;
  food: number | null;
  /** A complete solution; not always the shortest one. */
  solution: readonly Direction[];
  pushes: number;
  energy: number;
}
export interface PorterState {
  chests: readonly number[];
  player: number;
  food: number | null;
  energy: number;
}

/** Keeping a sample at each depth reaches long solutions quickly, even with five chests. */
const STATES_PER_DEPTH = 80;
const ATTEMPTS = 5, MAX_FAILURES = 50;

export function seededRandom(seed: number): () => number {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Grid = Pick<PorterRoom, "cols" | "rows" | "floor">;
const offset = (cols: number, direction: Direction) =>
  direction === "up" ? -cols : direction === "down" ? cols : direction === "left" ? -1 : 1;

/** Rooms always keep a solid border, so stepping from a floor cell cannot wrap around. */
function distances(grid: Grid, chests: readonly number[], from: number): Int16Array {
  const seen = new Int16Array(grid.floor.length).fill(-1), queue = [from];
  seen[from] = 0;
  const blocked = new Uint8Array(grid.floor.length);
  for (const chest of chests) blocked[chest] = 1;
  for (let head = 0; head < queue.length; head++) {
    for (const direction of DIRECTIONS) {
      const next = queue[head] + offset(grid.cols, direction);
      if (grid.floor[next] && seen[next] < 0 && !blocked[next]) {
        seen[next] = seen[queue[head]] + 1;
        queue.push(next);
      }
    }
  }
  return seen;
}

/** Shortest walk that pushes nothing, or null when the cell cannot be reached. */
export function walkTo(grid: Grid, chests: readonly number[], from: number, to: number): Direction[] | null {
  const steps = distances(grid, chests, to);
  if (chests.includes(to) || steps[from] < 0) return null;
  const path: Direction[] = [];
  for (let at = from; at !== to;) {
    const direction = DIRECTIONS.find(d => steps[at + offset(grid.cols, d)] === steps[at] - 1)!;
    path.push(direction);
    at += offset(grid.cols, direction);
  }
  return path;
}

function carve(level: number, random: () => number): Grid {
  const integer = (min: number, max: number) => min + Math.floor(random() * (max - min + 1));
  const cols = Math.min(13, 9 + Math.floor(level / 2)), rows = Math.min(10, 8 + Math.floor(level / 4));
  const floor = Array<boolean>(cols * rows).fill(false);
  const target = 14 + level * 2.5;
  let count = 0;
  for (let tries = 0; count < target && tries < 60; tries++) {
    const corridor = random() < 0.35;
    const width = corridor ? integer(1, 4) : integer(2, 4), height = corridor && width > 1 ? 1 : integer(2, 3);
    const left = integer(1, cols - 1 - width), top = integer(1, rows - 1 - height);
    const cells: number[] = [];
    for (let y = top; y < top + height; y++) for (let x = left; x < left + width; x++) cells.push(y * cols + x);
    if (count && !cells.some(cell => floor[cell])) continue;
    for (const cell of cells) if (!floor[cell]) { floor[cell] = true; count++; }
  }
  return { cols, rows, floor };
}

interface Node { chests: number[]; reach: Int16Array; player: number; parent?: Node; push?: Push }

/** Pulls chests away from the goals, one push deeper per pass, and returns the deepest pass. */
function explore(grid: Grid, goals: number[], limit: number, random: () => number): { nodes: Node[]; depth: number } {
  const known = new Set<string>();
  const add = (into: Node[], node: Omit<Node, "reach">) => {
    const reach = distances(grid, node.chests, node.player);
    const key = `${node.chests.join()}|${reach.findIndex(step => step >= 0)}`;
    if (known.has(key)) return;
    known.add(key);
    into.push({ ...node, reach });
  };
  let nodes: Node[] = [], depth = 0;
  grid.floor.forEach((open, cell) => {
    if (open && !goals.includes(cell)) add(nodes, { chests: goals, player: cell });
  });
  while (depth < limit) {
    const pulls: Omit<Node, "reach">[] = [], deeper: Node[] = [];
    for (const node of nodes) for (const chest of node.chests) for (const direction of DIRECTIONS) {
      const step = offset(grid.cols, direction), stand = chest + step, back = stand + step;
      if (node.reach[stand] < 0 || !grid.floor[back] || node.chests.includes(back)) continue;
      pulls.push({
        chests: node.chests.map(cell => cell === chest ? stand : cell).sort((a, b) => a - b),
        player: back, parent: node, push: { chest: stand, direction: OPPOSITE[direction] },
      });
    }
    for (const pull of shuffled(pulls, random)) {
      if (deeper.length === STATES_PER_DEPTH) break;
      add(deeper, pull);
    }
    if (!deeper.length) break;
    nodes = deeper;
    depth++;
  }
  return { nodes, depth };
}

function pushesFrom(node: Node): Push[] {
  const pushes: Push[] = [];
  for (let at: Node | undefined = node; at?.push; at = at.parent) pushes.push(at.push);
  return pushes;
}
/** Switching chest or direction is what makes a room a puzzle rather than a long shove. */
const turns = (pushes: Push[], cols: number) => pushes.filter((push, i) =>
  i > 0 && (push.direction !== pushes[i - 1].direction
    || push.chest !== pushes[i - 1].chest + offset(cols, push.direction))).length;

function toMoves(grid: Grid, chests: readonly number[], player: number, pushes: Push[]): Direction[] {
  const moves: Direction[] = [];
  for (const { chest, direction } of pushes) {
    const step = offset(grid.cols, direction);
    moves.push(...walkTo(grid, chests, player, chest - step)!, direction);
    chests = chests.map(cell => cell === chest ? chest + step : cell);
    player = chest;
  }
  return moves;
}

export function porterRoom(level: number, random = Math.random): PorterRoom {
  const pick = <T>(items: readonly T[]) => items[Math.floor(random() * items.length)];
  const chestCount = Math.min(5, 1 + Math.floor((level + 1) / 2.5));
  const targetPushes = Math.round(2 + level * 2.2);
  let best: { grid: Grid; goals: number[]; node: Node; pushes: Push[]; quality: number } | undefined;
  for (let attempt = 0; attempt < ATTEMPTS || !best; attempt++) {
    // A stuck random source would otherwise carve the same unusable room forever.
    if (attempt === MAX_FAILURES) random = seededRandom(level);
    const grid = carve(level, random);
    const cells = grid.floor.flatMap((open, cell) => open ? [cell] : []);
    const near = distances(grid, [], pick(cells));
    const goals = cells.sort((a, b) => near[a] - near[b]).slice(0, chestCount).sort((a, b) => a - b);
    const { nodes, depth } = explore(grid, goals, targetPushes, random);
    if (depth === 0) continue;
    for (let i = 0; i < 25; i++) {
      const node = pick(nodes), pushes = pushesFrom(node);
      const solved = node.chests.filter(cell => goals.includes(cell)).length;
      const quality = depth + turns(pushes, grid.cols) - solved * 4;
      if (!best || quality > best.quality) best = { grid, goals, node, pushes, quality };
    }
  }
  const { grid, goals, node, pushes } = best;
  const reach = distances(grid, node.chests, node.player);
  const reachable = grid.floor.flatMap((_, cell) => reach[cell] >= 0 ? [cell] : []);
  const player = pick(reachable);
  const solution = toMoves(grid, node.chests, player, pushes);
  const spots = reachable.filter(cell => cell !== player && !goals.includes(cell));
  return {
    ...grid, goals, chests: node.chests, player, solution, pushes: pushes.length,
    food: level >= 3 && spots.length ? pick(spots) : null,
    energy: 60 + solution.length * 3,
  };
}

export const enterRoom = (room: PorterRoom): PorterState =>
  ({ chests: room.chests, player: room.player, food: room.food, energy: room.energy });
export const roomSolved = (room: PorterRoom, state: PorterState) => room.goals.every(goal => state.chests.includes(goal));

/** Walking costs one energy and pushing two. Returns null when the way is blocked. */
export function stepPorter(room: PorterRoom, state: PorterState, direction: Direction): PorterState | null {
  const step = offset(room.cols, direction), player = state.player + step;
  if (!room.floor[player]) return null;
  const pushing = state.chests.includes(player);
  if (pushing && (!room.floor[player + step] || state.chests.includes(player + step))) return null;
  const ate = state.food === player;
  const energy = Math.max(0, state.energy - (pushing ? 2 : 1)) + (ate ? Math.round(room.energy / 3) : 0);
  return {
    player, energy: Math.min(room.energy, energy), food: ate ? null : state.food,
    chests: pushing ? state.chests.map(cell => cell === player ? player + step : cell) : state.chests,
  };
}

/** The direction from the porter to a neighbouring cell. */
export const directionTo = (room: PorterRoom, from: number, to: number): Direction | undefined =>
  DIRECTIONS.find(direction => from + offset(room.cols, direction) === to);
