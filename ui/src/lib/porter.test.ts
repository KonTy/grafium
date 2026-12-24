import { describe, expect, it } from "vitest";
import { directionTo, enterRoom, porterRoom, roomSolved, seededRandom, stepPorter, walkTo } from "./porter";

describe("Tbilisi Porter rooms", () => {
  it("generates solvable, bordered rooms with enough energy at every level", () => {
    const random = seededRandom(1);
    for (let level = 1; level <= 12; level++) for (let i = 0; i < 4; i++) {
      const room = porterRoom(level, random);
      let state = enterRoom(room);
      expect(roomSolved(room, state)).toBe(false);
      expect(new Set(room.chests).size).toBe(room.goals.length);
      room.floor.forEach((open, cell) => {
        const x = cell % room.cols, y = Math.floor(cell / room.cols);
        if (x === 0 || y === 0 || x === room.cols - 1 || y === room.rows - 1) expect(open).toBe(false);
      });
      for (const direction of room.solution) state = stepPorter(room, state, direction)!;
      expect(roomSolved(room, state)).toBe(true);
      expect(state.energy).toBeGreaterThan(room.energy / 3);
    }
  });
  it("needs more pushes and chests as the level rises", () => {
    const random = seededRandom(2);
    const average = (level: number) => {
      const rooms = Array.from({ length: 10 }, () => porterRoom(level, random));
      return [rooms.reduce((n, r) => n + r.pushes, 0) / 10, rooms[0].chests.length];
    };
    const [easy, middle, hard] = [1, 5, 11].map(average);
    expect(middle[0]).toBeGreaterThan(easy[0] + 3);
    expect(hard[0]).toBeGreaterThan(middle[0]);
    expect([easy[1], middle[1], hard[1]]).toEqual([1, 3, 5]);
  });
  it("repeats a room for the same seed", () => {
    expect(porterRoom(4, seededRandom(7))).toEqual(porterRoom(4, seededRandom(7)));
  });
  it("still finds a room when the random source is stuck", () => {
    for (const value of [0, 0.5, 0.999]) for (const level of [1, 5, 12]) expect(porterRoom(level, () => value).pushes).toBeGreaterThan(0);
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
