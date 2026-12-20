import { describe, expect, it } from "vitest";
import { gainFactor } from "./mediaLoudness";

describe("normalization gain", () => {
  it("converts decibels to a linear factor", () => {
    expect(gainFactor(0)).toBe(1);
    expect(gainFactor(6.0206)).toBeCloseTo(2, 3);
    expect(gainFactor(-20)).toBeCloseTo(0.1, 6);
  });
  it("ignores a non-finite gain", () => {
    expect(gainFactor(Number.NaN)).toBe(1);
  });
});
