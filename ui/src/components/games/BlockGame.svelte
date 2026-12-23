<script lang="ts">
  import { BLOCK_SHAPES, blocksOver, boardFill, canPlace, newBlocks, placeBlock, placementCells, rescueBlocks, shapeBounds, snapBlockAnchor } from "../../lib/blockBloom";
  import { playBlockPickup, playBlockPlace, playLineClear, playRunComplete } from "../../lib/gameAudio";
  import { press } from "../../lib/pressAction";
  import { nextLevel, rememberLevel, startingLevel } from "../../lib/adventure";
  import type { GameProps } from "../../lib/gameRegistry";
  import GameModePicker from "./GameModePicker.svelte";
  let { records, onScore }: GameProps = $props();
  let adventure = $state(true);
  let started = $state(false), finished = $state(false);
  let level = $state(1);
  let trayStreak = 0, trayCleared = false;
  let game = $state(newBlocks());
  let selected = $state<number | null>(0);
  let cursor = $state<number | null>(null);
  let cleared = $state<number[]>([]);
  let message = $state("Pick up a piece and drag it onto the board, or tap to place.");
  let burst = $state(0);
  let confirmRestart = $state(false);
  let runBest = $state(0);
  const recordId = $derived(adventure ? "blocks-adventure" : "blocks");
  const best = $derived(started ? runBest : records[recordId] ?? 0);
  let boardElement: HTMLDivElement | undefined = $state();
  let root: HTMLDivElement | undefined = $state();

  interface BoardMetrics { left: number; top: number; stride: number; cellSize: number; gap: number }
  interface DragState {
    id: number;
    slot: number;
    startX: number;
    startY: number;
    x: number;
    y: number;
    liftY: number;
    active: boolean;
  }
  let drag = $state<DragState | null>(null);
  // Measured once per drag: reading layout on every pointer move forces a reflow.
  let metrics = $state<BoardMetrics | null>(null);
  let suppressClick = false;
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  const over = $derived(finished || (!adventure && blocksOver(game)));
  const piece = $derived(selected !== null ? game.tray[selected] : null);
  const dragPiece = $derived(drag?.active ? game.tray[drag.slot] : null);
  const preview = $derived(piece && cursor !== null ? placementCells(piece, cursor) : []);
  const valid = $derived(piece && cursor !== null ? canPlace(game.board, piece, cursor) : false);
  $effect(() => () => { if (clearTimer) clearTimeout(clearTimer); });

  function measureBoardMetrics(): BoardMetrics | null {
    if (!boardElement) return null;
    const rect = boardElement.getBoundingClientRect();
    const style = getComputedStyle(boardElement);
    const padLeft = parseFloat(style.paddingLeft) || 8;
    const padTop = parseFloat(style.paddingTop) || 8;
    const gap = parseFloat(style.columnGap) || 4;
    const innerWidth = rect.width - padLeft * 2;
    const cellSize = (innerWidth - gap * 7) / 8;
    return {
      left: rect.left + padLeft,
      top: rect.top + padTop,
      stride: cellSize + gap,
      cellSize,
      gap,
    };
  }

  function computeSnappedAnchor(d: DragState): number | null {
    const p = game.tray[d.slot];
    if (!p) return null;
    const m = metrics;
    if (!m || m.stride <= 0) return null;
    const { rows, cols } = shapeBounds(p.shape);
    const pieceW = cols * m.cellSize + Math.max(0, cols - 1) * m.gap;
    const pieceH = rows * m.cellSize + Math.max(0, rows - 1) * m.gap;
    const centerX = d.x;
    const centerY = d.y - d.liftY;
    const topLeftX = centerX - pieceW / 2;
    const topLeftY = centerY - pieceH / 2;
    const exactCol = (topLeftX - m.left) / m.stride;
    const exactRow = (topLeftY - m.top) / m.stride;
    return snapBlockAnchor(game.board, p, exactRow, exactCol);
  }

  function adapt(success: boolean) {
    trayStreak = success ? trayStreak + 1 : 0;
    level = nextLevel("blocks", level, success, trayStreak);
    rememberLevel("blocks", level);
  }
  /** Judges each finished tray: clearing lines is a success, filling up without any is not. */
  function judgeTray(lines: number, trayDone: boolean) {
    trayCleared ||= lines > 0;
    if (!trayDone) return;
    if (trayCleared) adapt(true);
    else if (boardFill(game.board) >= 0.5) adapt(false);
    trayCleared = false;
  }
  function place(anchor: number, slot = selected) {
    if (slot === null || over) return;
    const move = placeBlock(game, slot, anchor, Math.random, adventure ? level : undefined);
    if (!move) { message = "That piece does not fit there. Try an empty space."; return; }
    const points = adventure ? Math.round(move.points * (1 + (level - 1) * 0.1)) : move.points;
    game = { ...move.state, score: game.score + points }; cleared = move.cleared; burst += 1;
    if (move.lines > 0) {
      playLineClear(move.lines, game.combo);
    } else {
      playBlockPlace();
    }
    if (clearTimer) clearTimeout(clearTimer);
    clearTimer = setTimeout(() => { cleared = []; }, 550);
    selected = game.tray.findIndex(p => p !== null);
    cursor = null;
    message = move.lines ? `${move.lines} line${move.lines === 1 ? "" : "s"} cleared! +${points}${game.combo > 1 ? ` · Combo ×${game.combo}` : ""}` : `+${points} · Keep making room.`;
    onScore(game.score, recordId);
    if (adventure) {
      judgeTray(move.lines, game.tray.every(Boolean));
      if (blocksOver(game)) {
        adapt(false);
        trayCleared = false;
        game = rescueBlocks(game, level);
        selected = 0;
        message = "Out of room — three rows cleared and easier pieces dealt. Keep going!";
      }
    } else if (blocksOver(game)) {
      message = "No remaining piece fits. Game over.";
      playRunComplete(game.score > best, game.score >= 50);
    }
  }
  function start() {
    runBest = records[recordId] ?? 0;
    level = adventure ? startingLevel("blocks") : 1;
    trayStreak = 0; trayCleared = false; started = true; finished = false;
    game = newBlocks(Math.random, adventure ? level : undefined); selected = 0; cursor = null; cleared = []; drag = null;
    message = "Fresh board. Make some space!"; confirmRestart = false;
  }
  function finish() {
    finished = true; drag = null; cursor = null; message = "Run finished.";
    playRunComplete(game.score > best, game.score >= 50);
  }
  function pointerDown(event: PointerEvent, slot: number) {
    if (drag || event.button !== 0 || !game.tray[slot] || over) return;
    selected = slot;
    suppressClick = false;
    playBlockPickup();
    metrics = measureBoardMetrics();
    const cellSize = metrics?.cellSize ?? 44;
    // Lift the floating piece above a finger on touch so the user can see the
    // exact cells underneath while dragging (Block Blast feel).
    const liftY = event.pointerType === "touch"
      ? Math.max(72, cellSize * 1.75)
      : event.pointerType === "pen"
        ? Math.max(20, cellSize * 0.45)
        : 0;
    drag = {
      id: event.pointerId,
      slot,
      startX: event.clientX,
      startY: event.clientY,
      x: event.clientX,
      y: event.clientY,
      liftY,
      active: event.pointerType === "touch",
    };
    if (drag.active) {
      cursor = computeSnappedAnchor(drag);
    }
    (event.currentTarget as HTMLButtonElement).setPointerCapture?.(event.pointerId);
  }
  function pointerMove(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.id) return;
    const moved = Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) > 4;
    const next: DragState = {
      ...drag,
      x: event.clientX,
      y: event.clientY,
      active: drag.active || moved,
    };
    drag = next;
    if (next.active) {
      cursor = computeSnappedAnchor(next);
    }
  }
  function pointerUp(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.id) return;
    const current: DragState = { ...drag, x: event.clientX, y: event.clientY };
    const wasDragging = current.active;
    const anchor = wasDragging ? computeSnappedAnchor(current) : null;
    drag = null;
    if (wasDragging && anchor !== null) {
      place(anchor, current.slot);
    } else if (wasDragging) {
      cursor = null;
    }
    suppressClick = wasDragging;
  }
  function remeasure() {
    if (drag) metrics = measureBoardMetrics();
  }
  function cancelDrag() {
    if (!drag) return;
    drag = null;
    cursor = null;
  }
  function keydown(event: KeyboardEvent) {
    if (!(event.target instanceof Node) || !root?.contains(event.target)) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.key === "F1") return;
    if (/^[123]$/.test(event.key)) {
      const slot = Number(event.key) - 1;
      if (!drag && game.tray[slot]) selected = slot;
      event.preventDefault(); return;
    }
    if (event.key === "Escape") { selected = null; cursor = null; drag = null; event.preventDefault(); return; }
    const directions: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -8, ArrowDown: 8 };
    if (event.key in directions) {
      const index = Number((event.target as HTMLElement).dataset.cellIndex ?? cursor ?? 0);
      const next = Math.max(0, Math.min(63, index + directions[event.key]));
      cursor = next;
      boardElement?.querySelector<HTMLButtonElement>(`[data-cell-index="${next}"]`)?.focus();
      event.preventDefault(); event.stopPropagation();
    }
  }
</script>

<svelte:window onresize={remeasure} onscrollcapture={remeasure} onpointermove={pointerMove} onpointerup={pointerUp} onpointercancel={cancelDrag} />
<svelte:document onkeydown={keydown} />

<div class="arcade-panel blocks-panel">
  <div class="game-heading"><div><p class="eyebrow">ONE PIECE AT A TIME</p><h2>Block Bloom</h2></div><div class="best-badge">Previous best <strong>{best}</strong></div></div>
  {#if !started}
    <div class="game-intro">
      <div class="hero-symbol" aria-hidden="true">▦</div><h3>Make some space.</h3>
      <GameModePicker bind:adventure />
      <p>{adventure ? "Pieces get trickier as you clear lines and easier when the board fills up. A full board never ends the run." : "Place every piece you can. The run ends when nothing fits."}</p>
      <button class="arcade-button primary" onclick={start}>{adventure ? "Start Adventure" : "Start classic"}</button>
    </div>
  {:else}
  <div class="game-stats"><div><span>Score</span><strong>{game.score}</strong></div><div><span>Clear streak</span><strong>×{game.combo}</strong></div>{#if adventure}<div><span>Level</span><strong>{level.toFixed(1)}</strong></div>{:else}<div><span>Best this visit</span><strong>{Math.max(best, game.score)}</strong></div>{/if}</div>
  <div class="block-play-area" bind:this={root} role="group" aria-label="Block puzzle controls">
    <div class="block-board" bind:this={boardElement} role="group" aria-label="8 by 8 board">
      {#each game.board as color, i}
        <button data-cell-index={i} class="block-cell" class:filled={color > 0} class:ghost={preview.includes(i)} class:valid={valid} class:invalid={!valid && preview.includes(i)}
          style={`--tile:var(--piece-${color || piece?.color || 1})`} tabindex={i === (cursor ?? 0) ? 0 : -1}
          aria-label={`Row ${Math.floor(i / 8) + 1}, column ${i % 8 + 1}, ${color ? "occupied" : "empty"}`}
          disabled={over} use:press={() => place(i)} onpointerenter={() => { if (!drag) cursor = i; }}
          onpointerleave={() => { if (!drag) cursor = null; }} onfocus={() => { cursor = i; }}>
          {#if color}<span aria-hidden="true"></span>{/if}
        </button>
      {/each}
      <div class="clear-layer" aria-hidden="true">{#key burst}{#each Array.from({ length: 64 }, (_, i) => i) as i}<span class:clearing={cleared.includes(i)}></span>{/each}{/key}</div>
    </div>
    <p class="game-feedback" role="status" aria-live="polite">{message}</p>
    {#if over}
      <div class="block-game-over"><h3>{game.score > best ? "New personal best!" : "Beautifully played."}</h3><p>Final score <strong>{game.score}</strong></p><button class="arcade-button primary" onclick={start}>Play again</button> <button class="arcade-button subtle" onclick={() => { started = false; }}>Change mode</button></div>
    {:else}
      <div class="piece-tray" role="group" aria-label="Choose a piece">
        {#each game.tray as trayPiece, slot}
          <button class="piece-slot" class:selected={selected === slot} class:picked-up={drag?.active && drag.slot === slot} disabled={!trayPiece}
            style={`--tile:var(--piece-${trayPiece?.color ?? 1})`}
            aria-label={`Piece ${slot + 1}: ${trayPiece ? BLOCK_SHAPES[trayPiece.shape].name : "used"}`}
            aria-pressed={selected === slot} onclick={() => { if (!suppressClick) selected = slot; suppressClick = false; }}
            onpointerdown={e => pointerDown(e, slot)}>
            <svg class="piece-mini" viewBox="0 0 5 5" aria-hidden="true">
              {#if trayPiece}
                {@const cells = BLOCK_SHAPES[trayPiece.shape].cells}
                {@const width = Math.max(...cells.map(([, c]) => c)) + 1}
                {@const height = Math.max(...cells.map(([r]) => r)) + 1}
                <g transform={`translate(${(5 - width) / 2}, ${(5 - height) / 2})`}>
                  {#each cells as [r, c]}
                    <rect x={c + .05} y={r + .05} width=".9" height=".9" rx=".12" fill="var(--tile)" />
                    <path d={`M${c + .16},${r + .18}h.68`} stroke="#ffffff66" stroke-width=".08" stroke-linecap="round" />
                  {/each}
                </g>
              {/if}
            </svg>
            <span class="piece-number">{slot + 1}</span>
          </button>
        {/each}
      </div>
      <p class="control-hint">Pick up and drag a piece onto the board — it snaps to the closest open spot. Tap or keys 1–3, arrows, Enter also work.</p>
      {#if confirmRestart}
        <div class="restart-confirm" role="group" aria-label="Restart confirmation"><span>Start over? This board will be lost; your high score stays.</span><button class="arcade-button" onclick={start}>Start over</button><button class="arcade-button subtle" onclick={() => { confirmRestart = false; }}>Keep playing</button></div>
      {:else}
        <button class="arcade-button subtle" onclick={() => { confirmRestart = true; }}>New board</button>
        {#if adventure}<button class="arcade-button subtle" onclick={finish}>Finish</button>{/if}
      {/if}
    {/if}
  </div>
  {/if}
</div>

{#if drag && drag.active && dragPiece}
  {@const bounds = shapeBounds(dragPiece.shape)}
  {@const cells = BLOCK_SHAPES[dragPiece.shape].cells}
  <div
    class="floating-piece"
    aria-hidden="true"
    style={`--tile:var(--piece-${dragPiece.color}); --cell:${metrics?.cellSize ?? 44}px; --gap:${metrics?.gap ?? 4}px; transform:translate3d(${drag.x}px, ${drag.y - drag.liftY}px, 0) translate(-50%, -50%) scale(1.04); grid-template-columns:repeat(${bounds.cols}, var(--cell)); grid-template-rows:repeat(${bounds.rows}, var(--cell));`}
  >
    {#each cells as [r, c]}
      <div class="floating-tile" style={`grid-row:${r + 1}; grid-column:${c + 1};`}><span></span></div>
    {/each}
  </div>
{/if}
