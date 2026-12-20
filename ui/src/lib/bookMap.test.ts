import { describe, expect, it } from "vitest";
import { checks, meetings, neighbours, type BookMap } from "./bookMap";

const scene = (n: number) => ({ id: `s${n}`, title: `T${n}`, name: `Scene ${n}`, words: 10 });
const ent = (id: string, kind: string, scenes: number[]) => ({ id, title: id, name: id, kind, scenes });
const map: BookMap = {
  scenes: [0, 1, 2, 3, 4, 5].map(scene),
  entities: [ent("Ada", "character", [0, 1, 2, 5]), ent("Bo", "character", [0, 1]), ent("Cy", "character", [4]), ent("Vale", "place", [])],
};

describe("book map", () => {
  it("finds who meets and how often", () => {
    const m = meetings(map);
    expect(m).toHaveLength(1);
    expect(m[0].scenes).toEqual([0, 1]);
  });
  it("flags unused entries, vanished and one-scene characters", () => {
    const text = checks(map).map((f) => f.message).join("\n");
    expect(text).toContain("Vale is in the Codex but never appears");
    expect(text).toContain("Bo is last seen");
    expect(text).toContain("Cy appears in only one scene");
    expect(text).not.toContain("Ada");
  });
  it("lists co-appearing entities", () => {
    expect([...neighbours(map, "Ada")]).toEqual(["Bo"]);
  });
});
