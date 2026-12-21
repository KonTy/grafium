import { describe, expect, it } from "vitest";
import { buildLevelUpPlan, buildLineClearPlan, buildStreakPlan } from "./gameAudio";

describe("gameAudio reward sound plans", () => {
  it("accelerates inter-note timing on line clears and rises in pitch", () => {
    const plan = buildLineClearPlan(3, 1).filter(n => n.type === "triangle");
    expect(plan.length).toBeGreaterThanOrEqual(5);
    // Frequencies strictly ascend along the pentatonic cascade.
    for (let i = 1; i < plan.length; i++) {
      expect(plan[i].freq).toBeGreaterThan(plan[i - 1].freq);
    }
    // Gaps strictly compress (accelerate) across the cascade.
    const gaps = plan.slice(1).map((n, i) => n.offsetSec - plan[i].offsetSec);
    for (let i = 1; i < gaps.length; i++) {
      expect(gaps[i]).toBeLessThan(gaps[i - 1]);
    }
  });

  it("escalates pitch and adds combo sparkle on higher combos and multi-line clears", () => {
    const single = buildLineClearPlan(1, 1);
    const combo3 = buildLineClearPlan(1, 3);
    const multiLine = buildLineClearPlan(3, 1);
    expect(combo3[0].freq).toBeGreaterThan(single[0].freq);
    expect(combo3.length).toBeGreaterThan(single.length);
    expect(multiLine.length).toBeGreaterThan(single.length);
  });

  it("escalates streak hits and level-up fanfares with progress", () => {
    const s1 = buildStreakPlan(1);
    const s5 = buildStreakPlan(5);
    expect(s5[0].freq).toBeGreaterThan(s1[0].freq);
    expect(s5.length).toBeGreaterThan(s1.length);

    const lvl1 = buildLevelUpPlan(1);
    const lvl5 = buildLevelUpPlan(5);
    expect(lvl5[0].freq).toBeGreaterThan(lvl1[0].freq);
  });
});
