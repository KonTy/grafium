/**
 * Everything Singing Grasshopper needs from the app around it. The game imports nothing
 * outside this folder, so another shell can run it by supplying a host and the shared
 * arcade classes from games.css.
 */
export interface SingingHost {
  /** Best results by record ID: `singing-adventure`, `singing-songs` and `singing-pitch`. */
  records: Readonly<Record<string, number>>;
  saveRecord: (score: number, recordId: string) => void;
  storage: { get: (key: string) => string | null; set: (key: string, value: string) => void };
  levels: {
    start: (game: SingingLevels) => number;
    next: (game: SingingLevels, level: number, success: boolean, streak: number) => number;
    remember: (game: SingingLevels, level: number) => void;
  };
  sound: {
    muted: () => boolean;
    tone: (hz: number, seconds: number, delaySeconds: number) => void;
    success: (tier: number) => void;
    miss: () => void;
    finished: (newBest: boolean, scored: boolean) => void;
  };
}
/** Singing and listening each remember their own level. */
export type SingingLevels = "singing" | "pitch";
