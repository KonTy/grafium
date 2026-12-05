<script lang="ts">
  import { onMount } from "svelte";
  import TabBar from "./TabBar.svelte";
  import { listBlocks } from "../lib/api";
  import {
    BOOK_STATUSES, CODEX_KINDS, bookEntryCreate, bookProjectOpen, bookProjectUpdate, bookSectionPages, buildToc,
    type BookDetail, type BookEntry, type BookSection, type CodexKind, type TocNode,
  } from "../lib/bookProjects";

  let { bookId, onNavigate, onBack }: { bookId: string; onNavigate: (title: string) => void; onBack: () => void } = $props();

  const TABS: { id: BookSection; label: string }[] = [
    { id: "manuscript", label: "Manuscript" },
    { id: "codex", label: "Codex" },
    { id: "plot", label: "Plot" },
    { id: "notes", label: "Notes" },
  ];
  const ADD_LABEL: Record<BookSection, string> = { manuscript: "New chapter", codex: "New entry", plot: "New page", notes: "New note" };

  let book = $state<BookDetail | null>(null);
  let tab = $state<BookSection>("manuscript");
  let toc = $state<TocNode[]>([]);
  let entries = $state<BookEntry[]>([]);
  let error = $state("");
  let name = $state("");
  let kind = $state<CodexKind>("character");
  let parent = $state("");

  // Only the active tab's data is loaded, so opening a long book reads one page's blocks.
  async function refresh() {
    if (!book) return;
    try {
      if (tab === "manuscript") toc = buildToc(await listBlocks(book.manuscript_id));
      else entries = await bookSectionPages(book.id, tab);
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  async function add() {
    if (!book) return;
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

  async function setMeta(patch: { status?: string }) {
    if (!book) return;
    try {
      await bookProjectUpdate(book.id, patch);
      book = { ...book, ...patch };
    } catch (e) {
      error = String(e);
    }
  }

  function select(id: BookSection) {
    tab = id;
    name = "";
    void refresh();
  }

  const codexGroups = $derived(
    CODEX_KINDS.map((k) => ({ kind: k, items: entries.filter((e) => e.kind === k) })).filter((g) => g.items.length),
  );

  onMount(async () => {
    try {
      book = await bookProjectOpen(bookId);
      await refresh();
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

<section class="workspace">
  <header>
    <button type="button" class="back" onclick={onBack} aria-label="Back to my books">←</button>
    <h2>{book?.name ?? "Book"}</h2>
    {#if book}
      <select value={book.status} onchange={(e) => setMeta({ status: e.currentTarget.value })} aria-label="Status">
        {#each BOOK_STATUSES as s (s)}<option value={s}>{s}</option>{/each}
      </select>
    {/if}
  </header>
  <TabBar tabs={TABS} value={tab} label="Book sections" onChange={select} />
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if book}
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
      <button type="button" class="link" onclick={() => onNavigate(tab === "plot" ? book!.title + "/Plot" : book!.title + "/Notes")}>Open {tab} page</button>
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
  .back { background: none; border: 0; color: var(--text-primary); font-size: 1.2em; cursor: pointer; }
  .toc, .toc ul { list-style: none; margin: 0; padding: 0; }
  .toc li { padding-top: 4px; }
  .link { background: none; border: 0; padding: 2px 0; color: var(--accent); cursor: pointer; font: inherit; text-align: left; }
  .muted { color: var(--text-secondary); }
  .error { color: var(--danger, #c0392b); }
</style>
