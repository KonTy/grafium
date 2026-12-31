/** How quickly one game reacts. Levels are fractional so changes stay gradual. */
export interface AdventurePace {
  max: number;
  /** Added after each success. */
  rise: number;
  /** Added instead once several successes come in a row. */
  streakRise: number;
  /** Removed after each failure. */
  fall: number;
}

export const ADVENTURE_PACES = {
  arithmetic: { max: 12, rise: 0.14, streakRise: 0.35, fall: 0.5 },
  blocks: { max: 10, rise: 0.3, streakRise: 0.5, fall: 0.6 },
  nback: { max: 18, rise: 1, streakRise: 1, fall: 1 },
  span: { max: 20, rise: 0.3, streakRise: 0.6, fall: 0.6 },
  porter: { max: 24, rise: 1, streakRise: 1.5, fall: 1 },
  mates: { max: 22, rise: 0.5, streakRise: 1, fall: 1 },
  singing: { max: 12, rise: 0.2, streakRise: 0.35, fall: 0.5 },
  pitch: { max: 15, rise: 0.25, streakRise: 0.5, fall: 0.6 },
  patterns: { max: 12, rise: 0.3, streakRise: 0.6, fall: 0.6 },
} as const satisfies Record<string, AdventurePace>;
export type AdventureGame = keyof typeof ADVENTURE_PACES;

const STREAK = 3;
const levelKey = (game: AdventureGame) => `grafium.games.adventure.${game}`;
const clamp = (level: number, max: number) => Math.max(1, Math.min(max, level));

/** `streak` counts consecutive successes including this one. */
export function nextLevel(game: AdventureGame, level: number, success: boolean, streak: number): number {
  const pace = ADVENTURE_PACES[game];
  const change = !success ? -pace.fall : streak >= STREAK ? pace.streakRise : pace.rise;
  return clamp(Math.round((level + change) * 100) / 100, pace.max);
}

/** One level below where the player left off, so a new run starts with a warm-up. */
export function startingLevel(game: AdventureGame): number {
  try {
    const saved = Number(localStorage.getItem(levelKey(game)));
    return Number.isFinite(saved) ? clamp(saved - 1, ADVENTURE_PACES[game].max) : 1;
  } catch {
    return 1;
  }
}

export function rememberLevel(game: AdventureGame, level: number): void {
  try {
    localStorage.setItem(levelKey(game), String(level));
  } catch {
    // The run continues; only the next starting level is lost.
  }
}
