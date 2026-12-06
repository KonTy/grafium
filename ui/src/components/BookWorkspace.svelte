<script lang="ts">
  import type { PageNavigationTarget } from "../lib/navigation";
  import { onMount } from "svelte";
  import TabBar from "./TabBar.svelte";
  import BookBrainstorm from "./BookBrainstorm.svelte";
  import BookMapView from "./BookMap.svelte";
  import BookGuide from "./BookGuide.svelte";
  import { bookProgress, nextStage, stagesFor, type Family, type Stage } from "../lib/bookStages";
  import { save } from "@tauri-apps/plugin-dialog";
  import { join, tempDir } from "@tauri-apps/api/path";
  import { queueBookImport } from "../lib/bookImport";
  import { listBlocks } from "../lib/api";
  import { downloadText, manuscriptHtml } from "../lib/bookExport";
  import { mountPrintDocument, sendToPrinter, unmountPrintDocument } from "../lib/printing";
  import {
    BOOK_STATUSES, CODEX_KINDS, bookEntryCreate, bookExportEpub, bookExportMarkdown, bookStyleCatalog,
    type BookField, type BookStyle, bookProjectOpen, bookProjectUpdate, bookSectionPages, buildToc,
    type BookDetail, type BookEntry, type BookSection, type CodexKind, type TocNode,
  } from "../lib/bookProjects";

  let { bookId, initialTab, onTab, onNavigate, onBack }: { bookId: string; initialTab?: Tab; onTab?: (tab: Tab) => void; onNavigate: (target: PageNavigationTarget) => void; onBack: () => void } = $props();

  type Tab = BookSection | "brainstorm" | "export" | "map";
  // The order a book is made in: idea, outline, cast, then the writing.
  const TABS: { id: Tab; label: string }[] = [
    { id: "premise", label: "Premise" },
    { id: "plot", label: "Outline" },
    { id: "codex", label: "Codex" },
    { id: "arcs", label: "Arcs" },
    { id: "manuscript", label: "Manuscript" },
    { id: "map", label: "Story map" },
    { id: "brainstorm", label: "Brainstorm" },
    { id: "notes", label: "Notes" },
    { id: "export", label: "Export" },
  ];
  const ADD_LABEL: Partial<Record<Tab, string>> = {
    manuscript: "New chapter", codex: "New entry", arcs: "New arc", plot: "New page", notes: "New note",
  };
  const SECTION_PAGE: Partial<Record<Tab, string>> = { arcs: "Arcs", plot: "Plot", notes: "Notes" };

  let book = $state<BookDetail | null>(null);
  let tab = $state<Tab>(initialTab || "premise");
  let stages = $state<Stage[]>([]);
  let styles = $state<BookStyle[]>([]);
  let fields = $state<BookField[]>([]);
  let pickable = $state<BookEntry[]>([]);
  let voice = $state("");
  let exportBusy = $state(false);
  let toc = $state<TocNode[]>([]);
  let entries = $state<BookEntry[]>([]);
  let error = $state("");
  let name = $state("");
  let kind = $state<CodexKind>("character");
  let parent = $state("");

  const family = $derived<Family>((styles.find((x) => x.id === book?.style)?.family ?? "nonfiction") as Family);

  async function loadStages() {
    if (!book) return;
    try { stages = stagesFor(await bookProgress(book.id), family); } catch { stages = []; }
  }

  // Only the active tab's data is loaded, so opening a long book reads one page's blocks.
  async function refresh() {
    if (!book) return;
    try {
      if (tab === "manuscript") toc = buildToc(await listBlocks(book.manuscript_id));
      else if (tab === "brainstorm") pickable = await sectionChoices(book);
      else if (tab !== "export" && tab !== "premise" && tab !== "map") entries = await bookSectionPages(book.id, tab);
      error = "";
    } catch (e) {
      error = String(e);
    }
    void loadStages();
  }

  async function sectionChoices(b: BookDetail): Promise<BookEntry[]> {
    const chapters = buildToc(await listBlocks(b.manuscript_id));
    const flat = (nodes: TocNode[]): BookEntry[] =>
      nodes.flatMap((n) => [{ id: n.title, title: n.title, name: n.name, kind: null, updated_at: 0 }, ...flat(n.children)]);
    return [...flat(chapters), ...(await bookSectionPages(b.id, "codex")), ...(await bookSectionPages(b.id, "arcs"))];
  }

  let exportNote = $state("");

  async function runExport(kind: "md" | "pdf" | "epub" | "library") {
    if (!book) return;
    exportBusy = true;
    exportNote = "";
    try {
      if (kind === "epub") {
        const path = await save({ defaultPath: `${book.name}.epub`, filters: [{ name: "EPUB", extensions: ["epub"] }] });
        if (path) { await bookExportEpub(book.id, path); exportNote = "Saved."; }
        return;
      }
      if (kind === "library") {
        const path = await join(await tempDir(), `${book.name.replace(/[\\/:*?"<>|]/g, "_")}.epub`);
        await bookExportEpub(book.id, path);
        await queueBookImport("original", path);
        exportNote = "Import started. The EPUB appears in your Library shortly (see Jobs).";
        return;
      }
      const markdown = await bookExportMarkdown(book.id);
      if (kind === "md") downloadText(`${book.name}.md`, markdown, "text/markdown");
      else {
        mountPrintDocument(manuscriptHtml(markdown), "mono");
        try { await sendToPrinter("printer", undefined, book.name); } finally { unmountPrintDocument(); }
      }
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      exportBusy = false;
    }
  }

  async function add() {
    const label = ADD_LABEL[tab];
    if (!book || !label || tab === "brainstorm" || tab === "export" || tab === "map") return;
    try {
      const created = await bookEntryCreate(book.id, tab, name, {
        kind: tab === "codex" ? kind : undefined,
        parentBlockId: tab === "manuscript" && parent ? parent : undefined,
      });
      name = "";
      await refresh();
      onNavigate(created.title);
    } catch (e) {
      error = String(e);
    }
  }

  async function setMeta(patch: { status?: string; style?: string; field?: string; voice?: string }) {
    if (!book) return;
    try {
      await bookProjectUpdate(book.id, patch);
      book = { ...book, ...patch };
    } catch (e) {
      error = String(e);
    }
  }

  function select(id: Tab) {
    tab = id;
    onTab?.(id);
    name = "";
    void refresh();
  }

  const codexGroups = $derived(
    CODEX_KINDS.map((k) => ({ kind: k, items: entries.filter((e) => e.kind === k) })).filter((g) => g.items.length),
  );

  onMount(async () => {
    try {
      book = await bookProjectOpen(bookId);
      voice = book.voice;
      [styles, fields] = await bookStyleCatalog();
      // A book opened without a remembered tab resumes at the next step.
      if (!initialTab) {
        stages = stagesFor(await bookProgress(book.id), family);
        select(nextStage(stages).tab);
      } else await refresh();
    } catch (e) {
      error = String(e);
    }
  });
</script>

{#snippet node(item: TocNode, depth: number)}
  <li style:padding-left="{depth * 16}px">
    <button type="button" class="link" onclick={() => onNavigate(item.title)}>{item.name}</button>
    {#if item.children.length}
      <ul>{#each item.children as child (child.blockId)}{@render node(child, depth + 1)}{/each}</ul>
    {/if}
  </li>
{/snippet}

<section class="workspace" data-help-context={`writing-${tab}`}>
  <header>
    <button type="button" class="back" onclick={onBack} aria-label="Back to my books">←</button>
    <h2>{book?.name ?? "Book"}</h2>
    {#if book}
      <select value={book.status} onchange={(e) => setMeta({ status: e.currentTarget.value })} aria-label="Status">
        {#each BOOK_STATUSES as s (s)}<option value={s}>{s}</option>{/each}
      </select>
    {/if}
  </header>
  {#if book}
    <details class="style">
      <summary>Style: {styles.find((x) => x.id === book!.style)?.label ?? book.style}{book.field ? ` · ${fields.find((x) => x.id === book!.field)?.label ?? book.field}` : ""}</summary>
      <div class="add">
        <select value={book.style} onchange={(e) => setMeta({ style: e.currentTarget.value })} aria-label="Writing style">
          {#each styles as x (x.id)}<option value={x.id}>{x.label}</option>{/each}
        </select>
        <select value={book.field} onchange={(e) => setMeta({ field: e.currentTarget.value })} aria-label="Field of study">
          <option value="">No field</option>
          {#each fields as x (x.id)}<option value={x.id}>{x.label}</option>{/each}
        </select>
        <input bind:value={voice} maxlength="400" placeholder="Voice, e.g. dry, close third person" aria-label="Voice"
          onchange={() => setMeta({ voice })} />
      </div>
    </details>
  {/if}
  <TabBar tabs={TABS} value={tab} label="Book sections" onChange={select} />
  {#if book && stages.length}<BookGuide {stages} {tab} {family} onGo={select} />{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if book}
    {#if tab === "premise"}
      <div class="add">
        <button type="button" class="primary" onclick={() => onNavigate(`${book!.title}/Premise`)}>Write your premise</button>
        <button type="button" onclick={() => select("brainstorm")}>Sharpen it with AI</button>
      </div>
    {:else if tab === "map"}
      <BookMapView bookId={book.id} {onNavigate} />
    {:else if tab === "brainstorm"}
      <BookBrainstorm {book} sections={pickable} {onNavigate} />
    {:else if tab === "export"}
      <p class="muted">Joins the manuscript in table-of-contents order.</p>
      <div class="add">
        <button type="button" disabled={exportBusy} onclick={() => runExport("md")}>Save as Markdown</button>
        <button type="button" disabled={exportBusy} onclick={() => runExport("epub")}>Save as EPUB</button>
        <button type="button" disabled={exportBusy} onclick={() => runExport("library")}>Add EPUB to Library</button>
        <button type="button" disabled={exportBusy} onclick={() => runExport("pdf")}>Print / save as PDF</button>
      </div>
      {#if exportNote}<p class="muted" role="status">{exportNote}</p>{/if}
    {:else}
    <form class="add" onsubmit={(e) => { e.preventDefault(); void add(); }}>
      <input placeholder={ADD_LABEL[tab]} bind:value={name} aria-label={ADD_LABEL[tab]} />
      {#if tab === "codex"}
        <select bind:value={kind} aria-label="Entry type">{#each CODEX_KINDS as k (k)}<option value={k}>{k}</option>{/each}</select>
      {:else if tab === "manuscript"}
        <select bind:value={parent} aria-label="Place in">
          <option value="">Top level (chapter)</option>
          {#each toc as chapter (chapter.blockId)}<option value={chapter.blockId}>Scene in {chapter.name}</option>{/each}
        </select>
      {/if}
      <button type="submit" disabled={!name.trim()}>Add</button>
    </form>

    {#if tab === "manuscript"}
      {#if toc.length === 0}
        <p class="muted">The table of contents is empty. Add a chapter, then add scenes inside it.</p>
      {:else}
        <ul class="toc">{#each toc as item (item.blockId)}{@render node(item, 0)}{/each}</ul>
      {/if}
      <button type="button" class="link" onclick={() => onNavigate(`${book!.title}/Manuscript`)}>Edit table of contents</button>
    {:else if tab === "codex"}
      {#if codexGroups.length === 0}<p class="muted">No entries yet. Add characters, places, items, lore and subplots.</p>{/if}
      {#each codexGroups as group (group.kind)}
        <h3>{group.kind}</h3>
        <ul class="toc">{#each group.items as item (item.id)}<li><button type="button" class="link" onclick={() => onNavigate(item.title)}>{item.name}</button></li>{/each}</ul>
      {/each}
    {:else}
      {#if entries.length === 0}<p class="muted">Nothing here yet.</p>{/if}
      <ul class="toc">{#each entries as item (item.id)}<li><button type="button" class="link" onclick={() => onNavigate(item.title)}>{item.name}</button></li>{/each}</ul>
      <button type="button" class="link" onclick={() => onNavigate(`${book!.title}/${SECTION_PAGE[tab]}`)}>Open {tab} page</button>
    {/if}
    {/if}
  {/if}
</section>

<style>
  .workspace { padding: 16px; max-width: 900px; margin: 0 auto; }
  header { display: flex; align-items: center; gap: 8px; }
  h2 { margin: 0; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  h3 { text-transform: capitalize; margin: 14px 0 4px; font-size: 0.95em; color: var(--text-secondary); }
  .add { display: flex; flex-wrap: wrap; gap: 8px; margin: 12px 0; }
  .add input { flex: 1 1 180px; }
  input, select, button:not(.link):not(.back) { padding: 6px 8px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg-primary); color: var(--text-primary); font: inherit; }
  .primary { background: var(--btn-primary-bg) !important; color: var(--btn-primary-fg) !important; border-color: transparent !important; }
  .back { background: none; border: 0; color: var(--text-primary); font-size: 1.2em; cursor: pointer; }
  .style { margin: 8px 0; }
  .style summary { cursor: pointer; color: var(--text-secondary); }
  .toc, .toc ul { list-style: none; margin: 0; padding: 0; }
  .toc li { padding-top: 4px; }
  .link { background: none; border: 0; padding: 2px 0; color: var(--accent); cursor: pointer; font: inherit; text-align: left; }
  .muted { color: var(--text-secondary); }
  .error { color: var(--danger, #c0392b); }
</style>
