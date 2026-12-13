import { describe, expect, it } from "vitest";
import { nextStage, stagesFor, tabHint, type BookProgress } from "./bookStages";

const empty: BookProgress = { premise: false, outline: false, characters: 0, arcs: 0, chapters: 0, words: 0 };

describe("book stages", () => {
  it("starts a new book at the premise", () => {
    expect(nextStage(stagesFor(empty, "fiction")).tab).toBe("premise");
  });

  it("moves on once earlier stages are done, and never stops being offered the last", () => {
    const planned = { ...empty, premise: true, outline: true, characters: 2 };
    expect(nextStage(stagesFor(planned, "fiction")).id).toBe("chapters");
    expect(nextStage(stagesFor({ ...planned, chapters: 3, words: 5000 }, "fiction")).id).toBe("polish");
  });

  it("words stage needs real text, not just empty chapters", () => {
    const s = stagesFor({ ...empty, premise: true, outline: true, characters: 1, chapters: 2, words: 10 }, "fiction");
    expect(nextStage(s).id).toBe("writing");
  });

  it("renames stages and hints for papers", () => {
    expect(stagesFor(empty, "paper")[0].label).toBe("Question");
    expect(stagesFor(empty, "paper")[2].label).toBe("Terms & sources");
    expect(tabHint("premise", "paper")).toContain("research question");
    expect(tabHint("arcs", "paper")).toBe(tabHint("arcs", "fiction"));
  });
});
