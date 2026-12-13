import { describe, expect, it } from "vitest";
import { manuscriptHtml } from "./bookExport";

describe("manuscriptHtml", () => {
  it("renders headings and strips scripts", () => {
    const html = manuscriptHtml("# Saga\n\n## Ch 1\n\nHi <script>alert(1)</script>");
    expect(html).toContain("<h2>Ch 1</h2>");
    expect(html).not.toContain("<script>");
  });
});
