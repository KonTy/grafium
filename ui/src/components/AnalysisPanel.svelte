<script lang="ts">
  import { onMount } from "svelte";
  import { getPage, listBlocks } from "../lib/api";
  import { flushPageEditors } from "../lib/editorPersistence";
  import { analyzeWriting, isWritingBlock, scoreTextTokens } from "../lib/writing";
  import {
    aggregateSections, analyzeProcedural, analyzeTokenStats, combineOverall, splitSections, verdictFor, weightedOverall, type SectionScore, type DetectorScore, type Reliability,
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
  let aiScore = $state<number | null>(null);
  let aiLabel = $state("");
  let busy = $state(false);
  let error = $state("");
  let notes = $state<string[]>([]);
  let source = $state("");
  let scores = $state<DetectorScore[]>([]);
  let overall = $state<number | null>(null);
  let sections = $state<SectionScore[]>([]);
  let aiShare = $state<number | null>(null);
  let reliability = $state<Reliability>("low");
  let wordCount = $state(0);
  let watermarks = $state<WatermarkReport | null>(null);
  let lastSelection = "";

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
      wordCount = procedural.words;
      sections = procedural.sections;
      aiShare = procedural.aiShare;
      reliability = procedural.reliability;
      watermarks = scanWatermarks(text);
      let modelScores: DetectorScore[] = [];
      let judged: DetectorScore | null = null;
      let modelOverride: number | null = null;

      if (mode === "ai") {
        let tokenScored = false;
        try {
          const stats = await scoreTextTokens(text, model);
          if (stats) {
            tokenScored = true;
            modelScores = analyzeTokenStats(stats);
            if (procedural.sections.length > 1) {
              const perSection: number[] = [];
              for (const chunk of splitSections(text)) {
                const chunkStats = await scoreTextTokens(chunk, model);
                const chunkOverall = chunkStats ? weightedOverall(analyzeTokenStats(chunkStats), { curvature: 0.45, perplexity: 0.3, rank: 0.25 }) : null;
                if (chunkOverall !== null) perSection.push(chunkOverall);
              }
              modelOverride = aggregateSections(perSection);
            }
            if (stats.truncated) notes = [...notes, "Text was longer than the model's context; only the start was scored."];
          }
        } catch (cause) { notes = [...notes, `Token scoring failed: ${String(cause)}`]; }
        if (!tokenScored) {
          // Servers cannot expose token probabilities, so the model gives its own reading instead.
          if (!blocks.length) notes = [...notes, "This model cannot score a selection (no token probabilities). Choose a model on this computer, or analyze a page or day."];
          else {
            try {
              const result = await analyzeWriting(blocks, crypto.randomUUID(), model);
              if (result.score !== null) {
                judged = {
                  id: "judge", label: "Model judgement", score: result.score, detail: result.summary,
                  basis: "The model's own reading of the text. Subjective; models are poor at recognising their own output.",
                };
              }
            } catch (cause) { notes = [...notes, `Model judgement failed: ${String(cause)}`]; }
          }
        }
        aiScore = judged?.score ?? modelOverride ?? weightedOverall(modelScores, { curvature: 0.45, perplexity: 0.3, rank: 0.25 });
        aiLabel = tokenScored ? "AI model (token probabilities)" : "AI model (judgement)";
      } else {
        aiScore = null;
      }
      proceduralScore = procedural.overall;
      scores = [...procedural.scores, ...modelScores, ...(judged ? [judged] : [])];
      overall = combineOverall(procedural.scores, modelScores, judged, { procedural: procedural.overall, model: modelOverride });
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
      <p><strong>Procedural + AI</strong> also scores the text with the model you pick, and shows the two scores separately. A model on this computer adds perplexity, GLTR token ranks and a Fast-DetectGPT-style curvature score from its token probabilities. A server model cannot expose those, so it gives its own opinion instead; the text is sent to that server.</p>
      <p><strong>Watermarks:</strong> Grafium checks for hidden Unicode characters, hidden payloads, look-alike letters and chatbot citation residue. Statistical watermarks from vendors need their secret key and cannot be detected here; no published detector exists for Claude or OpenAI text. "None found" does not mean unmarked.</p>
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

  {#if busy}<p role="status" class="muted">Analyzing…</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#each notes as note}<p class="muted" role="status">{note}</p>{/each}

  {#if hasResult && !error}
    <div class="result">
      <p class="muted">{source} · {wordCount} words</p>
      {#if aiScore !== null}
        <div class="pair">
          <div class="gauge" role="img" aria-label={`Procedural score ${proceduralScore ?? "unavailable"} percent`}>
            <small class="muted">Procedural</small>
            <strong>{proceduralScore === null ? "—" : `${proceduralScore}%`}</strong>
            <span>{verdictFor(proceduralScore)}</span>
          </div>
          <div class="gauge" role="img" aria-label={`${aiLabel} score ${aiScore} percent`}>
            <small class="muted">{aiLabel}</small>
            <strong>{aiScore}%</strong>
            <span>{verdictFor(aiScore)}</span>
          </div>
        </div>
        {#if reliability !== "high"}<small class="muted">Reliability: {reliability}{reliability === "low" ? " — text is short" : ""}</small>{/if}
      {:else}
        <div class="gauge" role="img" aria-label={overall === null ? "Not enough text to score" : `AI-likelihood ${overall} percent`}>
          <strong>{overall === null ? "—" : `${overall}%`}</strong>
          <span>{verdictFor(overall)}</span>
          {#if reliability !== "high"}<small class="muted">Reliability: {reliability}{reliability === "low" ? " — text is short" : ""}</small>{/if}
        </div>
      {/if}
      {#if sections.length > 1 && aiShare !== null}
        <article class="method" aria-label="Sections">
          <div class="row"><span>Sections that look AI-written</span><strong>{Math.round(aiShare * 100)}%</strong></div>
          <p class="muted">Long text is scored in sections of about 150 words, so a human paragraph in AI text, or the reverse, does not hide it. The overall score follows the more AI-like sections.</p>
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
        <article class="method" aria-label="Watermark scan">
          <div class="row"><span>Watermarks</span>
            <strong>{watermarks.verdict === "found" ? "Found" : watermarks.verdict === "possible" ? "Possible" : "None found"}</strong></div>
          {#each watermarks.findings as f (f.id)}
            <p><strong>{f.label}</strong> ×{f.count}{f.confidence === "possible" ? " (possible)" : ""}<br /><span class="muted">{f.detail}</span></p>
            {#each f.examples as ex}<code>{ex}</code>{/each}
          {/each}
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
