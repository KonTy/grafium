<script lang="ts">
  import { onMount, tick } from "svelte";
  import { getPage, readAssetDataUrl, saveClipboardImage } from "../lib/api";
  import {
    acquireAndroidImmersiveWriting,
    closeInk,
    inkContentHeight,
    inkState,
    insertInkImage,
    insertInkText,
    type InkRequest,
    strokeWidthAt,
    type InkStroke,
    type InkTool,
  } from "../lib/ink.svelte";
  import { assetBaseDirFor, cleanAssetPath } from "../lib/markdown";
  import { convertHandwriting, handwritingState, openHandwritingTraining } from "../lib/handwriting.svelte";
  import { describeError, showToast } from "../lib/toast.svelte";

  const COLORS = ["#1a1a1a", "#1d4ed8", "#b91c1c", "#15803d"];
  // Strokes keep their paper-ink colours; a dark theme shows lighter twins so ink stays visible.
  const DARK_INK: Record<string, string> = {
    "#1a1a1a": "#f2f2f2",
    "#1d4ed8": "#6ea8ff",
    "#b91c1c": "#ff6b6b",
    "#15803d": "#4ade80",
  };
  const WIDTHS = [2, 4, 8];
  const WIDTH_KEY = "grafium.ink.width";
  const GUIDE_KEY = "grafium.ink.guide";
  const GUIDES = [
    { id: "wide", label: "Lined" },
    { id: "grid", label: "Grid (math)" },
    { id: "dots", label: "Dots" },
    { id: "none", label: "No guide" },
  ];
  const GUIDE_CONTRAST_KEY = "grafium.ink.guideContrast";
  const GUIDE_MIN = 0.06;
  const GUIDE_MAX = 0.86;
  const GUIDE_STEP = 0.08;
  const GUIDE_DEFAULT = 0.46;
  function loadWidth(): number {
    try {
      const raw = Number(localStorage.getItem(WIDTH_KEY));
      if (WIDTHS.includes(raw)) return raw;
    } catch {}
    return WIDTHS[0];
  }
  function loadGuide(): string {
    try {
      const raw = localStorage.getItem(GUIDE_KEY);
      if (raw === "lines") return "wide";
      if (raw && GUIDES.some((g) => g.id === raw)) return raw;
    } catch {}
    return "wide";
  }
  function loadGuideContrast(): number {
    try {
      const raw = Number(localStorage.getItem(GUIDE_CONTRAST_KEY));
      if (Number.isFinite(raw) && raw >= GUIDE_MIN && raw <= GUIDE_MAX) return raw;
    } catch {}
    return GUIDE_DEFAULT;
  }
  let guide = $state(loadGuide());
  let guideContrast = $state(loadGuideContrast());
  function setWidth(w: number) {
    width = w;
    try {
      localStorage.setItem(WIDTH_KEY, String(w));
    } catch {}
  }
  function stepGuideContrast(delta: number) {
    const next = Math.round(Math.min(GUIDE_MAX, Math.max(GUIDE_MIN, guideContrast + delta)) * 100) / 100;
    guideContrast = next;
    try {
      localStorage.setItem(GUIDE_CONTRAST_KEY, String(next));
    } catch {}
  }
  $effect(() => {
    try {
      localStorage.setItem(GUIDE_KEY, guide);
    } catch {}
  });
  const guideStyle = $derived.by(() => {
    const a = guideContrast.toFixed(2);
    const c = dark ? `rgba(115,180,255,${a})` : `rgba(75,150,245,${a})`;
    const line = (n: number) => `linear-gradient(to bottom, transparent ${n - 1}px, ${c} ${n - 1}px) 0 0/100% ${n}px`;
    if (guide === "wide") return `background:${line(48)}`;
    if (guide === "grid") return `background:${line(28)},${line(28).replace("to bottom", "to right").replace("100% 28px", "28px 100%")}`;
    if (guide === "dots") return `background:radial-gradient(circle, ${c} 1.5px, transparent 2px) 0 0/28px 28px`;
    return "";
  });
  const PAGE_STEP = 900;

  let scroller: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let tool = $state<InkTool | "hand">("pen");
  let color = $state(COLORS[0]);
  let width = $state(loadWidth());
  let penOnly = $state(false);
  let pressure = $state(true);
  let cssWidth = $state(900);
  let cssHeight = $state(PAGE_STEP);
  let saving = $state(false);
  let strokes = $state.raw<InkStroke[]>([]);
  let redo = $state.raw<InkStroke[]>([]);
  let live: InkStroke | null = null;
  let livePointer: number | null = null;
  let dpr = 1;
  let context: CanvasRenderingContext2D | null = null;
  let contextOwner: HTMLCanvasElement | null = null;
  let liveRect: DOMRect | null = null;
  let dark = $state(false);
  let paper = $state("#ffffff");
  let backdrop: HTMLImageElement | null = null;
  // Saving before the original is on the canvas would replace it with only the new strokes.
  let backdropPending = $state(false);

  const request = $derived(inkState.request);
  const hasInk = $derived(strokes.some((s) => s.tool === "pen"));
  const canSave = $derived(!backdropPending && (request?.edit ? strokes.length > 0 : hasInk));

  function ctx() {
    if (!canvas) return null;
    // desynchronized paints straight to the screen, skipping a compositor frame of ink lag.
    // The canvas element is recreated each time the overlay opens, so the cached context must follow it.
    if (contextOwner !== canvas) {
      contextOwner = canvas;
      context = canvas.getContext("2d", { alpha: false, desynchronized: true });
    }
    return context;
  }

  function sizeCanvas() {
    if (!canvas || !scroller) return;
    dpr = Math.min(1.5, window.devicePixelRatio || 1);
    // Strokes keep their coordinates, so a page with ink keeps its width when the tablet rotates.
    if (!live && strokes.length === 0 && redo.length === 0) cssWidth = Math.max(320, scroller.clientWidth - 24);
    canvas.width = Math.floor(cssWidth * dpr);
    canvas.height = Math.floor(cssHeight * dpr);
    redrawAll();
  }

  /** Reads the theme background so the page follows it; dark themes get light ink. */
  function readTheme() {
    const probe = document.createElement("div");
    probe.style.cssText = "position:fixed;visibility:hidden;background:var(--bg-primary)";
    document.body.append(probe);
    const rgb = getComputedStyle(probe).backgroundColor.match(/[\d.]+/g)?.slice(0, 3).map(Number);
    probe.remove();
    if (!rgb || rgb.length < 3) return;
    paper = `rgb(${rgb[0]}, ${rgb[1]}, ${rgb[2]})`;
    dark = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255 < 0.5;
  }

  function inkColor(stroke: InkStroke, themed: boolean): string {
    if (stroke.tool === "eraser") return themed ? paper : "#ffffff";
    return themed && dark ? (DARK_INK[stroke.color] ?? stroke.color) : stroke.color;
  }

  /** The drawing being edited, scaled to the canvas width. Dark themes invert it to match the live ink. */
  function paintBackdrop(target: CanvasRenderingContext2D, scale: number, themed: boolean) {
    if (!backdrop) return;
    const w = cssWidth * scale;
    const h = (backdrop.naturalHeight / backdrop.naturalWidth) * w;
    target.save();
    if (themed && dark) target.filter = "invert(1) hue-rotate(180deg)";
    target.drawImage(backdrop, 0, 0, w, h);
    target.restore();
  }

  function paint(target: CanvasRenderingContext2D, stroke: InkStroke, scale: number, themed = true) {
    const pts = stroke.points;
    if (pts.length === 0) return;
    target.save();
    target.lineCap = "round";
    target.lineJoin = "round";
    target.strokeStyle = inkColor(stroke, themed);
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
    c.fillStyle = paper;
    c.fillRect(0, 0, canvas.width, canvas.height);
    paintBackdrop(c, dpr, true);
    for (const stroke of strokes) paint(c, stroke, dpr);
  }

  function pointFrom(event: PointerEvent) {
    const rect = liveRect ?? canvas!.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top, pressure: pressure ? event.pressure : 0 };
  }

  function onPointerDown(event: PointerEvent) {
    if (event.pointerType === "pen") penOnly = true;
    if (tool === "hand" || livePointer !== null || backdropPending) return;
    if (penOnly && event.pointerType === "touch") return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.preventDefault();
    canvas!.setPointerCapture(event.pointerId);
    livePointer = event.pointerId;
    liveRect = canvas!.getBoundingClientRect();
    live = { tool: tool as InkTool, color, width, points: [pointFrom(event)] };
    const c = ctx();
    if (c) paint(c, live, dpr);
  }

  // Opt-in latency probe: delivery = time from the hardware timestamp to our handler,
  // work = time spent painting, gap = time between move events, batch = coalesced events.
  let lagStats = $state(false);
  let lagText = $state("");
  const lag = { delivery: [] as number[], work: [] as number[], gap: [] as number[], batch: [] as number[], last: 0, shown: 0 };

  function lagSample(event: PointerEvent, handlerStart: number, batch: number) {
    const now = performance.now();
    lag.delivery.push(handlerStart - event.timeStamp);
    lag.work.push(now - handlerStart);
    if (lag.last) lag.gap.push(handlerStart - lag.last);
    lag.batch.push(batch);
    lag.last = handlerStart;
    if (now - lag.shown < 1000 || lag.gap.length < 5) return;
    lag.shown = now;
    const avg = (a: number[]) => a.reduce((x, y) => x + y, 0) / a.length;
    const max = (a: number[]) => Math.max(...a);
    lagText = `deliver ${avg(lag.delivery).toFixed(1)}/${max(lag.delivery).toFixed(0)}ms  paint ${avg(lag.work).toFixed(1)}/${max(lag.work).toFixed(0)}ms  gap ${avg(lag.gap).toFixed(1)}/${max(lag.gap).toFixed(0)}ms  batch ${avg(lag.batch).toFixed(1)}  ${event.pointerType} dpr ${dpr}`;
    console.info("[ink-lag]", lagText);
    lag.delivery = []; lag.work = []; lag.gap = []; lag.batch = [];
  }

  function onPointerMove(event: PointerEvent) {
    if (!live || event.pointerId !== livePointer) return;
    event.preventDefault();
    const handlerStart = lagStats ? performance.now() : 0;
    const events = event.getCoalescedEvents?.() ?? [event];
    const c = ctx();
    if (!c) return;
    // One path per event batch instead of one stroke() per segment.
    const eraser = live.tool === "eraser";
    c.lineCap = "round";
    c.lineJoin = "round";
    c.strokeStyle = inkColor(live, true);
    let prev = live.points[live.points.length - 1];
    for (const e of events.length ? events : [event]) {
      const next = pointFrom(e);
      live.points.push(next);
      c.lineWidth = (eraser ? live.width * 4 : strokeWidthAt(live.width, (prev.pressure + next.pressure) / 2)) * dpr;
      c.beginPath();
      c.moveTo(prev.x * dpr, prev.y * dpr);
      c.lineTo(next.x * dpr, next.y * dpr);
      c.stroke();
      prev = next;
    }
    if (lagStats) lagSample(event, handlerStart, events.length);
  }

  function onPointerEnd(event: PointerEvent) {
    if (!live || event.pointerId !== livePointer) return;
    if (live.points.length > 0) {
      strokes = [...strokes, live];
      redo = [];
    }
    live = null;
    livePointer = null;
    liveRect = null;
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
    const backdropHeight = backdrop ? (backdrop.naturalHeight / backdrop.naturalWidth) * cssWidth : 0;
    const height = Math.max(inkContentHeight(strokes, cssHeight), Math.min(cssHeight, Math.ceil(backdropHeight)));
    const out = document.createElement("canvas");
    out.width = Math.floor(cssWidth * dpr);
    out.height = Math.floor(height * dpr);
    const c = out.getContext("2d")!;
    c.fillStyle = "#ffffff";
    c.fillRect(0, 0, out.width, out.height);
    paintBackdrop(c, dpr, false);
    for (const stroke of strokes) paint(c, stroke, dpr, false);
    const blob = await new Promise<Blob | null>((resolve) => out.toBlob(resolve, "image/png"));
    if (!blob) throw new Error("could not encode the drawing");
    return new Uint8Array(await blob.arrayBuffer());
  }

  async function graphPathFor(ref: string, pageId?: string): Promise<string> {
    const dir = pageId ? assetBaseDirFor((await getPage({ id: pageId })).file_path) : "";
    const rel = ref.replace(/^\/+/, "");
    if (rel.startsWith("../")) return cleanAssetPath(rel);
    return dir ? `${dir}/${rel.replace(/^\.\//, "")}` : rel;
  }

  async function insert(toText = false) {
    if (!request || !canSave || saving) return;
    saving = true;
    try {
      const path = await saveClipboardImage(await exportPng(), "image/png", request.pageId);
      const target = request;
      closeInk();
      await tick();
      if (target.edit) await target.edit.onSaved(path);
      else insertInkImage(target, path);
      if (toText) convertHandwriting({ path: await graphPathFor(path, target.pageId), onAccept: (text) => insertInkText(target, text, path) });
    } catch (error) {
      showToast(`Could not save the drawing: ${describeError(error)}`, "error");
    } finally {
      saving = false;
    }
  }

  function cancel() {
    if (canSave && !window.confirm(request?.edit ? "Discard your changes?" : "Discard this drawing?")) return;
    closeInk();
  }

  function onKeydown(event: KeyboardEvent) {
    if (!request || handwritingState.trainingOpen) return;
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
    if (!request) return;
    return acquireAndroidImmersiveWriting();
  });

  $effect(() => {
    if (request) {
      strokes = [];
      redo = [];
      cssHeight = PAGE_STEP;
      backdrop = null;
      live = null;
      livePointer = null;
      liveRect = null;
      readTheme();
      backdropPending = request.edit !== undefined;
      if (!request.edit) {
        void tick().then(sizeCanvas);
        return;
      }
      void loadBackdrop(request, request.edit.path);
    }
  });

  async function loadBackdrop(owner: InkRequest, path: string) {
    try {
      const image = new Image();
      image.src = await readAssetDataUrl(path);
      await image.decode();
      if (request !== owner) return;
      backdrop = image;
      await tick();
      const available = Math.max(320, (scroller?.clientWidth ?? 900) - 24);
      cssHeight = Math.max(PAGE_STEP, Math.ceil((image.naturalHeight / image.naturalWidth) * available) + PAGE_STEP / 2);
    } catch (error) {
      if (request !== owner) return;
      showToast(`Could not open the drawing: ${describeError(error)}`, "error");
      closeInk();
      return;
    }
    await tick();
    if (request !== owner) return;
    sizeCanvas();
    backdropPending = false;
  }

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
            style="background:{dark ? (DARK_INK[c] ?? c) : c}"
            aria-label="Ink color {c}"
            onclick={() => { color = c; tool = "pen"; }}
          ></button>
        {/each}
      </div>
      <div class="ink-group" role="group" aria-label="Thickness">
        {#each WIDTHS as w (w)}
          <button type="button" class:active={width === w} aria-label="Thickness {w}" onclick={() => setWidth(w)}>
            <span class="dot" style="width:{w + 2}px;height:{w + 2}px"></span>
          </button>
        {/each}
      </div>
      <div class="ink-group" role="group" aria-label="Writing guide">
        <select class="ink-guide" bind:value={guide} aria-label="Writing guide" title="Writing guide (not saved with the drawing)">
          {#each GUIDES as g (g.id)}<option value={g.id}>{g.label}</option>{/each}
        </select>
        {#if guide !== "none"}
          <button
            type="button"
            class="ink-guide-step"
            onclick={() => stepGuideContrast(-GUIDE_STEP)}
            disabled={guideContrast <= GUIDE_MIN + 0.001}
            aria-label="Decrease guide contrast"
            title="Dimmer guidelines"
          >−</button>
          <button
            type="button"
            class="ink-guide-step"
            onclick={() => stepGuideContrast(GUIDE_STEP)}
            disabled={guideContrast >= GUIDE_MAX - 0.001}
            aria-label="Increase guide contrast"
            title="Darker guidelines"
          >+</button>
        {/if}
      </div>
      <div class="ink-group">
        <button type="button" onclick={undo} disabled={strokes.length === 0}>Undo</button>
        <button type="button" onclick={redoStroke} disabled={redo.length === 0}>Redo</button>
        <button type="button" onclick={clearAll} disabled={strokes.length === 0}>Clear</button>
        <button type="button" onclick={addSpace}>More space</button>
      </div>
      <label class="ink-check" title="Stroke width follows how hard the pen presses">
        <input type="checkbox" bind:checked={pressure} /> Pressure
      </label>
      <label class="ink-check" title="Ignore touches from your palm once a pen is detected">
        <input type="checkbox" bind:checked={penOnly} /> Pen only
      </label>
      <label class="ink-check" title="Show pen latency numbers while drawing">
        <input type="checkbox" bind:checked={lagStats} /> Lag stats
      </label>
      <div class="ink-spacer"></div>
      <button type="button" onclick={openHandwritingTraining} disabled={saving} title="Write sample sentences so Grafium learns your handwriting">
        Train
      </button>
      <button type="button" onclick={cancel}>Cancel</button>
      <button type="button" onclick={() => insert(true)} disabled={!canSave || saving} title="Save the drawing and turn the handwriting into text">
        Turn to text
      </button>
      <button type="button" class="primary" onclick={() => insert()} disabled={!canSave || saving}>
        {saving ? "Saving…" : request.edit ? "Save" : "Insert"}
      </button>
    </div>
    {#if lagStats}<div class="ink-lag">{lagText || "Draw to measure (avg/max)"}</div>{/if}
    <div class="ink-scroller" bind:this={scroller}>
      <div class="ink-stage" style="width:{cssWidth}px;height:{cssHeight}px">
      <canvas
        bind:this={canvas}
        class:hand={tool === "hand"}
        style="width:{cssWidth}px;height:{cssHeight}px;background:{paper}"
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerEnd}
        onpointercancel={onPointerEnd}
      ></canvas>
      {#if guide !== "none"}<div class="ink-guide-layer" style={guideStyle}></div>{/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .ink-lag {
    position: absolute;
    left: 8px;
    bottom: 8px;
    z-index: 5;
    padding: 4px 8px;
    font: 12px monospace;
    background: rgba(0, 0, 0, 0.75);
    color: #fff;
    border-radius: 4px;
    pointer-events: none;
  }
  .ink-stage {
    position: relative;
  }
  .ink-guide-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .ink-guide {
    min-height: 40px;
    padding: 0 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-primary);
    color: var(--text-primary);
  }
  .ink-guide-step {
    min-width: 34px;
    padding: 0 8px;
    font-weight: 600;
  }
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
    box-shadow: 0 1px 6px rgb(0 0 0 / 25%);
    touch-action: none;
    cursor: crosshair;
  }
  canvas.hand {
    touch-action: auto;
    cursor: grab;
  }
</style>
