<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { getPage, listBlocks } from "../lib/api";
  import { flushPageEditors } from "../lib/editorPersistence";
  import { analyzeWriting, cancelWriting, isWritingBlock, type WritingAnalysis } from "../lib/writing";
  import {
    analyzeProcedural, verdictFor, type SectionScore, type DetectorScore, type Reliability,
  } from "../lib/aiDetection";
  import { scanWatermarks, type WatermarkReport } from "../lib/aiWatermark";
  import SettingsHelp from "./SettingsHelp.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import type { ModelChoice } from "../lib/modelChoices";

  let { pageId, pageTitle }: { pageId: string; pageTitle: string } = $props();

  type Scope = "selection" | "day" | "page";
  type Mode = "procedural" | "ai";

  let mode = $state<Mode>("procedural");
  let model = $state<ModelChoice | null>(null);
  let proceduralScore = $state<number | null>(null);
  let assessment = $state<WritingAnalysis | null>(null);
  let analyzedMode = $state<Mode>("procedural");
  let operationId = $state<string | null>(null);
  let busy = $state(false);
  let error = $state("");
  let notes = $state<string[]>([]);
  let source = $state("");
  let scores = $state<DetectorScore[]>([]);
  let sections = $state<SectionScore[]>([]);
  let aiShare = $state<number | null>(null);
  let reliability = $state<Reliability>("low");
  let wordCount = $state(0);
  let watermarks = $state<WatermarkReport | null>(null);
  let lastSelection = "";
  let cancelled = false;
  onDestroy(() => {
    cancelled = true;
    if (operationId) void cancelWriting(operationId).catch((cause) => console.error("Could not cancel analysis", cause));
  });

  async function stop() {
    if (!operationId) return;
    try { await cancelWriting(operationId); }
    catch (cause) { error = `Could not cancel analysis: ${String(cause)}`; }
  }

  onMount(() => {
    // Clicking a panel button would normally clear the editor selection, so the
    // latest non-empty selection made outside this panel is remembered.
    const remember = () => {
      const selection = window.getSelection();
      const text = selection?.toString() ?? "";
      if (!text.trim()) return;
      const anchor = selection?.anchorNode;
      const element = anchor instanceof Element ? anchor : anchor?.parentElement;
      if (element?.closest(".analysis-panel")) return;
      lastSelection = text;
    };
    document.addEventListener("selectionchange", remember);
    return () => document.removeEventListener("selectionchange", remember);
  });

  function todayTitle(): string {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  }

  async function pageText(id: string): Promise<{ title: string; text: string; blocks: { id: string; content: string }[] }> {
    await flushPageEditors(id);
    const page = await getPage({ id });
    const blocks = (await listBlocks(id)).filter(isWritingBlock).map(({ id: blockId, content }) => ({ id: blockId, content }));
    return { title: page.title, text: blocks.map((b) => b.content).join("\n\n"), blocks };
  }

  async function run(scope: Scope) {
    if (busy) return;
    busy = true;
    error = "";
    notes = [];
    assessment = null;
    proceduralScore = null;
    scores = [];
    sections = [];
    watermarks = null;
    analyzedMode = mode;
    const selectedModel = model;
    try {
      let text = "";
      let blocks: { id: string; content: string }[] = [];
      if (scope === "selection") {
        text = lastSelection;
        if (!text.trim()) throw new Error("Select some text in the editor first.");
        source = "Selected text";
      } else if (scope === "day") {
        let page;
        try { page = await getPage({ title: todayTitle() }); } catch { throw new Error("There is no journal entry for today yet."); }
        const captured = await pageText(page.id);
        text = captured.text; blocks = captured.blocks;
        source = `Today (${captured.title})`;
      } else {
        if (!pageId) throw new Error("Open a page first.");
        const captured = await pageText(pageId);
        text = captured.text; blocks = captured.blocks;
        source = pageTitle || captured.title;
      }
      if (!text.trim()) throw new Error("There is no text to analyze.");

      const procedural = analyzeProcedural(text);
      if (cancelled) return;
      wordCount = procedural.words;
      sections = procedural.sections;
      aiShare = procedural.aiShare;
      reliability = procedural.reliability;
      watermarks = scanWatermarks(text);
      proceduralScore = procedural.overall;
      scores = procedural.scores;
      if (mode === "ai") {
        operationId = crypto.randomUUID();
        try {
          assessment = await analyzeWriting(scope === "selection" ? text : blocks, operationId, selectedModel);
        } catch (cause) {
          notes = [...notes, `LLM assessment unavailable: ${String(cause)}`];
        } finally { operationId = null; }
      }
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      busy = false;
    }
  }

  const hasResult = $derived(scores.length > 0 || watermarks !== null);
</script>

<section class="analysis-panel" aria-label="AI text analysis" data-help-context="analysis">
  <div class="top">
    <h3>Analysis</h3>
    <SettingsHelp title="AI text analysis">
      <p>Scores estimate how closely text resembles typical AI output, from 0 (human-like) to 100 (AI-like). They are heuristics, not proof: human writing can score high and edited AI text can score low. Short text (under about 150 words) is unreliable.</p>
      <p><strong>Procedural</strong> scores use sentence-length variation, vocabulary variety, repetition, stock AI phrasing and structure. They run on your device and need no model.</p>
      <p><strong>Procedural + AI</strong> asks the selected local or server LLM to assess the original text independently. Its estimate never uses or replaces the procedural score. Settings &gt; AI has a separate editable writing assessment prompt. A server receives the selected text. Long text may be sampled; coverage is shown.</p>
      <p><strong>Watermarks:</strong> the local character scan finds artifacts, not proof of AI authorship. Statistical watermarks need a matching supported verifier and configuration (and a key where applicable); no such verifier runs here. A model's opinion cannot verify them.</p>
    </SettingsHelp>
  </div>

  <label class="model">
    <span>Method</span>
    <select bind:value={mode} disabled={busy}>
      <option value="procedural">Procedural</option>
      <option value="ai">Procedural + AI</option>
    </select>
  </label>
  {#if mode === "ai"}<ModelPicker feature="analysis" bind:choice={model} disabled={busy} />{/if}

  <div class="actions" role="group" aria-label="Analyze">
    <!-- mousedown is cancelled so the editor keeps its text selection. -->
    <button onmousedown={(e) => e.preventDefault()} disabled={busy} onclick={() => run("selection")}>Selected text</button>
    <button disabled={busy} onclick={() => run("day")}>Today</button>
    <button disabled={busy || !pageId} onclick={() => run("page")}>Page</button>
  </div>

  {#if busy}<p role="status" class="muted">Analyzing…</p>{#if operationId}<button onclick={stop}>Cancel analysis</button>{/if}{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#each notes as note}<p class="muted" role="status">{note}</p>{/each}

  {#if hasResult && !error}
    <div class="result">
      <p class="muted">{source} · {wordCount} words</p>
        <div class:pair={analyzedMode === "ai"}>
          <div class="gauge" role="img" aria-label={`Procedural score ${proceduralScore ?? "unavailable"} percent`}>
            <small class="muted">Procedural</small>
            <strong>{proceduralScore === null ? "—" : `${proceduralScore}%`}</strong>
            <span>{verdictFor(proceduralScore)}</span>
          </div>
          {#if analyzedMode === "ai"}
          <div class="gauge" role="img" aria-label={assessment?.score == null ? "LLM estimate unavailable or inconclusive" : `LLM AI-likeness estimate ${assessment.score} percent`}>
            <small class="muted">LLM estimate</small>
            <strong>{assessment?.score == null ? "—" : `${assessment.score}%`}</strong>
            <span>{assessment ? verdictFor(assessment.score) : busy ? "Assessing…" : "Unavailable"}</span>
          </div>
          {/if}
        </div>
        {#if reliability !== "high"}<small class="muted">Reliability: {reliability}{reliability === "low" ? " — text is short" : ""}</small>{/if}
      <p class="muted">Uncalibrated AI-likeness estimates, not authorship probabilities or proof. Do not use alone for grading penalties or disciplinary decisions.</p>
      {#if assessment}
        <article class="method" aria-label="LLM explanation">
          <strong>Model observations</strong>
          <p>{assessment.summary}</p>
          <small class="muted">Reviewed {assessment.analyzedWordCount} of {assessment.wordCount} words · {assessment.chunksAnalyzed} of {assessment.chunksTotal} samples</small>
          {#each assessment.findings as finding}
            <div><strong>{finding.label}</strong><p>{finding.detail}</p><blockquote>{finding.quote}</blockquote></div>
          {/each}
          {#if !assessment.findings.length}<p class="muted">No supported source quotations were returned.</p>{/if}
        </article>
      {/if}
      {#if sections.length > 1 && aiShare !== null}
        <article class="method" aria-label="Sections">
          <div class="row"><span>Sections above the procedural threshold</span><strong>{Math.round(aiShare * 100)}%</strong></div>
          <p class="muted">These are procedural scores, not a measured proportion of AI authorship. The procedural score follows the more AI-like sections.</p>
          {#each sections as sec (sec.index)}
            <div class="row"><span class="muted">{sec.preview}…</span><strong>{sec.score}%</strong></div>
            <div class="bar"><div style:width="{sec.score}%"></div></div>
          {/each}
        </article>
      {/if}
      {#each scores as s (s.id)}
        <article class="method" title={s.basis}>
          <div class="row"><span>{s.label}</span><strong>{s.score === null ? "n/a" : `${s.score}%`}</strong></div>
          {#if s.score !== null}<div class="bar"><div style:width="{s.score}%"></div></div>{/if}
          <p class="muted">{s.detail}</p>
        </article>
      {/each}
      {#if watermarks}
        <article class="method" aria-label="Text artifact scan">
          <div class="row"><span>Text artifacts</span>
            <strong>{watermarks.verdict === "found" ? "Found" : watermarks.verdict === "possible" ? "Possible" : "None found"}</strong></div>
          {#each watermarks.findings as f (f.id)}
            <p><strong>{f.label}</strong> ×{f.count}{f.confidence === "possible" ? " (possible)" : ""}<br /><span class="muted">{f.detail}</span></p>
            {#each f.examples as ex}<code>{ex}</code>{/each}
          {/each}
          <p class="muted">Statistical watermark: not verified. These character and citation artifacts do not establish who wrote the text; none found does not mean unmarked.</p>
        </article>
      {/if}
    </div>
  {/if}
</section>

<style>
  .analysis-panel { display: flex; flex-direction: column; gap: 10px; color: var(--text-primary); font-size: 13px; overflow-y: auto; min-height: 0; }
  .top { display: flex; align-items: center; justify-content: space-between; }
  h3, p { margin: 0; }
  h3 { font-size: 16px; }
  .model { display: flex; align-items: center; gap: 8px; }
  .model > select { flex: 1; min-width: 0; background: var(--bg-secondary); color: var(--text-primary); border: 1px solid var(--border); border-radius: 6px; padding: 5px 8px; font: inherit; }
  .actions { display: flex; gap: 6px; }
  .actions button { flex: 1; border: 1px solid var(--border); border-radius: 6px; padding: 7px 8px; background: var(--bg-secondary); color: var(--text-primary); cursor: pointer; font: inherit; }
  .actions button:hover:not(:disabled) { background: var(--bg-hover); }
  .actions button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .actions button:disabled { opacity: 0.5; cursor: not-allowed; }
  .muted { color: var(--text-muted); font-size: 12px; line-height: 1.45; }
  .error { color: var(--danger, var(--text-primary)); }
  .result { display: flex; flex-direction: column; gap: 10px; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .pair .gauge { text-align: center; }
  .gauge { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 12px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg-secondary); }
  .gauge strong { font-size: 30px; font-weight: 600; }
  .method { padding: 10px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg-secondary); display: flex; flex-direction: column; gap: 6px; }
  .row { display: flex; justify-content: space-between; gap: 8px; }
  .bar { height: 6px; border-radius: 3px; background: var(--border); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); }
  code { display: block; font-size: 11px; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--text-secondary); }
</style>
