<script lang="ts">
  import {
    handwritingTrainingStats,
    saveHandwritingCalibration,
    type HandwritingTrainingStats,
  } from "../lib/api";
  import { closeHandwritingTraining, handwritingState } from "../lib/handwriting.svelte";
  import { acquireAndroidImmersiveWriting } from "../lib/ink.svelte";
  import { showToast } from "../lib/toast.svelte";

  const PROMPTS = [
    "The quick brown fox jumps over the lazy dog.",
    "Pack my box with five dozen liquor jugs.",
    "I don't know what AI is going to design next.",
    "Sphinx of black quartz, judge my vow!",
    "Numbers: 0123456789 and 42.5% of $1,980.",
    "Writing on a canvas feels strangely natural.",
    "Wait—isn't that because it's already working?",
    "My handwriting mixes cursive and print letters.",
    "Check email: alex.smith@example.org (today).",
    "She'd quietly fixed twelve quirky bugs before noon.",
    "July 14, 2026 — Meeting at 9:30 AM, Room 4B.",
    "Why did the wizard jump quickly over the fence?",
    "Notes, links, graphs, and offline search.",
    "How vexingly quick daft zebras jump!",
    "Please review items #1, #2, and #3 carefully.",
    "A real thing: sync over USB to Desktop.",
    "Bright vixens jump; dozy fowl quack.",
    "Can you read contractions like won't, can't, they're?",
    "Jived fox nymph grabs quick waltz.",
    "Everything stays private on your own device.",
  ];

  type StrokePoint = [number, number, number, number]; // x, y, t_ms, pressure
  type Stroke = { points: StrokePoint[]; width: number };

  let promptIndex = $state(0);
  let customMode = $state(false);
  let customText = $state("");
  let stats = $state<HandwritingTrainingStats | null>(null);
  let saving = $state(false);
  let hasInk = $state(false);
  let showHelp = $state(false);

  let canvas: HTMLCanvasElement | null = $state(null);
  let strokes: Stroke[] = [];
  let activeStroke: Stroke | null = null;
  let activePointer: number | null = null;
  let startTime = 0;

  let currentPrompt = $derived(customMode ? customText.trim() : PROMPTS[promptIndex]);

  $effect(() => {
    if (!handwritingState.trainingOpen) return;
    return acquireAndroidImmersiveWriting();
  });

  $effect(() => {
    if (!handwritingState.trainingOpen) return;
    handwritingTrainingStats()
      .then((s) => {
        stats = s;
        promptIndex = s.calibrationCount % PROMPTS.length;
      })
      .catch(() => {});
  });

  $effect(() => {
    if (!handwritingState.trainingOpen || !canvas) return;
    resetCanvas();
  });

  function resetCanvas() {
    if (!canvas) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(320, Math.round(rect.width || 640));
    const h = 180;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(0, 0, w, h);
    strokes = [];
    activeStroke = null;
    activePointer = null;
    hasInk = false;
  }

  function pointerCoords(e: PointerEvent): [number, number] {
    if (!canvas) return [0, 0];
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function strokeWidth(pressure: number): number {
    const p = pressure > 0 ? pressure : 0.5;
    return 1.8 + p * 2.4;
  }

  function onPointerDown(e: PointerEvent) {
    if (!canvas || activePointer !== null) return;
    if (e.pointerType === "touch" && strokes.length > 0) {
      // Allow pen cleanly without accidental palm touches once writing started.
    }
    e.preventDefault();
    canvas.setPointerCapture(e.pointerId);
    activePointer = e.pointerId;
    if (strokes.length === 0) startTime = e.timeStamp;
    const [x, y] = pointerCoords(e);
    const p = e.pressure || 0.5;
    const t = Math.round(e.timeStamp - startTime);
    activeStroke = { points: [[x, y, t, p]], width: strokeWidth(p) };
    strokes.push(activeStroke);
    hasInk = true;
  }

  function onPointerMove(e: PointerEvent) {
    if (!canvas || activePointer !== e.pointerId || !activeStroke) return;
    e.preventDefault();
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const events = e.getCoalescedEvents ? e.getCoalescedEvents() : [e];
    ctx.strokeStyle = "#111111";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    for (const ev of events) {
      const prev = activeStroke.points[activeStroke.points.length - 1];
      const [x, y] = pointerCoords(ev);
      const p = ev.pressure || 0.5;
      const t = Math.round(ev.timeStamp - startTime);
      ctx.lineWidth = strokeWidth(p);
      ctx.beginPath();
      ctx.moveTo(prev[0], prev[1]);
      ctx.lineTo(x, y);
      ctx.stroke();
      activeStroke.points.push([x, y, t, p]);
    }
  }

  function onPointerEnd(e: PointerEvent) {
    if (activePointer !== e.pointerId) return;
    activePointer = null;
    activeStroke = null;
  }

  async function saveAndNext() {
    if (!canvas || !hasInk || !currentPrompt || saving) return;
    saving = true;
    try {
      const dataUrl = canvas.toDataURL("image/png");
      const strokesJson = JSON.stringify(strokes);
      stats = await saveHandwritingCalibration(dataUrl, currentPrompt, strokesJson);
      if (!customMode) {
        promptIndex = (promptIndex + 1) % PROMPTS.length;
      } else {
        customText = "";
      }
      resetCanvas();
    } catch (e) {
      showToast(`Could not save sample: ${e}`, "error");
    } finally {
      saving = false;
    }
  }

  function skip() {
    promptIndex = (promptIndex + 1) % PROMPTS.length;
    resetCanvas();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") closeHandwritingTraining();
  }
</script>

{#if handwritingState.trainingOpen}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="hwt-backdrop"
    role="dialog"
    aria-modal="true"
    aria-label="Train handwriting on my writing"
    tabindex="-1"
    onkeydown={onKey}
  >
    <div class="hwt-dialog">
      <div class="hwt-head">
        <h3>Train on my writing</h3>
        <div class="hwt-head-right">
          {#if stats}
            <span class="hwt-pill">
              {stats.sampleCount} samples • {stats.learnedWords} learned words
            </span>
          {/if}
          <button
            type="button"
            class="hwt-help-btn"
            aria-label="How personal handwriting training works"
            onclick={() => (showHelp = !showHelp)}
          >?</button>
        </div>
      </div>

      {#if showHelp}
        <p class="hwt-help">
          Samples and raw strokes save in <code>knowledge/handwriting/</code> inside your graph.
          Word corrections apply immediately on this device. Sync your graph to Desktop over USB
          to fine-tune a personal TrOCR model (50+ lines recommended), then sync back to use it
          automatically on your tablet.
        </p>
      {/if}

      <div class="hwt-prompt-bar">
        {#if customMode}
          <input
            type="text"
            class="hwt-custom-input"
            bind:value={customText}
            placeholder="Type the sentence you want to write…"
          />
        {:else}
          <div class="hwt-prompt">
            <span class="hwt-idx">{promptIndex + 1}/{PROMPTS.length}</span>
            <span>{PROMPTS[promptIndex]}</span>
          </div>
        {/if}
        <button
          type="button"
          class="hwt-mode-btn"
          onclick={() => (customMode = !customMode)}
        >
          {customMode ? "Guided" : "Custom"}
        </button>
      </div>

      <div class="hwt-canvas-wrap">
        <canvas
          bind:this={canvas}
          class="hwt-canvas"
          onpointerdown={onPointerDown}
          onpointermove={onPointerMove}
          onpointerup={onPointerEnd}
          onpointercancel={onPointerEnd}
        ></canvas>
        <div class="hwt-baseline" aria-hidden="true"></div>
      </div>

      <div class="hwt-actions">
        <button type="button" onclick={resetCanvas} disabled={!hasInk || saving}>Clear</button>
        {#if !customMode}
          <button type="button" onclick={skip} disabled={saving}>Skip</button>
        {/if}
        <div class="hwt-spacer"></div>
        <button type="button" onclick={closeHandwritingTraining} disabled={saving}>Done</button>
        <button
          type="button"
          class="primary"
          onclick={saveAndNext}
          disabled={!hasInk || !currentPrompt || saving}
        >
          {saving ? "Saving…" : "Save & Next"}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .hwt-backdrop {
    position: fixed;
    inset: 0;
    z-index: 3200;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.5);
    padding: 16px;
  }
  .hwt-dialog {
    width: min(720px, 100%);
    background: var(--bg-primary);
    color: var(--text-primary);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .hwt-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .hwt-head-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font-size: 16px;
  }
  .hwt-pill {
    font-size: 12px;
    color: var(--text-secondary);
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 2px 10px;
  }
  .hwt-help-btn {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1px solid var(--border);
    background: var(--bg-secondary);
    color: var(--text-primary);
    cursor: pointer;
    font-weight: 600;
  }
  .hwt-help {
    margin: 0;
    padding: 8px 10px;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-secondary);
    background: var(--bg-secondary);
    border-radius: 6px;
  }
  .hwt-prompt-bar {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .hwt-prompt {
    flex: 1;
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 6px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    font-size: 16px;
    font-weight: 500;
  }
  .hwt-idx {
    font-size: 12px;
    color: var(--text-secondary);
    font-weight: 400;
  }
  .hwt-custom-input {
    flex: 1;
    padding: 10px 12px;
    font: inherit;
    font-size: 15px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-secondary);
    color: var(--text-primary);
  }
  .hwt-mode-btn {
    min-height: 40px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-secondary);
    color: var(--text-primary);
    cursor: pointer;
  }
  .hwt-canvas-wrap {
    position: relative;
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
    background: #ffffff;
  }
  .hwt-canvas {
    display: block;
    width: 100%;
    height: 180px;
    touch-action: none;
    cursor: crosshair;
  }
  .hwt-baseline {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 48px;
    border-bottom: 1px dashed rgba(0, 0, 0, 0.18);
    pointer-events: none;
  }
  .hwt-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .hwt-spacer {
    flex: 1;
  }
  .hwt-actions button {
    min-height: 40px;
    padding: 0 14px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-secondary);
    color: var(--text-primary);
    cursor: pointer;
  }
  .hwt-actions button.primary {
    background: var(--accent);
    color: #fff;
    border-color: var(--accent);
  }
  .hwt-actions button:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
