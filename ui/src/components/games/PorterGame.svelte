<script lang="ts">
  import { onDestroy } from "svelte";
  import {
    chooseMap, COURSE, courseNumber, directionTo, enterRoom, mapCredit, mapName, MICROBAN, porterRoom, roomSolved, seededRandom, stepPorter, walkTo,
    type Direction, type PorterMap, type PorterRoom, type PorterState,
  } from "../../lib/porter";
  import type { GameProps } from "../../lib/gameRegistry";
  import { ADVENTURE_PACES, nextLevel, rememberLevel, startingLevel } from "../../lib/adventure";
  import { playBlockPlace, playLevelUp, playMiss, playRunComplete, playStreakHit } from "../../lib/gameAudio";
  import { press } from "../../lib/pressAction";
  import PorterRoomFinder from "./PorterRoomFinder.svelte";
  import { PORTER_SPRITES, RUN_CYCLE, TILE_HEIGHT, TILE_WIDTH } from "./porterSprites";
  let { records, onScore }: GameProps = $props();
  const STEP_MS = 110, HELP_COST = 25, ROOM_PAY = 25, START_MONEY = 100;
  const EASY_RESETS = 2, LEAP = 3;
  const SOLVED_KEY = "grafium.games.porter.solved", COURSE_KEY = "grafium.games.porter.course";
  const RECENT_KEY = "grafium.games.porter.recent", BESTS_KEY = "grafium.games.porter.bests", RECENT = 50;
  // Random keeps the record of the adaptive mode that used to be called Adventure.
  const MODES = [
    { id: "adventure", label: "Adventure", record: "porter-course" },
    { id: "random", label: "Random", record: "porter-adventure" },
    { id: "microban", label: "Microban · in order", record: "porter-microban" },
  ] as const;
  const FRUITS = [
    { name: "grapes", label: "Grapes", points: 30 },
    { name: "persimmon", label: "Persimmon", points: 40 },
    { name: "pomegranate", label: "Pomegranate", points: 50 },
  ] as const;
  const FRUIT_STEPS = 20, FRUIT_ENERGY = 0.1;
  const KEYS: Record<string, Direction> = {
    ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right", w: "up", s: "down", a: "left", d: "right",
  };
  const PAD: readonly [Direction, string][] = [["up", "▲"], ["left", "◀"], ["down", "▼"], ["right", "▶"]];

  let mode = $state<(typeof MODES)[number]["id"]>("adventure");
  /** A single room picked by name, outside any run. */
  let single = $state(false);
  let course = $state(savedCourse());
  let phase = $state<"ready" | "playing" | "cleared" | "tired" | "over">("ready");
  let level = $state(1), roomNumber = $state(1), score = $state(0), money = $state(START_MONEY);
  let map: PorterMap = $state.raw(MICROBAN[0]);
  let room = $state.raw<PorterRoom>(porterRoom(MICROBAN[0]));
  let current = $state.raw<PorterState>(enterRoom(porterRoom(MICROBAN[0])));
  let solved = $state.raw<ReadonlySet<string>>(new Set(loadIds(SOLVED_KEY)));
  let recent = $state.raw<readonly string[]>(loadIds(RECENT_KEY));
  let bests = $state.raw<Readonly<Record<string, number>>>(loadBests());
  let skipped: string[] = [];
  let history = $state.raw<PorterState[]>([]);
  let facing = $state<Direction>("right"), pushing = $state(false), frame = $state(0);
  let message = $state("");
  let runBest = $state(0);
  // Kept out of the undo history so a fruit can only be eaten once.
  let fruit = $state.raw<(typeof FRUITS)[number] & { cell: number; steps: number } | null>(null);
  let mostStored = 0;
  let streak = 0, helpPushes = 0, resets = 0, failed = false, rewarded = false;
  let walking: ReturnType<typeof setTimeout> | undefined, settling: ReturnType<typeof setTimeout> | undefined;
  let root: HTMLDivElement | undefined = $state();
  const recordId = $derived(MODES.find(({ id }) => id === mode)!.record);
  const name = $derived(mapName(map));
  const place = $derived(single ? courseNumber(map) && `Adventure room ${courseNumber(map)}`
    : mode === "adventure" ? `Room ${course + 1} of ${COURSE.length}` : mode === "random" ? `Random room ${roomNumber}` : `Room ${MICROBAN.indexOf(map) + 1} of ${MICROBAN.length}`);
  const best = $derived(phase === "ready" ? records[recordId] ?? 0 : runBest);
  const energy = $derived(Math.round(current.energy / room.energy * 100));

  const sprite = $derived(`#porter-${facing === "up" || facing === "down" ? facing : pushing ? "push" : "side"}-${RUN_CYCLE[frame]}`);

  const left = (cell: number) => cell % room.cols * TILE_WIDTH;
  const top = (cell: number) => Math.floor(cell / room.cols) * TILE_HEIGHT;
  const at = (cell: number) => `transform:translate(${left(cell)}px,${top(cell)}px)`;
  /** Bricks line the floor; everything further away is bedrock. */
  const isBrick = (cell: number) => {
    const x = cell % room.cols, y = Math.floor(cell / room.cols);
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
      if (x + dx >= 0 && x + dx < room.cols && room.floor[(y + dy) * room.cols + x + dx]) return true;
    }
    return false;
  };

  function loadIds(key: string): string[] {
    try {
      const saved: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
      return Array.isArray(saved) ? saved.filter(id => typeof id === "string") : [];
    } catch {
      return [];
    }
  }
  function loadBests(): Record<string, number> {
    try {
      const saved: unknown = JSON.parse(localStorage.getItem(BESTS_KEY) ?? "{}");
      return saved && typeof saved === "object" ? Object.fromEntries(Object.entries(saved).filter(([, moves]) => Number.isInteger(moves) && moves > 0)) : {};
    } catch {
      return {};
    }
  }
  /** The first visit starts near the level reached when Adventure still chose random rooms. */
  function savedCourse(): number {
    try {
      const saved = localStorage.getItem(COURSE_KEY);
      if (saved !== null && COURSE[Number(saved)]) return Number(saved);
    } catch { /* Start from the level below. */ }
    return Math.max(0, COURSE.findIndex(({ level }) => level >= Math.round(startingLevel("porter"))));
  }
  function save(key: string, value: unknown) {
    try { localStorage.setItem(key, JSON.stringify(value)); }
    catch { /* The run continues; only the memory of this room is lost. */ }
  }
  function rememberSolved(moves: number) {
    solved = new Set([...solved, map.id]);
    save(SOLVED_KEY, [...solved]);
    if (moves >= (bests[map.id] ?? Infinity)) return;
    bests = { ...bests, [map.id]: moves };
    save(BESTS_KEY, bests);
  }
  /** Reaching the end leads back to the first room. */
  const afterCourse = () => (course + 1) % COURSE.length;
  function halt() { clearTimeout(walking); walking = undefined; }
  onDestroy(() => { halt(); clearTimeout(settling); });
  function enter() {
    halt();
    current = enterRoom(room); history = []; frame = 0; pushing = false; helpPushes = 0; fruit = null; phase = "playing";
    message = "";
    root?.focus();
  }
  function newRoom() {
    const unplayed = (candidate: PorterMap) => !solved.has(candidate.id) && !skipped.includes(candidate.id);
    show(mode === "adventure" ? COURSE[course] : mode === "random" ? chooseMap(level, new Set([...solved, ...skipped]))
      : MICROBAN.find(unplayed) ?? MICROBAN[(roomNumber - 1) % MICROBAN.length]);
  }
  function show(chosen: PorterMap) {
    map = chosen;
    room = porterRoom(map);
    failed = false; mostStored = 0; resets = 0; rewarded = false;
    recent = [map.id, ...recent.filter(id => id !== map.id)].slice(0, RECENT);
    save(RECENT_KEY, recent);
    enter();
  }
  function replay() { mostStored = 0; resets = 0; enter(); }
  function playSingle(chosen: PorterMap) {
    single = true; roomNumber++; score = 0; money = START_MONEY;
    show(chosen);
  }
  function start() {
    runBest = records[recordId] ?? 0;
    single = false;
    level = mode === "random" ? startingLevel("porter") : 1;
    roomNumber = 1; skipped = []; score = 0; money = START_MONEY; streak = 0;
    newRoom();
  }
  function adapt(success: boolean) {
    streak = success ? streak + 1 : 0;
    if (single || mode !== "random") return;
    level = nextLevel("porter", level, success, streak);
    rememberLevel("porter", level);
  }
  /** One failure per room, however many times it is retried. */
  function fail() {
    if (!failed) adapt(false);
    failed = true;
  }
  function clearRoom() {
    halt();
    phase = "cleared";
    const helped = helpPushes > 0, moves = history.length, previous = bests[map.id];
    // Replaying a room improves its best, not the run's score.
    const points = helped || rewarded ? 0 : room.pushes * 10 + energy;
    score += points; money += points ? ROOM_PAY : 0;
    if (points && !single) onScore(score, recordId);
    // A room that took help or many restarts is hard enough: stay at this level.
    if (points && !failed && resets <= EASY_RESETS) adapt(true);
    if (!helped) { rememberSolved(moves); rewarded = true; } else skipped.push(map.id);
    if (!single && mode === "adventure") save(COURSE_KEY, afterCourse());
    message = helped ? "Room cleared with help." : [`Room cleared! ${moves} moves`, previous && moves < previous ? `your best was ${previous}` : previous ? `your best is ${previous}` : "",
      points && !single ? `+${points} · +${ROOM_PAY}$` : ""].filter(Boolean).join(" · ");
    playLevelUp(Math.floor(level));
  }
  const storedCount = (state: PorterState) => state.chests.filter(cell => room.goals.includes(cell)).length;
  function updateFruit() {
    if (!fruit) return;
    if (current.player === fruit.cell) {
      if (!rewarded) score += fruit.points;
      if (!single) onScore(score, recordId);
      current = { ...current, energy: Math.min(room.energy, current.energy + Math.round(room.energy * FRUIT_ENERGY)) };
      message = rewarded ? `${fruit.label}! Energy restored.` : `${fruit.label}! +${fruit.points}`;
      fruit = null; playStreakHit(3);
    } else {
      fruit = fruit.steps > 1 && !current.chests.includes(fruit.cell) ? { ...fruit, steps: fruit.steps - 1 } : null;
    }
  }
  /** Each new chest in place earns one fruit per room, close enough to reach in time. */
  function growFruit() {
    const stored = storedCount(current);
    if (stored <= mostStored) return;
    mostStored = stored;
    const spots = room.floor.flatMap((open, cell) => {
      if (!open || cell === current.food || room.goals.includes(cell)) return [];
      const steps = walkTo(room, current.chests, current.player, cell)?.length ?? 0;
      return steps >= 2 && steps < FRUIT_STEPS ? [cell] : [];
    });
    if (!spots.length) return;
    const random = seededRandom(`${map.id}:${stored}`);
    const pick = <T,>(items: readonly T[]) => items[Math.floor(random() * items.length)];
    fruit = { ...pick(FRUITS), cell: pick(spots), steps: FRUIT_STEPS };
    message = `${fruit.label}! Grab it before it goes.`;
  }
  function move(direction: Direction, helping = false): boolean {
    if (phase !== "playing") return false;
    facing = direction;
    const next = stepPorter(room, current, direction);
    if (!next) return false;
    if (storedCount(next) > storedCount(current)) playBlockPlace();
    if (!helping && current.food !== null && next.food === null) message = "Khachapuri! Energy restored.";
    pushing = next.chests !== current.chests;
    frame = (frame + 1) % RUN_CYCLE.length;
    clearTimeout(settling);
    settling = setTimeout(() => { frame = 0; pushing = false; }, STEP_MS * 2);
    history = [...history, current];
    current = helping ? { ...next, energy: current.energy } : next;
    if (!helping) updateFruit();
    if (roomSolved(room, current)) clearRoom();
    else if (current.energy === 0) {
      halt(); fail(); phase = "tired"; message = ""; playMiss();
    } else if (!helping) growFruit();
    return true;
  }
  function follow(path: readonly Direction[], helping = false) {
    halt();
    const [direction, ...rest] = path;
    if (!direction || !move(direction, helping) || phase !== "playing" || !rest.length) return;
    walking = setTimeout(() => follow(rest, helping), STEP_MS);
  }
  function steer(direction: Direction) { halt(); move(direction); }
  function undo() {
    halt();
    const previous = history.at(-1);
    if (!previous || phase !== "playing") return;
    history = history.slice(0, -1);
    current = previous;
  }
  function resetRoom() {
    halt();
    current = enterRoom(room);
    history = []; fruit = null; message = "Chests are back where they started.";
  }
  function restart() { resets++; resetRoom(); }
  /** Restarts the room and shows the solution one push further each time. */
  function help() {
    if (money < HELP_COST || phase !== "playing") return;
    money -= HELP_COST; helpPushes++;
    resetRoom();
    let pushes = 0, length = 0, state = enterRoom(room);
    while (pushes < helpPushes && length < room.solution.length) {
      const next = stepPorter(room, state, room.solution[length++])!;
      if (next.chests !== state.chests) pushes++;
      state = next;
    }
    message = `The first ${pushes === 1 ? "push" : `${pushes} pushes`} of a solution. Over to you.`;
    follow(room.solution.slice(0, length), true);
  }
  function goTo(index: number) {
    course = index;
    save(COURSE_KEY, course);
    roomNumber++;
    newRoom();
  }
  function next() {
    if (mode !== "adventure") { roomNumber++; newRoom(); return; }
    if (course === COURSE.length - 1) { course = 0; finish(); return; }
    goTo(course + 1);
  }
  function skip() {
    fail(); skipped.push(map.id);
    if (mode === "adventure") goTo(afterCourse()); else newRoom();
  }
  function leap() {
    if (mode === "adventure") {
      goTo(COURSE.findIndex(({ level }) => level >= Math.min(ADVENTURE_PACES.porter.max, map.level + LEAP)));
      return;
    }
    level = Math.min(ADVENTURE_PACES.porter.max, level + LEAP);
    rememberLevel("porter", level);
    next();
  }
  function finish() {
    halt();
    if (single) { phase = "ready"; single = false; return; }
    if (mode === "adventure") course = savedCourse();
    phase = "over";
    playRunComplete(score > runBest, score > 0);
  }
  function tap(event: MouseEvent) {
    if (phase !== "playing") return;
    const box = (event.currentTarget as SVGElement).getBoundingClientRect();
    if (!box.width || !box.height) return;
    const x = Math.floor((event.clientX - box.left) / box.width * room.cols);
    const y = Math.floor((event.clientY - box.top) / box.height * room.rows);
    const cell = y * room.cols + x;
    const beside = directionTo(room, current.player, cell);
    if (beside) { steer(beside); return; }
    const path = walkTo(room, current.chests, current.player, cell);
    if (path?.length) follow(path);
  }
  function keydown(event: KeyboardEvent) {
    if (!(event.target instanceof Node) || !root?.contains(event.target) || phase !== "playing") return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const direction = KEYS[event.key];
    if (direction) steer(direction);
    else if (event.key === "Backspace" || event.key === "u") undo();
    else return;
    event.preventDefault(); event.stopPropagation();
  }
</script>

<svelte:document onkeydown={keydown} />

<div class="arcade-panel porter-panel" bind:this={root} tabindex="-1" role="group" aria-label="Tbilisi Porter controls">
  <div class="game-heading"><div><p class="eyebrow">კურტანი · A TRIBUTE</p><h2>Tbilisi Porter</h2></div><div class="best-badge">Previous best <strong>{best}</strong></div></div>
  <svg class="porter-defs" aria-hidden="true">
    <defs>
      {#each PORTER_SPRITES as sprite}
        <symbol id={`porter-${sprite.name}`} viewBox={`0 0 ${TILE_WIDTH} ${TILE_HEIGHT}`}>{#each sprite.paths as path}<path fill={path.colour} d={path.d} />{/each}</symbol>
      {/each}
      <pattern id="porter-brick" width={TILE_WIDTH} height={TILE_HEIGHT} patternUnits="userSpaceOnUse"><path fill="#000" d="M0 0h20v17H0z" /><path fill="#b00000" d="M0 0h9v5H0zM10 0h9v5h-9zM0 6h4v5H0zM5 6h9v5H5zM15 6h5v5h-5zM0 12h9v4H0zM10 12h9v4h-9z" /></pattern>
      <pattern id="porter-rock" width="8" height="8" patternUnits="userSpaceOnUse"><path fill="#303030" d="M0 0h8v8H0z" /><path fill="#b0b0b0" d="M0 0h1v1H0zM2 0h1v1H2zM5 0h1v1H5zM1 1h1v1H1zM4 1h1v1H4zM6 1h1v1H6zM0 2h1v1H0zM3 2h1v1H3zM5 2h1v1H5zM7 2h1v1H7zM2 3h1v1H2zM6 3h1v1H6zM1 4h1v1H1zM4 4h1v1H4zM6 4h1v1H6zM0 5h1v1H0zM2 5h1v1H2zM5 5h1v1H5zM1 6h1v1H1zM3 6h2v1H3zM7 6h1v1H7zM2 7h1v1H2zM6 7h1v1H6z" /></pattern>
    </defs>
  </svg>
  {#if phase === "ready"}
    <div class="game-intro">
      <svg class="porter-hero" viewBox="0 0 40 17" aria-hidden="true"><use href="#porter-push-0" width={TILE_WIDTH} height={TILE_HEIGHT} /><use href="#porter-chest" x="19" width={TILE_WIDTH} height={TILE_HEIGHT} /></svg>
      <h3>Put your back into it.</h3>
      <div class="game-mode-picker" role="group" aria-label="Game mode">
        {#each MODES as { id, label }}<button class:active={mode === id} class="arcade-button subtle" aria-pressed={mode === id} onclick={() => { mode = id; }}>{label}</button>{/each}
      </div>
      <p>{mode === "adventure" ? `${COURSE.length} rooms, the same for everyone, each level harder than the last. ${course ? `You are at room ${course + 1}, ${mapName(COURSE[course])}.` : ""}` : mode === "random" ? "Surprise rooms from all 24 levels. Clear them and they get trickier; get stuck and they ease off." : `David W. Skinner's classic course, one idea at a time. ${MICROBAN.filter(({ id }) => solved.has(id)).length} of ${MICROBAN.length} solved.`}<br />Push every chest onto a green mark. You can push, never pull.</p>
      <button class="arcade-button primary" onclick={start}>{mode === "adventure" ? course ? `Continue at room ${course + 1}` : "Start Adventure" : mode === "random" ? "Start Random" : "Start Microban"}</button>
      {#if mode === "adventure" && course}<button class="arcade-button subtle" onclick={() => { course = 0; save(COURSE_KEY, 0); start(); }}>Start from room 1</button>{/if}
      <PorterRoomFinder {recent} {bests} {solved} onPick={playSingle} />
      <p class="control-hint">In honour of <strong>Kurtan</strong> by TbiliSoft, Tbilisi, 1990. New artwork.<br />Maps by David W. Skinner (Microban, Sasquatch) and DeepMind (Boxoban).</p>
    </div>
  {:else if phase === "over"}
    <div class="game-intro"><span class="game-tag">RUN COMPLETE</span><div class="final-score">{score}</div><h3>{score > runBest ? "New personal best!" : "Time for a rest."}</h3>
      <button class="arcade-button primary" onclick={start}>Play again</button> <button class="arcade-button subtle" onclick={() => { phase = "ready"; }}>Change mode</button></div>
  {:else}
    <div class="porter-title"><h3>{name}</h3><p>{[place, `Level ${map.level}`, bests[map.id] && `Your best ${bests[map.id]} moves`, mapCredit(map)].filter(Boolean).join(" · ")}</p></div>
    <!-- Keyboard play uses the arrow keys and the direction buttons below. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <svg class="porter-board" style={`--ratio:${room.cols * TILE_WIDTH / (room.rows * TILE_HEIGHT)}`} viewBox={`0 0 ${room.cols * TILE_WIDTH} ${room.rows * TILE_HEIGHT}`} role="img" aria-label={`Room with ${room.goals.length} chests, ${storedCount(current)} in place`} onclick={tap}>
      {#each room.floor as open, cell}
        <rect x={left(cell)} y={top(cell)} width={TILE_WIDTH} height={TILE_HEIGHT} fill={open ? "#000" : isBrick(cell) ? "url(#porter-brick)" : "url(#porter-rock)"} />
      {/each}
      {#each room.goals as goal}<path style={at(goal)} fill="#00c850" d="M8 7h4v3H8z" />{/each}
      {#if current.food !== null}<use href="#porter-food" style={at(current.food)} width={TILE_WIDTH} height={TILE_HEIGHT} />{/if}
      {#if fruit}<use class="porter-fruit" class:leaving={fruit.steps <= 7} href={`#porter-${fruit.name}`} style={at(fruit.cell)} width={TILE_WIDTH} height={TILE_HEIGHT} />{/if}
      {#each current.chests as chest, i (`${roomNumber}-${i}`)}<use class="porter-glide" href={room.goals.includes(chest) ? "#porter-stored" : "#porter-chest"} style={at(chest)} width={TILE_WIDTH} height={TILE_HEIGHT} />{/each}
      <g class="porter-man porter-glide" style={at(current.player)}><use href={sprite} transform={facing === "left" ? `translate(${TILE_WIDTH} 0) scale(-1 1)` : undefined} width={TILE_WIDTH} height={TILE_HEIGHT} /></g>
    </svg>
    <div class="porter-energy" role="meter" aria-label="Energy" aria-valuemin="0" aria-valuemax="100" aria-valuenow={energy}><span>Energy</span><div><i class:low={energy < 25} style={`width:${energy}%`}></i></div></div>
    <div class="game-stats"><div><span>Moves</span><strong>{history.length}</strong></div>{#if mode === "random" && !single}<div><span>Level</span><strong>{level.toFixed(1)}</strong></div>{/if}{#if !single}<div><span>Score</span><strong>{score}</strong></div>{/if}<div class="porter-money"><svg viewBox={`0 0 ${TILE_WIDTH} 14`} role="img" aria-label="Money"><use href="#porter-money" width={TILE_WIDTH} height={TILE_HEIGHT} /></svg><strong>{money}$</strong></div></div>
    <p class="game-feedback" role="status" aria-live="polite">{phase === "tired" ? "Out of energy. The porter needs a rest." : message}</p>
    {#if phase === "playing"}
      <div class="porter-controls">
        <div class="porter-pad">{#each PAD as [direction, arrow]}<button class={`arcade-button pad-${direction}`} aria-label={`Move ${direction}`} use:press={() => steer(direction)}>{arrow}</button>{/each}</div>
        <div class="porter-actions">
          <button class="arcade-button subtle" disabled={!history.length} onclick={undo}>Undo</button>
          <button class="arcade-button subtle" onclick={restart}>Reset</button>
          <button class="arcade-button subtle" disabled={money < HELP_COST} onclick={help}>Help {HELP_COST}$</button>
          {#if !single}<button class="arcade-button subtle" onclick={skip}>Skip</button>{/if}
          <button class="arcade-button subtle" onclick={finish}>{single ? "Rooms" : "Finish"}</button>
        </div>
      </div>
    {:else}
      <div class="porter-actions">
        {#if phase === "cleared"}
          {#if !single}<button class="arcade-button primary" onclick={next}>Next room</button>{/if}
          <button class="arcade-button" class:primary={single} onclick={replay}>Play again</button>
          {#if !single && mode !== "microban" && (mode === "random" ? level : map.level) < ADVENTURE_PACES.porter.max}<button class="arcade-button" onclick={leap}>Too easy, +{LEAP} levels</button>{/if}
        {:else}<button class="arcade-button primary" onclick={enter}>Try again</button>{#if !single}<button class="arcade-button" onclick={skip}>{mode === "random" ? "Easier room" : "Skip room"}</button>{/if}{/if}
        <button class="arcade-button subtle" onclick={finish}>{single ? "Rooms" : "Finish"}</button>
      </div>
    {/if}
  {/if}
</div>
