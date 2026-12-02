import { describe, expect, it } from "vitest";
import { analyzeProcedural, analyzeTokenStats, combineOverall, sentences, verdictFor, type TokenStats } from "./aiDetection";
import { scanWatermarks } from "./aiWatermark";

const even = Array.from({ length: 10 }, (_v, i) =>
  `Furthermore, it is important to note that point ${i} plays a crucial role in the realm of robust and seamless systems.`).join(" ");

const varied = [
  "I missed the bus.", "So I walked, which took forever and soaked my left shoe through before I even reached the bridge near the old mill.",
  "Cold.", "Nobody at the office noticed, or if they did, they were kind enough to say nothing about the squelching.",
  "Odd morning.", "Still, the coffee was good, and Marta had saved me the last pastry from the Thursday delivery, the one with plums.",
  "Fine, then.", "I ate it standing at the window watching the rain slide down the glass in long uneven threads.",
].join(" ");

describe("procedural detection", () => {
  it("scores uniform, stock-phrase prose above varied personal prose", () => {
    const ai = analyzeProcedural(even);
    const human = analyzeProcedural(varied.repeat(2));
    expect(ai.overall).not.toBeNull();
    expect(human.overall).not.toBeNull();
    expect(ai.overall!).toBeGreaterThan(human.overall! + 20);
  });

  it("refuses to score text that is too short", () => {
    const result = analyzeProcedural("Just a few words here.");
    expect(result.overall).toBeNull();
    expect(result.reliability).toBe("low");
  });

  it("does not split sentences on abbreviations", () => {
    expect(sentences("Dr. Lee arrived. She sat down.")).toHaveLength(2);
  });

  it("ignores code and links when judging prose", () => {
    const result = analyzeProcedural(`${varied}\n\n\`\`\`ts\nfurthermore delve tapestry\n\`\`\``);
    expect(result.scores.find((s) => s.id === "stock")?.detail).toMatch(/None of the common/);
  });
});

describe("model-based detection", () => {
  const stats = (lp: number, rank: number, h: number, v: number, n = 80): TokenStats => ({
    logProbs: Array(n).fill(lp), ranks: Array(n).fill(rank), entropies: Array(n).fill(h), variances: Array(n).fill(v),
  });

  it("rates predictable text as more AI-like than surprising text", () => {
    const predictable = analyzeTokenStats(stats(-0.6, 1, 1.2, 1.0));
    const surprising = analyzeTokenStats(stats(-4.5, 40, 3.5, 2.5));
    for (const id of ["perplexity", "rank", "curvature"]) {
      const a = predictable.find((s) => s.id === id)!.score!;
      const b = surprising.find((s) => s.id === id)!.score!;
      expect(a, id).toBeGreaterThan(b);
    }
  });

  it("needs enough tokens", () => {
    expect(analyzeTokenStats(stats(-1, 1, 1, 1, 10)).every((s) => s.score === null)).toBe(true);
  });

  it("combines available evidence and labels the result", () => {
    const procedural = analyzeProcedural(even).scores;
    const model = analyzeTokenStats(stats(-0.6, 1, 1.2, 1.0));
    expect(combineOverall(procedural, model, null)).toBeGreaterThan(60);
    expect(combineOverall([], [], null)).toBeNull();
    expect(verdictFor(null)).toBe("Not enough text");
    expect(verdictFor(90)).toMatch(/AI/);
  });
});

describe("watermark scan", () => {
  it("finds nothing in clean text, emoji sequences and Persian", () => {
    const report = scanWatermarks("Hello world 👨‍👩‍👧 می‌خواهم 👍🏽 ❤️ fine.");
    expect(report.verdict).toBe("none");
  });

  it("flags zero-width spaces", () => {
    const report = scanWatermarks("Hel\u200blo wor\u200bld");
    expect(report.verdict).toBe("found");
    expect(report.findings[0].count).toBe(2);
  });

  it("decodes a message hidden in Unicode tag characters", () => {
    const hidden = [..."secret"].map((c) => String.fromCodePoint(0xe0000 + c.charCodeAt(0))).join("");
    const report = scanWatermarks(`Visible text${hidden}`);
    const payload = report.findings.find((f) => f.id === "hidden-payload");
    expect(payload?.examples[0]).toContain("secret");
  });

  it("decodes zero-width binary payloads", () => {
    const bits = [..."Hi!"].map((c) => c.charCodeAt(0).toString(2).padStart(8, "0")).join("");
    const hidden = [...bits].map((b) => (b === "1" ? "\u200c" : "\u200b")).join("");
    const report = scanWatermarks(`Plain${hidden} text`);
    expect(report.findings.find((f) => f.id === "hidden-payload")?.examples[0]).toContain("Hi!");
  });

  it("treats a narrow no-break space as only a possible sign", () => {
    const report = scanWatermarks("It was 5\u202fpm.");
    expect(report.verdict).toBe("possible");
  });

  it("finds look-alike Cyrillic letters inside Latin words", () => {
    const report = scanWatermarks("This is a t\u0435st of mixed letters.");
    expect(report.findings.some((f) => f.id === "homoglyph")).toBe(true);
  });

  it("finds ChatGPT citation residue and tracking links", () => {
    const report = scanWatermarks("See https://example.com/a?utm_source=chatgpt.com and :contentReference[oaicite:0]{index=0}.");
    expect(report.findings.map((f) => f.id)).toEqual(expect.arrayContaining(["utm-chatgpt", "oaicite"]));
  });
});
