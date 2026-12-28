<script lang="ts">
  import { onDestroy } from "svelte";
  import type { Chess, Move, Square } from "chess.js";
  import { chooseMate, judgeMove, legalMoves, MATE_BOOKS, MATE_LENGTHS, MATE_PUZZLES, matePosition, PROMOTIONS, type MateLength, type MatePuzzle } from "../../lib/mates";
  import type { GameProps } from "../../lib/gameRegistry";
  import { nextLevel, rememberLevel, startingLevel } from "../../lib/adventure";
  import { playBlockPlace, playLevelUp, playMiss, playRunComplete } from "../../lib/gameAudio";
  import GameModePicker from "./GameModePicker.svelte";
  let { records, onScore }: GameProps = $props();
  const PIECES = import.meta.glob<string>("./chess/*.svg", { eager: true, import: "default", query: "?inline" });
  const NAMES = { k: "king", q: "queen", r: "rook", b: "bishop", n: "knight", p: "pawn" } as const;
  const SIDES = { w: "White", b: "Black" } as const;
  const REPLY_MS = 550;
  const SOLVED_KEY = "grafium.games.mates.solved", PLACE_KEY = "grafium.games.mates.place";

  let adventure = $state(true);
  let phase = $state<"ready" | "playing" | "solved" | "over">("ready");
  let solved = $state.raw<ReadonlySet<string>>(new Set(loadSolved()));
  let book = $state<MateLength>(2), number = $state<number | null>(savedPlace(2));
  let puzzle = $state.raw<MatePuzzle>(MATE_BOOKS[1][0]);
  let position = $state.raw<Chess>(matePosition(MATE_BOOKS[1][0], 1));
  let played = $state(1), last = $state<{ from: string; to: string } | null>(null);
  let selected = $state<Square | null>(null), focused = $state<Square>("e4");
  let promoting = $state.raw<Move[]>([]);
  let wrong = $state<Square | null>(null), hints = $state(0), message = $state("");
  let level = $state(1), score = $state(0), solvedInRun = $state(0), runBest = $state(0);
  let streak = 0, failed = false, usedHelp = false;
  /** Set once a puzzle has been finished, so playing it again earns nothing more. */
  let counted = false;
  /** The player's next move is accepted only while no reply is on its way. */
  let waiting = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let board: HTMLDivElement | undefined = $state();
  let seen = new Set<string>();
  onDestroy(() => clearTimeout(timer));

  const side = $derived(puzzle.fen.split(" ")[1] === "w" ? "b" : "w");
  const recordId = $derived(adventure ? "mates-adventure" : "mates-books");
  const best = $derived(phase === "ready" || !adventure ? records[recordId] ?? 0 : runBest);
  const title = $derived(`Mate in ${puzzle.mate} · No. ${puzzle.number}`);
  const files = $derived([..."abcdefgh"].sort((a, b) => side === "w" ? a.localeCompare(b) : b.localeCompare(a)));
  const ranks = $derived([..."87654321"].sort((a, b) => side === "w" ? b.localeCompare(a) : a.localeCompare(b)));
  const squares = $derived(ranks.flatMap(rank => files.map(file => `${file}${rank}` as Square)));
  const targets = $derived(selected ? legalMoves(position, selected) : []);
  const answer = $derived(puzzle.moves[played]);
  const hinted = $derived(phase !== "playing" || waiting || !answer ? [] : [hints > 0 && answer.slice(0, 2), hints > 1 && answer.slice(2, 4)].filter(Boolean));
  const checked = $derived(position.isCheck() ? position.findPiece({ type: "k", color: position.turn() })[0] : null);
  const movesLeft = $derived(puzzle.mate - (played - 1) / 2);
  const bookSolved = $derived(MATE_BOOKS[book].filter(({ id }) => solved.has(id)).length);

  function loadSolved(): string[] {
    try {
      const saved: unknown = JSON.parse(localStorage.getItem(SOLVED_KEY) ?? "[]");
      return Array.isArray(saved) ? saved.filter(id => typeof id === "string") : [];
    } catch {
      return [];
    }
  }
  /** The puzzle last opened in this book. */
  function savedPlace(length: MateLength): number {
    try {
      const saved = Number(localStorage.getItem(`${PLACE_KEY}.${length}`));
      return MATE_BOOKS[length][saved - 1] ? saved : 1;
    } catch {
      return 1;
    }
  }
  function save(key: string, value: string) {
    try { localStorage.setItem(key, value); }
    catch { /* The game continues; only the memory of this puzzle is lost. */ }
  }
  function openBook(length: MateLength) { book = length; number = savedPlace(length); }

  function show(chosen: MatePuzzle) {
    puzzle = chosen; failed = false; counted = false;
    if (!adventure) { book = chosen.mate as MateLength; number = chosen.number; save(`${PLACE_KEY}.${book}`, String(number)); }
    retry();
  }
  function retry() {
    clearTimeout(timer);
    hints = 0; usedHelp = false; message = ""; phase = "playing"; waiting = false;
    place(1);
  }
  function place(count: number) {
    played = count; position = matePosition(puzzle, count);
    const move = puzzle.moves[count - 1];
    last = { from: move.slice(0, 2), to: move.slice(2, 4) };
    selected = null; promoting = []; wrong = null;
  }
  function start() {
    runBest = records[recordId] ?? 0;
    score = 0; solvedInRun = 0; streak = 0; seen = new Set();
    if (adventure) { level = startingLevel("mates"); next(); }
    else show(MATE_BOOKS[book][Math.max(1, Math.min(MATE_BOOKS[book].length, Math.round(number ?? 1))) - 1]);
  }
  function next() {
    if (!adventure) { show(MATE_BOOKS[book][puzzle.number]); return; }
    const chosen = chooseMate(level, new Set([...solved, ...seen]));
    seen.add(chosen.id);
    show(chosen);
  }
  function adapt(success: boolean) {
    if (!adventure) return;
    streak = success ? streak + 1 : 0;
    level = nextLevel("mates", level, success, streak);
    rememberLevel("mates", level);
  }
  /** One failure per puzzle, however many tries it takes. */
  function fail() {
    if (!failed) adapt(false);
    failed = true;
  }
  function choose(square: Square) {
    if (phase !== "playing" || waiting) return;
    focused = square; wrong = null; promoting = [];
    const moves = targets.filter(move => move.to === square);
    if (moves.length > 1) promoting = moves;
    else if (moves.length) play(moves[0]);
    else selected = square !== selected && position.get(square)?.color === side ? square : null;
  }
  function play(move: Move) {
    const verdict = judgeMove(puzzle, played, move);
    selected = null; promoting = [];
    if (verdict === "wrong") {
      wrong = move.to; fail(); playMiss();
      message = `${move.san} is not it. Try again.`;
      return;
    }
    message = ""; advance(move);
    if (verdict === "mate") { finishPuzzle(move); return; }
    hints = 0;
    waiting = true;
    timer = setTimeout(() => { reply(); waiting = false; }, REPLY_MS);
  }
  function advance(move: Pick<Move, "from" | "to" | "promotion">) {
    const chess = matePosition(puzzle, played);
    chess.move(move);
    position = chess; played++; last = { from: move.from, to: move.to };
    playBlockPlace();
  }
  function reply() { place(played + 1); playBlockPlace(); }
  function finishPuzzle(move: Move) {
    phase = "solved";
    if (!usedHelp && !solved.has(puzzle.id)) {
      solved = new Set([...solved, puzzle.id]);
      save(SOLVED_KEY, JSON.stringify([...solved]));
    }
    if (adventure) {
      const points = usedHelp || counted ? 0 : Math.round(puzzle.rating / 10) * (failed ? 1 : 2);
      if (points && !failed) adapt(true);
      if (points) solvedInRun++;
      score += points;
      if (points) onScore(score, recordId);
      message = `${move.san} Checkmate!${points ? ` +${points}` : ""}`;
    } else {
      const total = MATE_PUZZLES.filter(({ id }) => solved.has(id)).length;
      if (!usedHelp) onScore(total, recordId);
      message = `${move.san} Checkmate!`;
    }
    counted = true;
    playLevelUp(Math.floor(level));
  }
  function hint() { usedHelp = true; hints = Math.min(2, hints + 1); }
  function solution() {
    usedHelp = true; fail();
    selected = null; promoting = []; wrong = null; message = ""; waiting = true;
    const step = () => {
      const [from, to, promotion] = [answer.slice(0, 2), answer.slice(2, 4), answer[4]] as [Square, Square, string | undefined];
      const move = legalMoves(position, from).find(move => move.to === to && move.promotion === promotion)!;
      advance(move);
      if (played >= puzzle.moves.length) { phase = "solved"; waiting = false; counted = true; message = `${move.san} is the mate. Play it again to make it yours.`; return; }
      timer = setTimeout(() => { reply(); timer = setTimeout(step, REPLY_MS * 1.5); }, REPLY_MS * 1.5);
    };
    step();
  }
  function finish() {
    clearTimeout(timer);
    if (!adventure) { phase = "ready"; return; }
    phase = "over";
    playRunComplete(score > runBest, score > 0);
  }
  function keydown(event: KeyboardEvent) {
    const step = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, [number, number]>)[event.key];
    if (event.key === "Escape" && (selected || promoting.length)) { selected = null; promoting = []; }
    else if (step) {
      const index = squares.indexOf(focused), x = index % 8 + step[0], y = Math.floor(index / 8) + step[1];
      if (x >= 0 && x < 8 && y >= 0 && y < 8) {
        focused = squares[y * 8 + x];
        board?.querySelector<HTMLButtonElement>(`[data-square="${focused}"]`)?.focus();
      }
    } else return;
    event.preventDefault(); event.stopPropagation();
  }
  function describe(square: Square): string {
    const piece = position.get(square);
    return `${square}, ${piece ? `${SIDES[piece.color].toLowerCase()} ${NAMES[piece.type]}` : "empty"}${targets.some(move => move.to === square) ? ", can move here" : ""}`;
  }
  const image = (color: string, type: string) => PIECES[`./chess/${color}${type.toUpperCase()}.svg`];
</script>

<div class="arcade-panel mate-panel">
  <div class="game-heading"><div><p class="eyebrow">CHECKMATE IN ONE TO FIVE</p><h2>Checkmate</h2></div><div class="best-badge">{adventure ? "Previous best" : "Solved in books"} <strong>{best}</strong></div></div>
  {#if phase === "ready"}
    <div class="game-intro">
      <div class="mate-hero" aria-hidden="true"><img src={image("w", "q")} alt="" /><img src={image("b", "k")} alt="" /></div>
      <h3>Find the forced mate.</h3>
      <GameModePicker bind:adventure classicLabel="Puzzle books" />
      {#if adventure}
        <p>Endings from real games, one after another. Solve them and they get harder; miss one and they ease off.<br />Tap a piece, then its square. The computer defends.</p>
        <button class="arcade-button primary" onclick={start}>Start Adventure</button>
      {:else}
        <p>{MATE_BOOKS[book].length} numbered puzzles in each book, easy to hard and the same for everyone.</p>
        <div class="mate-books" role="group" aria-label="Book">
          {#each MATE_LENGTHS as length}<button class="arcade-button" class:primary={book === length} aria-pressed={book === length} onclick={() => openBook(length)}>Mate in {length}</button>{/each}
        </div>
        <label class="mate-number">Puzzle number<input type="number" inputmode="numeric" min="1" max={MATE_BOOKS[book].length} bind:value={number} onkeydown={event => { if (event.key === "Enter") start(); }} /><span>of {MATE_BOOKS[book].length} · {bookSolved} solved</span></label>
        <button class="arcade-button primary" onclick={start}>Open puzzle</button>
      {/if}
      <p class="control-hint">Puzzles from Lichess, played and rated by its members. Pieces by Colin M.L. Burnett.</p>
    </div>
  {:else if phase === "over"}
    <div class="game-intro"><span class="game-tag">RUN COMPLETE</span><div class="final-score">{score}</div><h3>{score > runBest ? "New personal best!" : "Good game."}</h3><p>{solvedInRun} {solvedInRun === 1 ? "puzzle" : "puzzles"} solved.</p>
      <button class="arcade-button primary" onclick={start}>Play again</button> <button class="arcade-button subtle" onclick={() => { phase = "ready"; }}>Change mode</button></div>
  {:else}
    <div class="mate-title"><h3>{title}</h3><p>{[`Rated ${puzzle.rating}`, adventure ? `Level ${level.toFixed(1)}` : solved.has(puzzle.id) && "Solved before", adventure && `Score ${score}`].filter(Boolean).join(" · ")}</p></div>
    <!-- Focus lives on the squares; the grid only moves it. -->
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="mate-board" bind:this={board} role="grid" aria-label={`Chess board, ${SIDES[side]} at the bottom`} onkeydown={keydown}>
      {#each ranks as rank, y}
        <div role="row">
          {#each files as file, x}
            {@const square = `${file}${rank}` as Square}
            {@const piece = position.get(square)}
            <button role="gridcell" data-square={square} aria-label={describe(square)} aria-selected={selected === square} tabindex={focused === square ? 0 : -1}
              class:dark={(x + y) % 2 === 1} class:last={last?.from === square || last?.to === square} class:selected={selected === square} class:wrong={wrong === square}
              class:hinted={hinted.includes(square)} class:checked={checked === square} class:target={targets.some(move => move.to === square)} class:capture={!!piece} onclick={() => choose(square)}>
              {#if piece}<img src={image(piece.color, piece.type)} alt="" draggable="false" />{/if}
              {#if x === 0}<i class="rank" aria-hidden="true">{rank}</i>{/if}{#if y === 7}<i class="file" aria-hidden="true">{file}</i>{/if}
            </button>
          {/each}
        </div>
      {/each}
    </div>
    <p class="game-feedback" role="status" aria-live="polite">{message || (waiting ? "…" : `${SIDES[side]} to move. Mate in ${movesLeft}.`)}</p>
    {#if promoting.length}
      <div class="mate-actions" role="group" aria-label="Promote to">
        {#each PROMOTIONS as type}<button class="arcade-button mate-promote" aria-label={`Promote to ${NAMES[type]}`} onclick={() => play(promoting.find(move => move.promotion === type)!)}><img src={image(side, type)} alt="" /></button>{/each}
      </div>
    {:else if phase === "playing"}
      <div class="mate-actions">
        <button class="arcade-button subtle" disabled={waiting || hints > 1} onclick={hint}>Hint</button>
        <button class="arcade-button subtle" disabled={waiting} onclick={solution}>Show solution</button>
        {#if !adventure}<button class="arcade-button subtle" disabled={puzzle.number === MATE_BOOKS[book].length} onclick={next}>Next</button>{/if}
        <button class="arcade-button subtle" onclick={finish}>{adventure ? "Finish" : "Books"}</button>
      </div>
    {:else}
      <div class="mate-actions">
        <button class="arcade-button primary" disabled={!adventure && puzzle.number === MATE_BOOKS[book].length} onclick={next}>Next puzzle</button>
        <button class="arcade-button" onclick={retry}>Play again</button>
        <button class="arcade-button subtle" onclick={finish}>{adventure ? "Finish" : "Books"}</button>
      </div>
    {/if}
  {/if}
</div>
