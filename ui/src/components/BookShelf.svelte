<script lang="ts">
  import type { PageNavigationTarget } from "../lib/navigation";
  import { onMount } from "svelte";
  import BookWorkspace from "./BookWorkspace.svelte";
  import {
    BOOK_CATEGORIES, BOOK_STATUSES, bookProjectCreate, bookProjectsList, bookStyleCatalog, type BookField, type BookStyle, categoriesOf, filterBooks,
    type BookSort, type BookSummary,
  } from "../lib/bookProjects";

  let { initialId = null, initialTab = "manuscript", onView, onNavigate }: {
    initialId?: string | null; initialTab?: string; onView?: (id: string | null, tab: string) => void;
    onNavigate: (target: PageNavigationTarget) => void;
  } = $props();

  let books = $state<BookSummary[]>([]);
  let loading = $state(true);
  let error = $state("");
  let category = $state("");
  let status = $state("");
  let query = $state("");
  let sort = $state<BookSort>("recent");
  let creating = $state(false);
  let newName = $state("");
  let newCategory = $state("novel");
  let newStyle = $state("general");
  let newField = $state("");
  let styles = $state<BookStyle[]>([]);
  let fields = $state<BookField[]>([]);
  const paper = $derived(styles.find((x) => x.id === newStyle)?.family === "paper");
  let openId = $state<string | null>(initialId);
  let openTab = $state(initialTab);
  function setView(id: string | null, tab = "manuscript") {
    openId = id;
    openTab = tab;
    onView?.(id, tab);
  }

  const visible = $derived(filterBooks(books, { category, status, query, sort }));
  const categories = $derived(categoriesOf(books));

  async function load() {
    try {
      books = await bookProjectsList();
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function create() {
    try {
      const book = await bookProjectCreate(newName, newCategory, newStyle, paper ? newField : "");
      creating = false;
      newName = "";
      setView(book.id);
      await load();
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => { void load(); void bookStyleCatalog().then(([a, b]) => { styles = a; fields = b; }); });
</script>

{#if openId}
  <BookWorkspace bookId={openId} initialTab={openTab as never} onTab={(t) => setView(openId, t)} {onNavigate} onBack={() => { setView(null); void load(); }} />
{:else}
  <section class="shelf">
    <header>
      <h2>My books</h2>
      <button type="button" class="primary" onclick={() => (creating = !creating)}>New book</button>
    </header>
    {#if creating}
      <form class="create" onsubmit={(e) => { e.preventDefault(); void create(); }}>
        <input placeholder="Title" bind:value={newName} aria-label="Book title" />
        <select bind:value={newCategory} aria-label="Category">
          {#each BOOK_CATEGORIES as c (c)}<option value={c}>{c}</option>{/each}
        </select>
        <select bind:value={newStyle} aria-label="Writing style">
          {#each styles as x (x.id)}<option value={x.id}>{x.label}</option>{/each}
        </select>
        {#if paper}
          <select bind:value={newField} aria-label="Field of study">
            <option value="">No field</option>
            {#each fields as x (x.id)}<option value={x.id}>{x.label}</option>{/each}
          </select>
        {/if}
        <button type="submit" class="primary" disabled={!newName.trim()}>Create</button>
      </form>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if books.length > 1}
      <div class="filters">
        <input type="search" placeholder="Search books" bind:value={query} aria-label="Search books" />
        <select bind:value={category} aria-label="Category filter">
          <option value="">All categories</option>
          {#each categories as c (c)}<option value={c}>{c}</option>{/each}
        </select>
        <select bind:value={status} aria-label="Status filter">
          <option value="">Any status</option>
          {#each BOOK_STATUSES as s (s)}<option value={s}>{s}</option>{/each}
        </select>
        <select bind:value={sort} aria-label="Sort">
          <option value="recent">Recent</option>
          <option value="title">Title</option>
        </select>
      </div>
    {/if}
    {#if loading}
      <p class="muted">Loading…</p>
    {:else if books.length === 0}
      <p class="muted">No books yet. Create one to start writing with a manuscript, a story bible and an outline.</p>
    {:else}
      <ul class="books">
        {#each visible as book (book.id)}
          <li><button type="button" class="book" onclick={() => setView(book.id)}>
            <strong>{book.name}</strong>
            <span>{book.category} · {book.status} · {book.entries} {book.entries === 1 ? "chapter" : "chapters"}</span>
          </button></li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .shelf { padding: 16px; max-width: 900px; margin: 0 auto; }
  header { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  h2 { margin: 0; }
  .create, .filters { display: flex; flex-wrap: wrap; gap: 8px; margin: 12px 0; }
  .create input { flex: 1 1 200px; }
  .filters input { flex: 1 1 160px; }
  input, select { padding: 6px 8px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg-primary); color: var(--text-primary); font: inherit; }
  .primary { padding: 6px 14px; border: 0; border-radius: 6px; background: var(--btn-primary-bg); color: var(--btn-primary-fg); cursor: pointer; font: inherit; }
  .primary:disabled { opacity: 0.5; cursor: default; }
  .books { list-style: none; padding: 0; margin: 12px 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 10px; }
  .book { width: 100%; text-align: left; display: flex; flex-direction: column; gap: 4px; padding: 12px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg-secondary); color: var(--text-primary); cursor: pointer; font: inherit; }
  .book span, .muted { color: var(--text-secondary); font-size: 0.85em; }
  .error { color: var(--danger, #c0392b); }
</style>
