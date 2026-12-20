import { invoke } from "@tauri-apps/api/core";
import type { Block } from "./api";

export type BookSection = "premise" | "manuscript" | "codex" | "arcs" | "plot" | "notes" | "prompts";
export type CodexKind = "character" | "place" | "item" | "lore" | "subplot";

export const BOOK_STATUSES = ["draft", "revising", "complete", "shelved"] as const;
export const BOOK_CATEGORIES = ["novel", "short stories", "non-fiction", "memoir", "paper", "screenplay"] as const;
export const CODEX_KINDS: readonly CodexKind[] = ["character", "place", "item", "lore", "subplot"];

export interface BookSummary {
  id: string;
  title: string;
  name: string;
  category: string;
  status: string;
  style: string;
  field: string;
  voice: string;
  updated_at: number;
  entries: number;
}

export interface BookDetail extends BookSummary {
  premise_id: string;
  manuscript_id: string;
  codex_id: string;
  arcs_id: string;
  plot_id: string;
  notes_id: string;
  prompts_id: string;
}

export interface BookEntry {
  id: string;
  title: string;
  name: string;
  kind: string | null;
  updated_at: number;
}

export const bookProjectsList = () => invoke<BookSummary[]>("book_projects_list");
export const bookProjectCreate = (name: string, category?: string, style?: string, field?: string) =>
  invoke<BookDetail>("book_project_create", { name, category, style, field });
export const bookProjectOpen = (bookId: string) => invoke<BookDetail>("book_project_open", { bookId });
export const bookProjectUpdate = (
  bookId: string,
  patch: { category?: string; status?: string; style?: string; field?: string; voice?: string },
) => invoke<void>("book_project_update", { bookId, patch });
export const bookEntryCreate = (
  bookId: string,
  section: BookSection,
  name: string,
  opts: { kind?: CodexKind; parentBlockId?: string } = {},
) => invoke<BookEntry>("book_entry_create", { bookId, section, kind: opts.kind, name, parentBlockId: opts.parentBlockId });
export const bookSectionPages = (bookId: string, section: BookSection) =>
  invoke<BookEntry[]>("book_section_pages", { bookId, section });

export type BookSort = "recent" | "title";

export function filterBooks(
  books: readonly BookSummary[],
  opts: { category: string; status: string; query: string; sort: BookSort },
): BookSummary[] {
  const query = opts.query.trim().toLowerCase();
  const result = books.filter(
    (book) =>
      (!opts.category || book.category === opts.category) &&
      (!opts.status || book.status === opts.status) &&
      (!query || book.name.toLowerCase().includes(query)),
  );
  return opts.sort === "title"
    ? result.sort((a, b) => a.name.localeCompare(b.name))
    : result.sort((a, b) => b.updated_at - a.updated_at);
}

export function categoriesOf(books: readonly BookSummary[]): string[] {
  return [...new Set(books.map((book) => book.category))].sort();
}

export interface TocNode {
  blockId: string;
  title: string;
  name: string;
  children: TocNode[];
}

const LINK = /^\[\[([^\]]+)\]\]/;

/** Build the table of contents from the Manuscript page's blocks. Blocks that do not start with a page link are skipped. */
export function buildToc(blocks: readonly Block[]): TocNode[] {
  const byParent = new Map<string | null, Block[]>();
  for (const block of blocks) {
    const list = byParent.get(block.parent_id) ?? [];
    list.push(block);
    byParent.set(block.parent_id, list);
  }
  const build = (parent: string | null, depth: number): TocNode[] =>
    depth > 8
      ? []
      : (byParent.get(parent) ?? [])
          .sort((a, b) => a.order_index - b.order_index)
          .flatMap((block) => {
            const title = LINK.exec(block.content.trim())?.[1];
            if (!title) return [];
            return [{ blockId: block.id, title, name: title.split("/").pop() ?? title, children: build(block.id, depth + 1) }];
          });
  return build(null, 0);
}

export interface BookStyle { id: string; label: string; family: "fiction" | "nonfiction" | "paper"; guidance: string }
export interface BookField { id: string; label: string; guidance: string }
export interface BookPrompt { id: string; label: string; group: string; template: string; web: boolean; custom: boolean }

export const bookStyleCatalog = () => invoke<[BookStyle[], BookField[]]>("book_style_catalog");
export const bookPrompts = (bookId: string) => invoke<BookPrompt[]>("book_prompts", { bookId });
export const bookAiContext = (bookId: string, focusTitle?: string) =>
  invoke<{ system: string; context: string }>("book_ai_context", { bookId, focusTitle });
export const bookExportMarkdown = (bookId: string) => invoke<string>("book_export_markdown", { bookId });
export const bookExportEpub = (bookId: string, path: string) => invoke<void>("book_export_epub", { bookId, path });

/** Fill `{{section}}` and `{{topic}}`; a prompt that needs one is not runnable without it. */
export function fillPrompt(template: string, values: { section: string; topic: string }): string {
  return template.replace(/\{\{(section|topic)\}\}/g, (_, key: "section" | "topic") => values[key].trim());
}

export function promptNeeds(template: string): { section: boolean; topic: boolean } {
  return { section: template.includes("{{section}}"), topic: template.includes("{{topic}}") };
}

export function groupPrompts(prompts: readonly BookPrompt[]): { group: string; items: BookPrompt[] }[] {
  const order = ["Brainstorm", "Write", "Check", "Research", "Mine"];
  const groups = new Map<string, BookPrompt[]>();
  for (const prompt of prompts) groups.set(prompt.group, [...(groups.get(prompt.group) ?? []), prompt]);
  return [...groups.entries()]
    .map(([group, items]) => ({ group, items }))
    .sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group));
}
