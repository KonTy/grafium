import type { Component } from "svelte";
import { lazyComponent } from "./lazy";
import type { GameRecords } from "./games";

export interface GameProps {
  previousBest: number;
  records: Readonly<GameRecords>;
  onScore: (score: number, recordId?: string) => void;
}
export interface GameDefinition {
  id: string;
  title: string;
  tag: string;
  description: string;
  symbol: string;
  accent: string;
  recordIds: readonly string[];
  recordLabel: string;
  load: () => Promise<{ default: Component<GameProps> }>;
}

// Each game owns its engine and UI; this registry is the only shell wiring.
// Retired IDs stay in games.json and must never be reused for a different score.
export const GAME_REGISTRY: readonly GameDefinition[] = [
  { id: "arithmetic", title: "Number Rush", tag: "SPEED + PRECISION", description: "Endless adaptive Adventure or a focused 90-second sprint. Missed sums return for review.",
    symbol: "×", accent: "#818cf8", recordIds: ["arithmetic-adventure", "arithmetic"], recordLabel: "Best score · adventure / sprint",
    load: lazyComponent(() => import("../components/games/ArithmeticGame.svelte")) },
  { id: "blocks", title: "Block Bloom", tag: "MAKE ROOM FOR MORE", description: "Clear rows and columns. Adventure adapts the pieces and never ends.",
    symbol: "▦", accent: "#34d399", recordIds: ["blocks-adventure", "blocks"], recordLabel: "Best score · adventure / classic",
    load: lazyComponent(() => import("../components/games/BlockGame.svelte")) },
  { id: "nback", title: "Dual N-back", tag: "LISTEN + LOCATE", description: "Track positions and synthesized tones, one to four steps back.",
    symbol: "◉", accent: "#38bdf8", recordIds: ["nback-adventure", "nback-1", "nback-2", "nback-3", "nback-4"], recordLabel: "Adventure score / best % N1–N4",
    load: lazyComponent(() => import("../components/games/NBackGame.svelte")) },
  { id: "span", title: "Memory Trail", tag: "WATCH. REMEMBER. REPLAY.", description: "Recall spatial paths, reverse paths, and digit sequences.",
    symbol: "⌘", accent: "#fb7185", recordIds: ["span-adventure", "span-spatial", "span-reverse", "span-digits"], recordLabel: "Adventure score / span forward, reverse, digits",
    load: lazyComponent(() => import("../components/games/SpanGame.svelte")) },
  { id: "patterns", title: "Pattern Lab", tag: "FIND THE HIDDEN RULE", description: "Original number sequences and visual dot-matrix puzzles.",
    symbol: "∴", accent: "#fbbf24", recordIds: ["patterns-adventure", "patterns"], recordLabel: "Best score · adventure / classic",
    load: lazyComponent(() => import("../components/games/PatternGame.svelte")) },
  { id: "porter", title: "Tbilisi Porter", tag: "PUSH, NEVER PULL", description: "2,479 named Sokoban rooms, from gentle to fiendish. A tribute to Kurtan (TbiliSoft, 1990).",
    symbol: "▣", accent: "#ef4444", recordIds: ["porter-course", "porter-adventure", "porter-microban"], recordLabel: "Best score · adventure / random / Microban",
    load: lazyComponent(() => import("../components/games/PorterGame.svelte")) },
  { id: "mates", title: "Checkmate", tag: "FIND THE FORCED MATE", description: "3,000 chess endings from real games: mate in one, two, three, four or five.",
    symbol: "♛", accent: "#a3e635", recordIds: ["mates-adventure", "mates-books"], recordLabel: "Best score · adventure / solved in books",
    load: lazyComponent(() => import("../components/games/MateGame.svelte")) },
  { id: "singing", title: "Singing Grasshopper", tag: "SING, HOLD, HOP", description: "Pitch training for ear and voice: sing Do, Re, Mi to carry him over the holes, or tell notes apart.",
    symbol: "♪", accent: "#84d23c", recordIds: ["singing-adventure", "singing-songs", "singing-pitch"], recordLabel: "Adventure score / stars / Pitch Master",
    load: lazyComponent(() => import("../components/games/SingingGame.svelte")) },
];
