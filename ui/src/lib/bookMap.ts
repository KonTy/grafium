import { invoke } from "@tauri-apps/api/core";

export interface MapScene { id: string; title: string; name: string; words: number }
export interface MapEntity { id: string; title: string; name: string; kind: string; scenes: number[] }
export interface BookMap { scenes: MapScene[]; entities: MapEntity[] }

export const bookMap = (bookId: string) => invoke<BookMap>("book_map", { bookId });

export type MapMode = "timeline" | "meetings" | "universe" | "checks";

export interface Meeting { a: MapEntity; b: MapEntity; scenes: number[] }

/** Pairs of entities that share at least one scene, most often together first. */
export function meetings(map: BookMap, kind = "character"): Meeting[] {
  const group = map.entities.filter((e) => e.kind === kind && e.scenes.length > 0);
  const out: Meeting[] = [];
  for (let i = 0; i < group.length; i++) {
    const seen = new Set(group[i].scenes);
    for (let j = i + 1; j < group.length; j++) {
      const shared = group[j].scenes.filter((s) => seen.has(s));
      if (shared.length) out.push({ a: group[i], b: group[j], scenes: shared });
    }
  }
  return out.sort((x, y) => y.scenes.length - x.scenes.length || x.a.name.localeCompare(y.a.name));
}

export interface Finding { entity: MapEntity; message: string }

/** Structural checks that need no AI: unused entries, one-scene characters, and characters who vanish. */
export function checks(map: BookMap): Finding[] {
  const last = map.scenes.length - 1;
  const out: Finding[] = [];
  for (const e of map.entities) {
    if (e.scenes.length === 0) {
      out.push({ entity: e, message: `${e.name} is in the Codex but never appears in a scene.` });
    } else if (e.kind === "character" && last >= 3) {
      const end = e.scenes[e.scenes.length - 1];
      if (e.scenes.length >= 2 && end < Math.floor(last * 0.6)) {
        out.push({
          entity: e,
          message: `${e.name} is last seen in "${map.scenes[end].name}" (scene ${end + 1} of ${last + 1}). Is the thread resolved?`,
        });
      } else if (e.scenes.length === 1) {
        out.push({ entity: e, message: `${e.name} appears in only one scene ("${map.scenes[e.scenes[0]].name}").` });
      }
    }
  }
  return out;
}

/** Entities that share a scene with the given one, for highlighting. */
export function neighbours(map: BookMap, id: string): Set<string> {
  const target = map.entities.find((e) => e.id === id);
  const near = new Set<string>();
  if (!target) return near;
  const scenes = new Set(target.scenes);
  for (const e of map.entities) if (e.id !== id && e.scenes.some((s) => scenes.has(s))) near.add(e.id);
  return near;
}

const HUES: Record<string, number> = { character: 210, place: 140, item: 35, lore: 280, subplot: 350 };
export const kindColor = (kind: string) => `hsl(${HUES[kind] ?? 0} 65% 55%)`;
