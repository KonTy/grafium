<script lang="ts">
  import { onMount, tick } from "svelte";
  import { saveClipboardImage } from "../lib/api";
  import {
    closeInk,
    inkContentHeight,
    inkState,
    insertInkImage,
    strokeWidthAt,
    type InkStroke,
    type InkTool,
  } from "../lib/ink.svelte";
  import { describeError, showToast } from "../lib/toast.svelte";

  const COLORS = ["#1a1a1a", "#1d4ed8", "#b91c1c", "#15803d"];
  const WIDTHS = [2, 4, 8];
  const PAGE_STEP = 900;

  let scroller: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let tool = $state<InkTool | "hand">("pen");
  let color = $state(COLORS[0]);
  let width = $state(WIDTHS[1]);
  let penOnly = $state(false);
  let cssWidth = $state(900);
  let cssHeight = $state(PAGE_STEP);
  let saving = $state(false);
  let strokes = $state<InkStroke[]>([]);
  let redo = $state<InkStroke[]>([]);
  let live: InkStroke | null = null;
  let livePointer: number | null = null;
  let dpr = 1;

  const request = $derived(inkState.request);
  const hasInk = $derived(strokes.some((s) => s.tool === "pen"));

  function ctx() {
    return canvas?.getContext("2d") ?? null;
  }

  function sizeCanvas() {
    if (!canvas || !scroller) return;
    dpr = Math.min(2, window.devicePixelRatio || 1);
    cssWidth = Math.max(320, scroller.clientWidth - 24);
    canvas.width = Math.floor(cssWidth * dpr);
    canvas.height = Math.floor(cssHeight * dpr);
    redrawAll();
  }

  function paint(target: CanvasRenderingContext2D, stroke: InkStroke, scale: number) {
    const pts = stroke.points;
    if (pts.length === 0) return;
    target.save();
    target.lineCap = "round";
    target.lineJoin = "round";
    target.strokeStyle = stroke.tool === "eraser" ? "#ffffff" : stroke.color;
    target.fillStyle = target.strokeStyle;
    if (pts.length === 1) {
      const r = (stroke.tool === "eraser" ? stroke.width * 4 : strokeWidthAt(stroke.width, pts[0].pressure)) / 2;
      target.beginPath();
      target.arc(pts[0].x * scale, pts[0].y * scale, r * scale, 0, Math.PI * 2);
      target.fill();
    } else {
      for (let i = 1; i < pts.length; i++) {
        const a = pts[i - 1];
        const b = pts[i];
        const w = stroke.tool === "eraser" ? stroke.width * 4 : strokeWidthAt(stroke.width, (a.pressure + b.pressure) / 2);
        target.lineWidth = w * scale;
        target.beginPath();
        target.moveTo(a.x * scale, a.y * scale);
        target.quadraticCurveTo(a.x * scale, a.y * scale, ((a.x + b.x) / 2) * scale, ((a.y + b.y) / 2) * scale);
        target.lineTo(b.x * scale, b.y * scale);
        target.stroke();
      }
    }
    target.restore();
  }

  function redrawAll() {
    const c = ctx();
    if (!c || !canvas) return;
    c.fillStyle = "#ffffff";
    c.fillRect(0, 0, canvas.width, canvas.height);
    for (const stroke of strokes) paint(c, stroke, dpr);
  }

  function pointFrom(event: PointerEvent) {
    const rect = canvas!.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top, pressure: event.pressure };
  }

  function onPointerDown(event: PointerEvent) {
    if (event.pointerType === "pen") penOnly = true;
    if (tool === "hand" || livePointer !== null) return;
    if (penOnly && event.pointerType === "touch") return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.preventDefault();
    canvas!.setPointerCapture(event.pointerId);
    livePointer = event.pointerId;
    live = { tool: tool as InkTool, color, width, points: [pointFrom(event)] };
    const c = ctx();
    if (c) paint(c, live, dpr);
  }

  function onPointerMove(event: PointerEvent) {
    if (!live || event.pointerId !== livePointer) return;
    event.preventDefault();
    const events = event.getCoalescedEvents?.() ?? [event];
    const c = ctx();
    for (const e of events.length ? events : [event]) {
      const prev = live.points[live.points.length - 1];
      const next = pointFrom(e);
      live.points.push(next);
      if (c) paint(c, { ...live, points: [prev, next] }, dpr);
    }
  }

  function onPointerEnd(event: PointerEvent) {
    if (!live || event.pointerId !== livePointer) return;
    if (live.points.length > 0) {
      strokes = [...strokes, live];
      redo = [];
    }
    live = null;
    livePointer = null;
  }

  function undo() {
    if (strokes.length === 0) return;
    redo = [...redo, strokes[strokes.length - 1]];
    strokes = strokes.slice(0, -1);
    redrawAll();
  }

  function redoStroke() {
    if (redo.length === 0) return;
    strokes = [...strokes, redo[redo.length - 1]];
    redo = redo.slice(0, -1);
    redrawAll();
  }

  function clearAll() {
    if (strokes.length === 0) return;
    if (!window.confirm("Clear everything you have drawn?")) return;
    strokes = [];
    redo = [];
    redrawAll();
  }

  async function addSpace() {
    cssHeight += PAGE_STEP;
    await tick();
    sizeCanvas();
    scroller?.scrollTo({ top: scroller.scrollTop + PAGE_STEP / 2, behavior: "smooth" });
  }

  async function exportPng(): Promise<Uint8Array> {
    const height = inkContentHeight(strokes, cssHeight);
    const out = document.createElement("canvas");
    out.width = Math.floor(cssWidth * dpr);
    out.height = Math.floor(height * dpr);
    const c = out.getContext("2d")!;
    c.fillStyle = "#ffffff";
    c.fillRect(0, 0, out.width, out.height);
    for (const stroke of strokes) paint(c, stroke, dpr);
    const blob = await new Promise<Blob | null>((resolve) => out.toBlob(resolve, "image/png"));
    if (!blob) throw new Error("could not encode the drawing");
    return new Uint8Array(await blob.arrayBuffer());
  }

  async function insert() {
    if (!request || !hasInk || saving) return;
    saving = true;
    try {
      const path = await saveClipboardImage(await exportPng(), "image/png", request.pageId);
      const target = request;
      closeInk();
      await tick();
      insertInkImage(target, path);
    } catch (error) {
      showToast(`Could not save the drawing: ${describeError(error)}`, "error");
    } finally {
      saving = false;
    }
  }

  function cancel() {
    if (hasInk && !window.confirm("Discard this drawing?")) return;
    closeInk();
  }

  function onKeydown(event: KeyboardEvent) {
    if (!request) return;
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z") {
      event.preventDefault();
      if (event.shiftKey) redoStroke();
      else undo();
    }
  }

  $effect(() => {
    if (request) {
      strokes = [];
      redo = [];
      cssHeight = PAGE_STEP;
      void tick().then(sizeCanvas);
    }
  });

  onMount(() => {
    window.addEventListener("keydown", onKeydown, true);
    const onResize = () => request && sizeCanvas();
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("keydown", onKeydown, true);
      window.removeEventListener("resize", onResize);
    };
  });
</script>

{#if request}
  <div class="ink-overlay" role="dialog" aria-modal="true" aria-label="Write by hand">
    <div class="ink-toolbar">
      <div class="ink-group" role="group" aria-label="Tool">
        <button type="button" class:active={tool === "pen"} aria-pressed={tool === "pen"} onclick={() => (tool = "pen")}>Pen</button>
        <button type="button" class:active={tool === "eraser"} aria-pressed={tool === "eraser"} onclick={() => (tool = "eraser")}>Eraser</button>
        <button
          type="button"
          class:active={tool === "hand"}
          aria-pressed={tool === "hand"}
          title="Scroll with a finger instead of drawing"
          onclick={() => (tool = "hand")}
        >Scroll</button>
      </div>
      <div class="ink-group" role="group" aria-label="Color">
        {#each COLORS as c (c)}
          <button
            type="button"
            class="swatch"
            class:active={color === c && tool === "pen"}
            style="background:{c}"
            aria-label="Ink color {c}"
            onclick={() => { color = c; tool = "pen"; }}
          ></button>
        {/each}
      </div>
      <div class="ink-group" role="group" aria-label="Thickness">
        {#each WIDTHS as w (w)}
          <button type="button" class:active={width === w} aria-label="Thickness {w}" onclick={() => (width = w)}>
            <span class="dot" style="width:{w + 2}px;height:{w + 2}px"></span>
          </button>
        {/each}
      </div>
      <div class="ink-group">
        <button type="button" onclick={undo} disabled={strokes.length === 0}>Undo</button>
        <button type="button" onclick={redoStroke} disabled={redo.length === 0}>Redo</button>
        <button type="button" onclick={clearAll} disabled={strokes.length === 0}>Clear</button>
        <button type="button" onclick={addSpace}>More space</button>
      </div>
      <label class="ink-check" title="Ignore touches from your palm once a pen is detected">
        <input type="checkbox" bind:checked={penOnly} /> Pen only
      </label>
      <div class="ink-spacer"></div>
      <button type="button" onclick={cancel}>Cancel</button>
      <button type="button" class="primary" onclick={insert} disabled={!hasInk || saving}>
        {saving ? "Saving…" : "Insert"}
      </button>
    </div>
    <div class="ink-scroller" bind:this={scroller}>
      <canvas
        bind:this={canvas}
        class:hand={tool === "hand"}
        style="width:{cssWidth}px;height:{cssHeight}px"
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerEnd}
        onpointercancel={onPointerEnd}
      ></canvas>
    </div>
  </div>
{/if}

<style>
  .ink-overlay {
    position: fixed;
    inset: 0;
    z-index: 3000;
    display: flex;
    flex-direction: column;
    background: var(--bg-primary);
  }
  .ink-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-overlay);
    color: var(--text-primary);
  }
  .ink-group {
    display: flex;
    gap: 4px;
  }
  .ink-spacer {
    flex: 1;
  }
  .ink-toolbar button {
    min-height: 40px;
    min-width: 40px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-primary);
    cursor: pointer;
  }
  .ink-toolbar button:hover:not(:disabled) {
    background: var(--bg-hover);
  }
  .ink-toolbar button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .ink-toolbar button.active {
    outline: 2px solid var(--accent);
  }
  .ink-toolbar button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg-primary);
  }
  .swatch {
    width: 40px;
    padding: 0;
  }
  .dot {
    display: inline-block;
    border-radius: 50%;
    background: var(--text-primary);
  }
  .ink-check {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
    font-size: 0.9em;
  }
  .ink-scroller {
    flex: 1;
    overflow: auto;
    background: var(--bg-secondary, var(--bg-primary));
    padding: 12px;
  }
  canvas {
    display: block;
    margin: 0 auto;
    background: #fff;
    box-shadow: 0 1px 6px rgb(0 0 0 / 25%);
    touch-action: none;
    cursor: crosshair;
  }
  canvas.hand {
    touch-action: auto;
    cursor: grab;
  }
</style>
