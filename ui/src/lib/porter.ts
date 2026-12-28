import levels from "./porterLevels.txt?raw";

/** Chest-pushing rooms for Tbilisi Porter, read from a ladder of rated Sokoban maps. */
export type Direction = "up" | "right" | "down" | "left";
export const DIRECTIONS: readonly Direction[] = ["up", "right", "down", "left"];

interface Push { chest: number; direction: Direction }
export interface PorterRoom {
  cols: number;
  rows: number;
  floor: readonly boolean[];
  goals: readonly number[];
  chests: readonly number[];
  player: number;
  food: number | null;
  /** A complete solution using the fewest pushes. */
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

export interface PorterMap { id: string; level: number; cols: number; map: string; solution: string }
export const PORTER_MAPS: readonly PorterMap[] = levels.split("\n").filter(line => line && !line.startsWith("#")).map(line => {
  const [id, level, cols, map, solution] = line.split(" ");
  return { id, level: Number(level), cols: Number(cols), map, solution };
});
/** David W. Skinner's first set in its own order, which introduces one idea at a time. */
export const MICROBAN: readonly PorterMap[] = PORTER_MAPS.filter(map => map.id.startsWith("m1-"))
  .sort((a, b) => Number(a.id.slice(3)) - Number(b.id.slice(3)));

const SETS: Record<string, string> = { m: "Microban", s: "Sasquatch", h: "Boxoban", d: "Boxoban" };
export function mapCredit({ id }: PorterMap): string {
  const [set, number] = id.split("-");
  return number ? `${SETS[id[0]]} ${set.slice(1)} #${number} by David W. Skinner` : `Boxoban ${id[0] === "h" ? "hard" : "medium"} #${id.slice(1)} by DeepMind`;
}

const ADJECTIVES = ("Amber Ancient Blue Brave Bright Calm Clever Copper Crimson Crooked Curious Dancing Dusty Early Emerald Faithful Foggy "
  + "Forgotten Frosty Gentle Golden Grand Happy Hidden Honest Humble Hungry Jolly Lazy Little Lonely Lucky Merry Midnight Misty Noble Old "
  + "Patient Proud Quiet Restless Rusty Secret Silver Sleepy Stubborn Sunny Velvet Wandering Wild").split(" ");
const NOUNS = ("Balcony Bakery Bathhouse Bazaar Bell Boulder Bridge Caravan Castle Cellar Chapel Churchkhela Citadel Courtyard Duduk Eagle Falcon "
  + "Fig Fortress Fountain Funicular Garden Goat Grapevine Harvest Horseman Khachapuri Khinkali Lantern Lari Mill Monastery Mountain Mulberry "
  + "Narikala Orchard Persimmon Pomegranate Quince River Saddle Shepherd Staircase Sulphur Supra Tamada Tower Vineyard Walnut Wolf").split(" ");
/** Players share rooms by name, so changing the words or the set of maps would send them to different rooms. */
const NAMES = new Map(PORTER_MAPS.map(map => map.id).sort().map((id, i) => {
  const pair = i * 1009 % (ADJECTIVES.length * NOUNS.length);
  return [id, `${ADJECTIVES[pair % ADJECTIVES.length]} ${NOUNS[Math.floor(pair / ADJECTIVES.length)]}`];
}));
export const mapName = ({ id }: PorterMap): string => NAMES.get(id)!;

const COURSE_ROOMS = 10;
const pushCount = ({ solution }: PorterMap) => solution.match(/..[urdl]./g)!.reduce((sum, run) => sum + parseInt(run[3], 36), 0);
/** The Adventure course: the same rooms in the same order for everyone, ten from each level, shortest solution first. */
export const COURSE: readonly PorterMap[] = [...new Set(PORTER_MAPS.map(map => map.level))].sort((a, b) => a - b)
  .flatMap(level => PORTER_MAPS.filter(map => map.level === level).slice(0, COURSE_ROOMS).sort((a, b) => pushCount(a) - pushCount(b)));
const COURSE_NUMBERS = new Map(COURSE.map((map, i) => [map.id, i + 1]));
export const courseNumber = ({ id }: PorterMap): number | undefined => COURSE_NUMBERS.get(id);

/** Maps whose name, author or number contains every word. An exact Adventure room number comes first. */
export function findMaps(query: string): PorterMap[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const number = Number(query.trim().replace(/^room\s+/i, ""));
  const matches = PORTER_MAPS.filter(map => {
    const text = `${mapName(map)} ${mapCredit(map)}`.toLowerCase();
    return words.every(word => text.includes(word));
  });
  const room = COURSE[number - 1];
  return room ? [room, ...matches.filter(map => map !== room)] : matches;
}

/** Repeatable randomness, so a replayed or shared room is the same for everyone. */
export function seededRandom(seed: string): () => number {
  let state = 2166136261;
  for (const character of seed) state = Math.imul(state ^ character.charCodeAt(0), 16777619);
  return () => {
    state = state + 0x6d2b79f5 | 0;
    let value = Math.imul(state ^ state >>> 15, 1 | state);
    value = value + Math.imul(value ^ value >>> 7, 61 | value) ^ value;
    return ((value ^ value >>> 14) >>> 0) / 4294967296;
  };
}

/** A random map from the nearest level that still has unplayed ones; everything reopens once all are played. */
export function chooseMap(level: number, played: ReadonlySet<string>, random = Math.random): PorterMap {
  const fresh = PORTER_MAPS.filter(map => !played.has(map.id)), pool = fresh.length ? fresh : PORTER_MAPS;
  const gap = (map: PorterMap) => Math.abs(map.level - Math.round(level));
  const nearest = pool.reduce((least, map) => Math.min(least, gap(map)), Infinity);
  const candidates = pool.filter(map => gap(map) === nearest);
  return candidates[Math.floor(random() * candidates.length)];
}

const PUSH_DIRECTIONS: Record<string, Direction> = { u: "up", r: "right", d: "down", l: "left" };
export function porterRoom({ id, level, cols, map, solution: packed }: PorterMap, random = seededRandom(id)): PorterRoom {
  const cells = [...map.replace(/(\d+)(\D)/g, (_, count: string, cell: string) => cell.repeat(Number(count)))];
  const having = (kinds: string) => cells.flatMap((cell, i) => kinds.includes(cell) ? [i] : []);
  const grid = { cols, rows: cells.length / cols, floor: cells.map(cell => cell !== "#") };
  const chests = having("$*"), goals = having(".*+"), [player] = having("@+");
  const pushes = packed.match(/..[urdl]./g)!.flatMap(run => {
    const direction = PUSH_DIRECTIONS[run[2]], first = parseInt(run.slice(0, 2), 36);
    return Array.from({ length: parseInt(run[3], 36) }, (_, i) => ({ chest: first + i * offset(cols, direction), direction }));
  });
  const solution = toMoves(grid, chests, player, pushes);
  const reach = distances(grid, chests, player);
  const spots = cells.flatMap((_, cell) => reach[cell] > 0 && !goals.includes(cell) ? [cell] : []);
  return {
    ...grid, goals, chests, player, solution, pushes: pushes.length,
    food: level >= 3 && spots.length ? spots[Math.floor(random() * spots.length)] : null,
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
