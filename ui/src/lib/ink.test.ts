import { describe, expect, it } from "vitest";
import { inkContentHeight, inkMarkdown, strokeWidthAt, type InkStroke } from "./ink.svelte";

const stroke = (tool: InkStroke["tool"], y: number): InkStroke => ({
  tool,
  color: "#000",
  width: 4,
  points: [{ x: 1, y, pressure: 0.5 }],
});

describe("ink helpers", () => {
  it("writes a plain image link so the file is an ordinary asset", () => {
    expect(inkMarkdown("assets/ink-1.png")).toBe("![handwriting](assets/ink-1.png)");
  });

  it("crops the export to the lowest pen mark, ignoring the eraser", () => {
    expect(inkContentHeight([stroke("pen", 100), stroke("eraser", 800)], 900)).toBe(136);
    expect(inkContentHeight([stroke("pen", 890)], 900)).toBe(900);
    expect(inkContentHeight([], 900)).toBe(900);
  });

  it("varies width with real pen pressure but not with a mouse", () => {
    expect(strokeWidthAt(4, 0.5)).toBe(strokeWidthAt(4, 0));
    expect(strokeWidthAt(4, 1)).toBeGreaterThan(strokeWidthAt(4, 0.2));
  });
});
