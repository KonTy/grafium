<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { recognizeHandwriting } from "../lib/api";
  import { aiGetConfig } from "../lib/knowledge";
  import { closeHandwriting, handwritingState } from "../lib/handwriting.svelte";
  import { describeError, showToast } from "../lib/toast.svelte";

  let text = $state("");
  let phase = $state<"reading" | "review" | "failed">("reading");
  let progress = $state({ done: 0, total: 0 });
  let message = $state("");
  let area: HTMLTextAreaElement | undefined = $state();
  let run = 0;

  async function modelsDir(): Promise<string | undefined> {
    try {
      return (await aiGetConfig()).local?.models_dir || undefined;
    } catch {
      return undefined;
    }
  }

  const request = $derived(handwritingState.request);

  $effect(() => {
    const current = request;
    if (!current) return;
    const id = ++run;
    text = "";
    phase = "reading";
    progress = { done: 0, total: 0 };
    let unlisten: (() => void) | undefined;
    void (async () => {
      unlisten = await listen<{ done: number; total: number }>("handwriting-progress", ({ payload }) => {
        if (id === run) progress = payload;
      });
      try {
        const result = await recognizeHandwriting(current.path, await modelsDir());
        if (id !== run) return;
        if (/^[\d\W_]{0,2}$/.test(result.text.trim())) {
          message = "Could not read this handwriting. Try writing larger, with more space between lines, then convert again.";
          phase = "failed";
          return;
        }
        text = result.text;
        phase = "review";
        queueMicrotask(() => area?.focus());
      } catch (e) {
        if (id !== run) return;
        message = describeError(e);
        phase = "failed";
      }
    })();
    return () => {
      unlisten?.();
    };
  });

  function cancel() {
    run++;
    closeHandwriting();
  }

  async function accept() {
    const current = request;
    if (!current) return;
    const body = text.trim();
    run++;
    closeHandwriting();
    if (!body) {
      showToast("No text was recognized in the drawing.");
      return;
    }
    try {
      await current.onAccept(body);
    } catch (e) {
      showToast(`Could not insert the text: ${describeError(e)}`);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && phase === "review") {
      event.preventDefault();
      void accept();
    }
  }
</script>

{#if request}
  <div class="hw-backdrop" role="presentation">
    <div class="hw-dialog" role="dialog" aria-modal="true" aria-labelledby="hw-title" tabindex="-1" onkeydown={onKeydown}>
      <h2 id="hw-title">Handwriting to text</h2>
      {#if phase === "reading"}
        <p class="hw-status" role="status">
          Reading your handwriting{progress.total ? ` — ${progress.done} of ${progress.total}` : "…"}
        </p>
        <progress max={progress.total || 1} value={progress.done}></progress>
        <p class="hw-hint">This runs on this device and can take a while on a tablet.</p>
      {:else if phase === "failed"}
        <p class="hw-error" role="alert">{message}</p>
      {:else}
        <p class="hw-hint">Fix any mistakes, then insert it below the drawing.</p>
        <textarea bind:this={area} bind:value={text} rows="10" aria-label="Recognized text"></textarea>
      {/if}
      <div class="hw-actions">
        <button type="button" onclick={cancel}>{phase === "review" ? "Cancel" : "Close"}</button>
        {#if phase === "review"}
          <button type="button" class="primary" onclick={accept} disabled={!text.trim()}>Insert text</button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .hw-backdrop {
    position: fixed;
    inset: 0;
    z-index: 3100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgb(0 0 0 / 45%);
  }
  .hw-dialog {
    width: min(640px, 94vw);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface-overlay);
    color: var(--text-primary);
  }
  h2 {
    margin: 0;
    font-size: 1.1em;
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
  .hw-hint {
    margin: 0;
    color: var(--text-secondary);
    font-size: 0.9em;
  }
  .hw-error {
    margin: 0;
    color: var(--danger, #b91c1c);
  }
  .hw-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .hw-actions button {
    min-height: 40px;
    padding: 0 16px;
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
  .hw-actions button:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
