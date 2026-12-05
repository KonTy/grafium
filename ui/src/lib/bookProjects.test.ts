import { describe, expect, it } from "vitest";
import type { Block } from "./api";
import { buildToc, categoriesOf, filterBooks, type BookSummary } from "./bookProjects";

const book = (name: string, category: string, status: string, updated_at: number): BookSummary =>
  ({ id: name, title: `Books/${name}`, name, category, status, updated_at, entries: 0 });

const block = (id: string, parent_id: string | null, order_index: number, content: string): Block =>
  ({ id, parent_id, order_index, content, page_id: "p", block_type: "text", properties: {}, created_at: "", updated_at: "" });

describe("bookProjects", () => {
  const books = [book("B", "novel", "draft", 1), book("A", "memoir", "revising", 2)];

  it("filters and sorts the shelf", () => {
    expect(filterBooks(books, { category: "", status: "", query: "", sort: "recent" }).map((b) => b.name)).toEqual(["A", "B"]);
    expect(filterBooks(books, { category: "", status: "", query: "", sort: "title" }).map((b) => b.name)).toEqual(["A", "B"]);
    expect(filterBooks(books, { category: "novel", status: "", query: "", sort: "recent" }).map((b) => b.name)).toEqual(["B"]);
    expect(filterBooks(books, { category: "", status: "revising", query: "a", sort: "recent" })).toHaveLength(1);
    expect(categoriesOf(books)).toEqual(["memoir", "novel"]);
  });

  it("builds an ordered nested table of contents and skips non-link blocks", () => {
    const toc = buildToc([
      block("2", null, 1, "[[Books/X/Manuscript/Ch 2]]"),
      block("1", null, 0, "[[Books/X/Manuscript/Ch 1]]"),
      block("s", "1", 0, "[[Books/X/Manuscript/Scene]]"),
      block("n", null, 2, "just text"),
    ]);
    expect(toc.map((n) => n.name)).toEqual(["Ch 1", "Ch 2"]);
    expect(toc[0].children[0].name).toBe("Scene");
  });
});
