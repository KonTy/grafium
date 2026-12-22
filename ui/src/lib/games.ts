import { invoke } from "@tauri-apps/api/core";

export type GameRecords = Record<string, number>;
export const loadGameRecords = () => invoke<GameRecords>("games_get_records");
export const saveGameRecord = (game: string, score: number) =>
  invoke<GameRecords>("games_save_record", { game, score });
