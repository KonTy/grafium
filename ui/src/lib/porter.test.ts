import { describe, expect, it } from "vitest";
import { chooseMap, COURSE, courseNumber, directionTo, enterRoom, findMaps, mapCredit, mapName, MICROBAN, PORTER_MAPS, porterRoom, roomSolved, stepPorter, walkTo } from "./porter";

describe("Tbilisi Porter rooms", () => {
  it("solves every bundled map inside a solid border with energy to spare", () => {
    expect(PORTER_MAPS).toHaveLength(2479);
    expect(new Set(PORTER_MAPS.map(map => map.id)).size).toBe(PORTER_MAPS.length);
    for (const map of PORTER_MAPS) {
      const room = porterRoom(map);
      let state: ReturnType<typeof stepPorter> = enterRoom(room);
      const bordered = room.floor.every((open, cell) => {
        const x = cell % room.cols, y = Math.floor(cell / room.cols);
        return !open || (x > 0 && y > 0 && x < room.cols - 1 && y < room.rows - 1);
      });
      for (const direction of room.solution) state = state && stepPorter(room, state, direction);
      const fine = bordered && room.chests.length === room.goals.length && !roomSolved(room, enterRoom(room))
        && !!state && roomSolved(room, state) && state.energy > room.energy / 4;
      if (!fine) throw new Error(`Map ${map.id} is broken`);
    }
  });
  it("offers unplayed maps at the level, then the nearest one, and never runs out", () => {
    for (let level = 1; level <= 24; level++) expect(chooseMap(level, new Set()).level).toBe(level);
    const top = new Set(PORTER_MAPS.filter(map => map.level === 24).map(map => map.id));
    expect(chooseMap(24, top).level).toBe(23);
    expect(chooseMap(3, new Set(PORTER_MAPS.map(map => map.id))).level).toBe(3);
  });
  it("keeps Microban in order and credits every author", () => {
    expect(MICROBAN.slice(0, 3).map(map => map.id)).toEqual(["m1-1", "m1-2", "m1-3"]);
    expect(mapCredit(MICROBAN[0])).toBe("Microban 1 #1 by David W. Skinner");
    expect(mapCredit(PORTER_MAPS.find(map => map.id.startsWith("h"))!)).toMatch(/^Boxoban hard #\d+ by DeepMind$/);
  });
  it("gives every map one permanent name that part of a word finds", () => {
    expect(new Set(PORTER_MAPS.map(mapName)).size).toBe(PORTER_MAPS.length);
    // Shared names must keep leading to the same room.
    expect(["m1-1", "s1-1", "h195"].map(id => mapName(PORTER_MAPS.find(map => map.id === id)!))).toEqual(["Jolly Bathhouse", "Humble Fortress", "Happy Persimmon"]);
    const map = PORTER_MAPS[1234], [first, second] = mapName(map).toLowerCase().split(" ");
    expect(findMaps(mapName(map))).toEqual([map]);
    expect(findMaps(`  ${second.slice(0, 4)}   ${first.slice(1)} `)).toContain(map);
    expect(findMaps("skinner").every(({ id }) => /^[ms]/.test(id))).toBe(true);
    expect(findMaps("room 12")[0]).toBe(COURSE[11]);
    expect(findMaps("no such room")).toEqual([]);
  });
  it("lays out one course for everyone that never gets easier", () => {
    expect(COURSE).toHaveLength(232);
    expect(new Set(COURSE).size).toBe(COURSE.length);
    expect(COURSE.every((map, i) => !i || map.level >= COURSE[i - 1].level)).toBe(true);
    expect(courseNumber(COURSE[40])).toBe(41);
    expect(porterRoom(COURSE[100])).toEqual(porterRoom(COURSE[100]));
  });
  it("blocks walls and double pushes, charges energy and eats food", () => {
    const row = "#.......#";
    const floor = [..."#########", ...row, ..."#########"].map(c => c === ".");
    const room = { cols: 9, rows: 3, floor, goals: [16], chests: [12, 14], player: 10, food: 11, solution: [], pushes: 0, energy: 30 };
    let state = { ...enterRoom(room), energy: 10 };
    expect(stepPorter(room, state, "left")).toBeNull();
    expect(directionTo(room, 10, 11)).toBe("right");
    expect(walkTo(room, room.chests, 10, 13)).toBeNull();
    state = stepPorter(room, state, "right")!;
    expect(state).toMatchObject({ player: 11, food: null, energy: 19 });
    state = stepPorter(room, state, "right")!;
    expect(state).toMatchObject({ chests: [13, 14], energy: 17 });
    expect(stepPorter(room, state, "right")).toBeNull();
  });
});
