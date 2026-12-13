<script lang="ts">
  import type { PageNavigationTarget } from "../lib/navigation";
  import { onMount } from "svelte";
  import AssistantConversation from "./AssistantConversation.svelte";
  import { getGraphInfo } from "../lib/api";
  import { getSourceConversation, sendAssistantQuestion, type AssistantThread } from "../lib/assistantConversations";
  import {
    bookAiContext, bookPrompts, fillPrompt, groupPrompts, promptNeeds,
    type BookDetail, type BookEntry, type BookPrompt,
  } from "../lib/bookProjects";

  let { book, sections, onNavigate }: {
    book: BookDetail;
    /** Pages the author can point the AI at, keyed by title: chapters, Codex and Arcs. */
    sections: BookEntry[];
    onNavigate: (target: PageNavigationTarget) => void;
  } = $props();

  let thread = $state<AssistantThread | null>(null);
  let prompts = $state<BookPrompt[]>([]);
  let focusKey = $state("");
  let topic = $state("");
  let error = $state("");

  const groups = $derived(groupPrompts(prompts));
  const focusTitle = $derived(sections.find((s) => s.title === focusKey)?.name ?? "");

  async function run(prompt: BookPrompt) {
    if (!thread) return;
    const needs = promptNeeds(prompt.template);
    if (needs.section && !focusKey) { error = "Choose a section first."; return; }
    if (needs.topic && !topic.trim()) { error = "Type a topic first."; return; }
    error = "";
    thread.mode = prompt.web ? "web" : "answer";
    thread.draft = fillPrompt(prompt.template, { section: focusTitle, topic });
    await sendAssistantQuestion(thread);
  }

  onMount(async () => {
    try {
      const graph = await getGraphInfo();
      const t = getSourceConversation(graph.path, book.id, book.name);
      // Style, Codex, Plot and the chosen section go with every question, so
      // typed follow-ups are as informed as the one-click prompts.
      t.questionPrefix = async () => {
        const { system, context } = await bookAiContext(book.id, focusKey || undefined);
        return `${system}\n${context}`;
      };
      thread = t;
      prompts = await bookPrompts(book.id);
    } catch (e) {
      error = String(e);
    }
  });
</script>

<div class="brainstorm">
  <div class="controls">
    <select bind:value={focusKey} aria-label="Section to work on">
      <option value="">Whole book</option>
      {#each sections as s (s.title)}<option value={s.title}>{s.name}</option>{/each}
    </select>
    <input bind:value={topic} placeholder="Topic (for research prompts)" aria-label="Topic" />
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#each groups as g (g.group)}
    <div class="group">
      <span class="label">{g.group}</span>
      {#each g.items as p (p.id)}
        <button type="button" class="chip" title={p.template} onclick={() => run(p)}>{fillPrompt(p.label, { section: focusTitle, topic })}</button>
      {/each}
    </div>
  {/each}
  <p class="muted">
    Add your own on the <button type="button" class="link" onclick={() => onNavigate(`${book.title}/Prompts`)}>Prompts page</button>
    as <code>Label =&gt; prompt</code>, one per block.
  </p>
  {#if thread}
    <div class="chat"><AssistantConversation {thread} compact {onNavigate} /></div>
  {/if}
</div>

<style>
  .brainstorm { display: flex; flex-direction: column; gap: 8px; }
  .controls, .group { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .controls input { flex: 1 1 160px; }
  .label { font-size: 0.8em; color: var(--text-secondary); min-width: 76px; }
  .chip, input, select { padding: 5px 9px; border: 1px solid var(--border); border-radius: 14px; background: var(--bg-primary); color: var(--text-primary); font: inherit; }
  input, select { border-radius: 6px; }
  .chip { cursor: pointer; }
  .chip:hover { border-color: var(--accent); }
  .link { background: none; border: 0; padding: 0; color: var(--accent); cursor: pointer; font: inherit; }
  .chat { min-height: 360px; display: flex; flex-direction: column; }
  .muted { color: var(--text-secondary); font-size: 0.85em; margin: 0; }
  .error { color: var(--danger, #c0392b); margin: 0; }
</style>
