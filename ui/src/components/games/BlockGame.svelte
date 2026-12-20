<script lang="ts">
  import { BLOCK_SHAPES, blocksOver, canPlace, newBlocks, placeBlock, placementCells } from "../../lib/games";
  let { previousBest, onScore }: { previousBest: number; onScore: (score: number) => void } = $props();
  let game = $state(newBlocks());
  let selected = $state<number | null>(0);
  let cursor = $state<number | null>(null);
  let cleared = $state<number[]>([]);
  let message = $state("Select a piece, then tap where its top-left corner should go.");
  let burst = $state(0);
  let confirmRestart = $state(false);
  let runBest = $state<number | null>(null);
  const best = $derived(runBest ?? previousBest);
  let boardElement: HTMLDivElement | undefined = $state();
  let root: HTMLDivElement | undefined;
  let dragStart: { x: number; y: number; id: number } | null = null;
  let dragging = false;
  let suppressClick = false;
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  const over = $derived(blocksOver(game));
  const piece = $derived(selected !== null ? game.tray[selected] : null);
  const preview = $derived(piece && cursor !== null ? placementCells(piece, cursor) : []);
  const valid = $derived(piece && cursor !== null ? canPlace(game.board, piece, cursor) : false);
  $effect(() => () => { if (clearTimer) clearTimeout(clearTimer); });

  function place(anchor: number) {
    if (selected === null || over) return;
    const move = placeBlock(game, selected, anchor);
    if (!move) { message = "That piece does not fit there. Try an empty space."; return; }
    game = move.state; cleared = move.cleared; burst += 1;
    if (clearTimer) clearTimeout(clearTimer);
    clearTimer = setTimeout(() => { cleared = []; }, 550);
    selected = game.tray.findIndex(p => p !== null);
    cursor = null;
    message = move.lines ? `${move.lines} line${move.lines === 1 ? "" : "s"} cleared! +${move.points}${game.combo > 1 ? ` · Combo ×${game.combo}` : ""}` : `+${move.points} · Keep making room.`;
    onScore(game.score);
    if (blocksOver(game)) message = "No remaining piece fits. Game over.";
  }
  function start() {
    runBest = Math.max(best, game.score);
    game = newBlocks(); selected = 0; cursor = null; cleared = [];
    message = "Fresh board. Make some space!"; confirmRestart = false;
  }
  function cellAt(x: number, y: number): number | null {
    const target = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-cell-index]");
    return target && boardElement?.contains(target) ? Number(target.dataset.cellIndex) : null;
  }
  function pointerDown(event: PointerEvent, slot: number) {
    if (event.button !== 0 || !game.tray[slot] || over) return;
    selected = slot;
    suppressClick = false;
    dragStart = { x: event.clientX, y: event.clientY, id: event.pointerId }; dragging = false;
    (event.currentTarget as HTMLButtonElement).setPointerCapture?.(event.pointerId);
  }
  function pointerMove(event: PointerEvent) {
    if (!dragStart || event.pointerId !== dragStart.id) return;
    if (Math.hypot(event.clientX - dragStart.x, event.clientY - dragStart.y) > 6) dragging = true;
    if (dragging) cursor = cellAt(event.clientX, event.clientY);
  }
  function pointerUp(event: PointerEvent) {
    if (!dragStart || event.pointerId !== dragStart.id) return;
    const anchor = cellAt(event.clientX, event.clientY);
    if (dragging && anchor !== null) place(anchor);
    suppressClick = dragging;
    dragStart = null; dragging = false; cursor = null;
  }
  function keydown(event: KeyboardEvent) {
    if (!(event.target instanceof Node) || !root?.contains(event.target)) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.key === "F1") return;
    if (/^[123]$/.test(event.key)) { selected = Number(event.key) - 1; event.preventDefault(); return; }
    if (event.key === "Escape") { selected = null; cursor = null; event.preventDefault(); return; }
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

<svelte:window onpointermove={pointerMove} onpointerup={pointerUp} onpointercancel={() => { dragStart = null; dragging = false; cursor = null; }} />
<svelte:document onkeydown={keydown} />

<div class="arcade-panel blocks-panel">
  <div class="game-heading"><div><p class="eyebrow">ONE PIECE AT A TIME</p><h2>Block Bloom</h2></div><div class="best-badge">Previous best <strong>{best}</strong></div></div>
  <div class="game-stats"><div><span>Score</span><strong>{game.score}</strong></div><div><span>Clear streak</span><strong>×{game.combo}</strong></div><div><span>Best this visit</span><strong>{Math.max(best, game.score)}</strong></div></div>
  <div class="block-play-area" bind:this={root} role="group" aria-label="Block puzzle controls">
    <div class="block-board" bind:this={boardElement} role="group" aria-label="8 by 8 board">
      {#each game.board as color, i}
        <button data-cell-index={i} class="block-cell" class:filled={color > 0} class:ghost={preview.includes(i)} class:valid={valid} class:invalid={!valid && preview.includes(i)}
          style={`--tile:var(--piece-${color || piece?.color || 1})`} tabindex={i === (cursor ?? 0) ? 0 : -1}
          aria-label={`Row ${Math.floor(i / 8) + 1}, column ${i % 8 + 1}, ${color ? "occupied" : "empty"}`}
          disabled={over} onclick={() => place(i)} onpointerenter={() => { if (!dragStart) cursor = i; }}
          onpointerleave={() => { if (!dragStart) cursor = null; }} onfocus={() => { cursor = i; }}>
          {#if color}<span aria-hidden="true"></span>{/if}
        </button>
      {/each}
      <div class="clear-layer" aria-hidden="true">{#key burst}{#each Array.from({ length: 64 }, (_, i) => i) as i}<span class:clearing={cleared.includes(i)}></span>{/each}{/key}</div>
    </div>
    <p class="game-feedback" role="status" aria-live="polite">{message}</p>
    {#if over}
      <div class="block-game-over"><h3>{game.score > best ? "New personal best!" : "Beautifully played."}</h3><p>Final score <strong>{game.score}</strong></p><button class="arcade-button primary" onclick={start}>Play again</button></div>
    {:else}
      <div class="piece-tray" role="group" aria-label="Choose a piece">
        {#each game.tray as trayPiece, slot}
          <button class="piece-slot" class:selected={selected === slot} disabled={!trayPiece}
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
      <p class="control-hint">Tap a piece, then a cell. Or drag. Keys: 1–3, arrows, Enter.</p>
      {#if confirmRestart}
        <div class="restart-confirm" role="group" aria-label="Restart confirmation"><span>Start over? This board will be lost; your high score stays.</span><button class="arcade-button" onclick={start}>Start over</button><button class="arcade-button subtle" onclick={() => { confirmRestart = false; }}>Keep playing</button></div>
      {:else}
        <button class="arcade-button subtle" onclick={() => { confirmRestart = true; }}>New board</button>
      {/if}
    {/if}
  </div>
</div>
