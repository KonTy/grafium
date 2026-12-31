import { describe, expect, it } from "vitest";
import { detectPitch, hzToMidi, midiToHz, pitchSmoother } from "./pitch";
import { EAR_LEVELS, earGap, earQuestion } from "./ear";
import { HIGHEST, intervalName, letterName, LOWEST, rowAt, scaleName } from "./practice";
import { chooseDo, HOLD_MS, holdNote, levelRules, nextPhrase, noteName, PHRASE, SINGING_LEVELS, EXERCISES, SONGS, songRules, songStars, steadyNote } from "./singing";

const RATES = [44_100, 48_000];
/** Like a voice: many overtones, some louder than the note itself. */
function voice(hz: number, rate: number, partials: readonly number[], noise = 0): Float32Array {
  let seed = 7;
  return Float32Array.from({ length: 2048 }, (_, i) => {
    seed = seed * 16807 % 2147483647;
    return 0.05 * partials.reduce((sum, gain, k) => sum + gain * Math.sin(2 * Math.PI * hz * (k + 1) * i / rate + k), 0) + noise * (seed / 1073741823.5 - 1);
  });
}
describe("pitch detection", () => {
  it.each(RATES)("hears low and high voices within ten cents at %i Hz", rate => {
    for (let midi = 40; midi <= 81; midi++) for (const partials of [[1], [0.4, 1, 0.8, 0.3], [1, 0.6, 0.4, 0.3, 0.2]]) {
      const heard = detectPitch(voice(midiToHz(midi), rate, partials, 0.005), rate);
      expect(heard, `${midi} ${partials}`).not.toBeNull();
      expect(Math.abs(hzToMidi(heard!) - midi), `${midi} ${partials}`).toBeLessThan(0.1);
    }
  });
  it("ignores silence and noise", () => {
    expect(detectPitch(new Float32Array(2048), 48_000)).toBeNull();
    expect(detectPitch(voice(200, 48_000, [], 0.1), 48_000)).toBeNull();
  });
  it("drops a single misheard octave", () => {
    const smoother = pitchSmoother();
    [60, 60, 60].forEach(midi => smoother.push(midi));
    expect(smoother.push(48)).toBe(60);
    expect(smoother.push(null)).toBeNull();
  });
});
it("depends on nothing outside its folder, so it can become its own app", () => {
  const files = import.meta.glob<string>("./*.{ts,svelte}", { eager: true, query: "?raw", import: "default" });
  expect(Object.keys(files).length).toBeGreaterThan(5);
  for (const [name, source] of Object.entries(files)) if (!name.endsWith(".test.ts")) {
    for (const [, from] of source.matchAll(/from "([^"]+)"/g)) expect(from, name).toMatch(/^(svelte|\.\/[^/]+)$/);
  }
});
it("names notes from a fixed Do when standard notes are chosen", () => {
  for (let i = 0; i < 200; i++) {
    const { kind, notes } = earQuestion(15, Math.random, 60);
    if (kind === "name") expect(notes[0]).toBe(60);
  }
});
describe("Practice", () => {
  it("names notes and intervals, and finds the row that was tapped", () => {
    expect([48, 66, 59].map(letterName)).toEqual(["C3", "F♯4", "B3"]);
    expect([-5, -1, 0, 12, 14].map(scaleName)).toEqual(["Sol", "Ti", "Do", "High Do", "Re"]);
    expect([4, 7, 12].map(intervalName)).toEqual(["Major third", "Fifth", "Octave"]);
    expect([rowAt(0, 400), rowAt(399, 400)]).toEqual([HIGHEST, LOWEST]);
  });
});
describe("Pitch Master", () => {
  it("asks answerable questions whose gaps shrink with the level", () => {
    let seed = 3;
    const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
    const kinds = new Set<string>();
    for (let level = 1; level <= EAR_LEVELS; level++) {
      if (level > 1) expect(earGap(level)).toBeLessThan(earGap(level - 1));
      for (let i = 0; i < 200; i++) {
        const { kind, prompt, notes, choices, answer } = earQuestion(level, random);
        kinds.add(kind);
        expect(new Set(choices).size).toBe(choices.length);
        if (kind === "compare") expect(choices[answer]).toBe(notes[1] > notes[0] ? "Higher" : notes[1] < notes[0] ? "Lower" : "The same");
        else if (kind === "three") {
          expect(new Set(notes).size).toBe(3);
          expect(notes[answer]).toBe(prompt.includes("highest") ? Math.max(...notes) : Math.min(...notes));
        } else expect(choices[answer]).toBe(noteName(notes[1] - notes[0]));
      }
    }
    expect(kinds.size).toBe(3);
  });
});
describe("singing levels", () => {
  it("builds phrases from the level's notes and jumps", () => {
    let seed = 1;
    const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
    for (const rules of SINGING_LEVELS) for (let run = 0; run < 100; run++) {
      const phrase = nextPhrase(rules, 0, random);
      expect(phrase).toHaveLength(PHRASE);
      [0, ...phrase].slice(1).forEach((note, i) => {
        const last = [0, ...phrase][i];
        expect(rules.notes).toContain(note);
        expect(note).not.toBe(last);
        expect(Math.abs(note - last)).toBeLessThanOrEqual(rules.leap);
      });
    }
    expect(nextPhrase(SINGING_LEVELS[0], 12, () => 0)[0]).toBe(2);
    expect([0, 1.9, 2, 12, 40].map(level => levelRules(level).title)).toEqual(["Do and Re", "Do and Re", "Do Re Mi", "Sharps from memory", "Sharps from memory"]);
  });
  it("never accepts a neighbouring note", () => {
    for (const { notes, tolerance } of [...SINGING_LEVELS, ...[...SONGS, ...EXERCISES].map(songRules)]) {
      expect(tolerance).toBeLessThan(Math.min(...notes.slice(1).map((note, i) => note - notes[i])));
    }
  });
  it("keeps songs and exercises within one octave", () => {
    expect(new Set([...SONGS, ...EXERCISES].map(({ id }) => id)).size).toBe(SONGS.length + EXERCISES.length);
    for (const { notes } of [...SONGS, ...EXERCISES]) expect(notes.every(note => note >= 0 && note <= 12 && noteName(note))).toBe(true);
    expect([5, 20, 60].map(songStars)).toEqual([3, 2, 1]);
  });
  it("finds a steady Do and rewards only held notes", () => {
    expect(steadyNote(Array(19).fill(50))).toBeNull();
    expect(steadyNote([...Array(10).fill(50), ...Array(10).fill(53)])).toBeNull();
    expect(steadyNote([70, ...Array(20).fill(50.2)])).toBeCloseTo(50.2);
    expect([20, 50.4, 90].map(chooseDo)).toEqual([40, 50, 69]);
    expect(holdNote(400, 0.3, 0.5, 100)).toBe(HOLD_MS);
    expect(holdNote(400, 0.7, 0.5, 100)).toBe(200);
    expect(holdNote(100, null, 0.5, 100)).toBe(0);
  });
});
