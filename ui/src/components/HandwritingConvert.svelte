<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { cancelHandwriting, recognizeHandwriting, saveHandwritingCorrection } from "../lib/api";
  import { aiGetConfig } from "../lib/knowledge";
  import {
    closeHandwriting,
    handwritingState,
    openHandwritingTraining,
  } from "../lib/handwriting.svelte";
  import { describeError, showToast } from "../lib/toast.svelte";

  let text = $state("");
  let originalText = $state("");
  let originalLines = $state<string[]>([]);
  let learnFromEdits = $state(true);
  let phase = $state<"reading" | "review" | "failed">("reading");
  let progress = $state({ done: 0, total: 0 });
  let message = $state("");
  let area: HTMLTextAreaElement | undefined = $state();
  let mountedInline = $state(false);
  let run = 0;

  async function modelsDir(): Promise<string | undefined> {
    try {
      return (await aiGetConfig()).local?.models_dir || undefined;
    } catch {
      return undefined;
    }
  }

  const request = $derived(handwritingState.request);
  const edited = $derived(text.trim() !== originalText.trim());

  function findDrawingAnchor(req: { path: string; anchorEl?: HTMLElement | null }): HTMLElement | null {
    if (req.anchorEl && req.anchorEl.isConnected) {
      return (
        (req.anchorEl.closest(".ink-figure, .fc-img-wrap, figure, .cm-image-widget") as HTMLElement | null) ??
        req.anchorEl
      );
    }
    const filename = req.path.split("/").pop();
    if (!filename) return null;
    const encoded = encodeURIComponent(filename);
    const imgs = document.querySelectorAll<HTMLImageElement>("img");
    for (let i = imgs.length - 1; i >= 0; i--) {
      const img = imgs[i];
      const src = img.getAttribute("src") || "";
      if (src.includes(filename) || src.includes(encoded)) {
        return (
          (img.closest(".ink-figure, .fc-img-wrap, figure, .cm-image-widget") as HTMLElement | null) ??
          img
        );
      }
    }
    return null;
  }

  /**
   * Portals the review card below the drawing in the document flow so the user can scroll and compare.
   * It goes after the whole block: inside it, a tap would start editing and re-render the card away.
   */
  function mountBelowDrawing(node: HTMLElement, req: { path: string; anchorEl?: HTMLElement | null }) {
    const place = (target: { path: string; anchorEl?: HTMLElement | null }) => {
      const drawing = findDrawingAnchor(target);
      const anchor = drawing?.closest<HTMLElement>(".block-item") ?? drawing;
      if (anchor && anchor.parentElement) {
        anchor.insertAdjacentElement("afterend", node);
        mountedInline = true;
        node.scrollIntoView({ behavior: "smooth", block: "nearest" });
      } else {
        mountedInline = false;
      }
    };
    place(req);
    const raf = requestAnimationFrame(() => {
      if (!mountedInline) place(req);
    });
    return {
      update(next: { path: string; anchorEl?: HTMLElement | null }) {
        place(next);
      },
      destroy() {
        cancelAnimationFrame(raf);
        node.remove();
        mountedInline = false;
      },
    };
  }

  $effect(() => {
    const current = request;
    if (!current) return;
    const id = ++run;
    text = "";
    originalText = "";
    originalLines = [];
    phase = "reading";
    progress = { done: 0, total: 0 };
    let finished = false;
    let unlisten: (() => void) | undefined;
    void (async () => {
      try {
        const stop = await listen<{ done: number; total: number }>("handwriting-progress", ({ payload }) => {
          if (id === run) progress = payload;
        });
        if (id !== run) { stop(); return; }
        unlisten = stop;
        const models = await modelsDir();
        if (id !== run) return;
        const result = await recognizeHandwriting(current.path, models);
        finished = true;
        if (id !== run) return;
        if (/^[\d\W_]{0,2}$/.test(result.text.trim())) {
          message = "Could not read this handwriting. Try writing larger, with more space between lines, then convert again.";
          phase = "failed";
          return;
        }
        text = result.text;
        originalText = result.text;
        originalLines = result.lines.map((l) => l.text);
        phase = "review";
        queueMicrotask(() => area?.focus());
      } catch (e) {
        finished = true;
        if (id !== run) return;
        message = describeError(e);
        phase = "failed";
      }
    })();
    return () => {
      if (id === run) run++;
      unlisten?.();
      if (!finished) void cancelHandwriting().catch(() => {});
    };
  });

  function cancel() {
    run++;
    closeHandwriting();
  }

  async function accept(deleteDrawing: boolean) {
    const current = request;
    if (!current) return;
    const body = text.trim();
    const shouldLearn = learnFromEdits && edited;
    const savedPath = current.path;
    const savedOrigLines = [...originalLines];
    run++;
    closeHandwriting();
    if (!body) {
      showToast("No text was recognized in the drawing.");
      return;
    }
    if (shouldLearn) {
      try {
        const res = await saveHandwritingCorrection(savedPath, savedOrigLines, body);
        showToast(
          `Learned from your edits (${res.stats.sampleCount} samples, ${res.stats.learnedWords} words)`,
        );
      } catch (e) {
        // Never block inserting the recognized text if saving training data fails.
        showToast(`Your edits could not be learned: ${describeError(e)}`, "error");
      }
    }
    try {
      if (deleteDrawing && current.onAcceptAndDelete) {
        await current.onAcceptAndDelete(body);
      } else {
        await current.onAccept(body);
      }
    } catch (e) {
      showToast(`Could not insert the text: ${describeError(e)}`);
    }
  }

  function openTrain() {
    cancel();
    openHandwritingTraining();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && phase === "review") {
      event.preventDefault();
      void accept(false);
    }
  }
</script>

{#if request}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="hw-panel"
    class:hw-dock={!mountedInline}
    role="region"
    aria-labelledby="hw-title"
    tabindex="-1"
    use:mountBelowDrawing={request}
    onkeydown={onKeydown}
  >
    <div class="hw-head">
      <h2 id="hw-title">Handwriting to text</h2>
      <button
        type="button"
        class="hw-train-btn"
        onclick={openTrain}
        title="Write sample sentences so Grafium learns your handwriting"
      >
        Train on my writing…
      </button>
    </div>
    {#if phase === "reading"}
      <p class="hw-status" role="status">
        Reading your handwriting{progress.total ? ` — ${progress.done} of ${progress.total}` : "…"}
      </p>
      <progress max={progress.total || 1} value={progress.done}></progress>
    {:else if phase === "failed"}
      <p class="hw-error" role="alert">{message}</p>
    {:else}
      <textarea bind:this={area} bind:value={text} rows="6" aria-label="Recognized text"></textarea>
    {/if}
    <div class="hw-footer">
      {#if phase === "review"}
        <label class="hw-learn" title="Save your edits to improve recognition on your handwriting">
          <input type="checkbox" bind:checked={learnFromEdits} />
          Learn from my edits
        </label>
      {/if}
      <div class="hw-actions">
        <button type="button" onclick={cancel}>{phase === "review" ? "Cancel" : "Close"}</button>
        {#if phase === "review"}
          {#if request.onAcceptAndDelete}
            <button
              type="button"
              class="danger"
              onclick={() => accept(true)}
              disabled={!text.trim()}
              title="Insert the text and delete the drawing above"
            >
              Insert &amp; delete drawing
            </button>
          {/if}
          <button type="button" class="primary" onclick={() => accept(false)} disabled={!text.trim()}>
            Insert text
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .hw-panel {
    margin: 10px 0 14px;
    max-width: 720px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    border: 1px solid var(--accent, var(--border));
    border-radius: 10px;
    background: var(--surface-overlay, var(--bg-secondary));
    color: var(--text-primary);
    box-shadow: 0 2px 10px rgb(0 0 0 / 12%);
  }
  .hw-panel.hw-dock {
    position: fixed;
    left: 50%;
    bottom: 12px;
    transform: translateX(-50%);
    z-index: 3100;
    width: min(680px, 94vw);
    margin: 0;
  }
  .hw-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  h2 {
    margin: 0;
    font-size: 1em;
  }
  .hw-train-btn {
    padding: 4px 10px;
    font-size: 0.85em;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-primary);
    cursor: pointer;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-primary);
    color: var(--text-primary);
    font: inherit;
    resize: vertical;
  }
  progress {
    width: 100%;
  }
  .hw-status {
    margin: 0;
    color: var(--text-secondary);
    font-size: 0.9em;
  }
  .hw-error {
    margin: 0;
    color: var(--danger, #b91c1c);
  }
  .hw-footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .hw-learn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 0.9em;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .hw-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-left: auto;
  }
  .hw-actions button {
    min-height: 38px;
    padding: 0 14px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-primary);
    cursor: pointer;
  }
  .hw-actions button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg-primary);
  }
  .hw-actions button.danger {
    border-color: var(--danger, #b91c1c);
    color: var(--danger, #b91c1c);
  }
  .hw-actions button:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
