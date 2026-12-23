<script lang="ts">
  import { onDestroy } from "svelte";
  import { expectedSpan, spanLevel, spanSequence, type SpanMode } from "../../lib/memoryGames";
  import type { GameProps } from "../../lib/gameRegistry";
  import { playLevelUp, playMiss, playPadTone, playRunComplete } from "../../lib/gameAudio";
  import { nextLevel, rememberLevel, startingLevel } from "../../lib/adventure";
  import GameModePicker from "./GameModePicker.svelte";
  import { press } from "../../lib/pressAction";
  let { records, onScore }: GameProps = $props();
  let adventure = $state(true);
  let level = $state(1), streak = $state(0), score = $state(0);
  let cueMs = 600;
  let chosenMode = $state<SpanMode>("spatial");
  let roundMode = $state<SpanMode>("spatial");
  let root: HTMLDivElement | undefined;
  let phase = $state<"ready" | "show" | "recall" | "feedback" | "interrupted" | "over">("ready");
  let sequence = $state<number[]>([]);
  let input = $state<number[]>([]);
  let lit = $state<number | null>(null);
  let length = $state(3), round = $state(0), lives = $state(3), longest = $state(0);
  let message = $state("");
  let runBest = 0;
  let successful = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const mode = $derived(adventure ? roundMode : chosenMode);
  const recordId = $derived(adventure ? "span-adventure" : `span-${mode}`);
  const nameOf = (value: SpanMode) => value === "spatial" ? "Forward path" : value === "reverse" ? "Reverse path" : "Digits";
  onDestroy(() => clearTimeout(timer));
  function interrupt() {
    if (phase === "show") { clearTimeout(timer); lit = null; phase = "interrupted"; }
  }
  function show() {
    root?.focus();
    if (adventure) ({ length, cueMs, mode: roundMode } = spanLevel(level));
    sequence = spanSequence(length); input = []; phase = "show"; lit = null;
    let index = 0;
    function cue() {
      if (phase !== "show") return;
      if (index >= sequence.length) { lit = null; phase = "recall"; return; }
      lit = sequence[index++];
      playPadTone(lit, true);
      timer = setTimeout(() => { lit = null; timer = setTimeout(cue, cueMs / 2); }, cueMs);
    }
    timer = setTimeout(cue, 600);
  }
  function start() {
    length = 3; round = 1; lives = 3; longest = 0; score = 0; streak = 0; cueMs = 600;
    runBest = records[recordId] ?? 0;
    level = adventure ? startingLevel("span") : 1;
    show();
  }
  function finish() { phase = "over"; message = ""; playRunComplete(score > runBest, longest >= 4); }
  function respond(value: number) {
    if (phase !== "recall") return;
    playPadTone(value, false);
    input = [...input, value];
    if (input.length < sequence.length) return;
    const expected = expectedSpan(sequence, mode);
    const prevBest = records[recordId] ?? 0;
    successful = input.every((item, index) => item === expected[index]);
    if (successful) {
      longest = Math.max(longest, length); streak++;
      score += length * 10 + Math.min(streak, 10) * 2;
      onScore(adventure ? score : longest, recordId);
      message = `Correct! Span ${length} recalled.`;
    } else {
      streak = 0;
      if (!adventure) lives--;
      message = `The ${mode === "reverse" ? "reversed " : ""}sequence was ${expected.join(" → ")}.`;
    }
    if (adventure) {
      level = nextLevel("span", level, successful, streak);
      rememberLevel("span", level);
    }
    const isOver = !adventure && (round >= 8 || lives === 0);
    phase = isOver ? "over" : "feedback";
    if (isOver) {
      playRunComplete(longest > prevBest, longest >= 4);
    } else if (successful) {
      playLevelUp(Math.max(1, length - 2));
    } else {
      playMiss();
    }
  }
  function next() { if (!adventure) length = Math.max(2, Math.min(12, length + (successful ? 1 : -1))); round++; show(); }
  function keydown(event: KeyboardEvent) {
    if (!(event.target instanceof Node) || !root?.contains(event.target)) return;
    if (event.key === "F1") { interrupt(); return; }
    if (phase !== "recall" || event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    if (/^[1-9]$/.test(event.key)) { respond(Number(event.key)); event.preventDefault(); event.stopPropagation(); }
    else if (event.key === "Backspace") { input = input.slice(0, -1); event.preventDefault(); }
  }
</script>

<svelte:window onblur={interrupt} />
<svelte:document onkeydown={keydown} onvisibilitychange={() => { if (document.hidden) interrupt(); }} />

<div class="arcade-panel memory-panel" bind:this={root} tabindex="-1" role="group" aria-label="Memory Trail controls">
  <div class="game-heading"><div><p class="eyebrow">WATCH. REMEMBER. REPLAY.</p><h2>Memory Trail</h2></div><div class="best-badge">{adventure ? "Best adventure" : `Best span · ${nameOf(mode)}`}<strong>{records[recordId] ?? 0}</strong></div></div>
  {#if phase === "ready" || phase === "over"}
    {#if phase === "over"}<div class="game-intro"><span class="game-tag">RUN COMPLETE</span>{#if adventure}<div class="final-score">{score}</div>{/if}<h3>Longest span: {longest}</h3><p>{message}</p></div>{/if}
    <div class="game-intro">
      <GameModePicker bind:adventure />
      {#if adventure}<p>Sequences grow longer and faster as you recall them and ease off after a miss. Digits and reverse paths join in as you climb.</p>
      {:else}<label class="game-select-label">Recall mode <select bind:value={chosenMode}><option value="spatial">Forward path</option><option value="reverse">Reverse path</option><option value="digits">Digits</option></select></label>
      <p>{mode === "digits" ? "Remember the digits, then enter them in order." : mode === "reverse" ? "Watch the path, then replay it in reverse order." : "Watch the path, then replay it in the same order."}</p>
      <p>Eight sequences, three lives. Correct recall lengthens the next sequence.</p>{/if}
      <button class="arcade-button primary" onclick={start}>{phase === "over" ? "Play again" : "Start run"}</button>
    </div>
  {:else if phase === "interrupted"}
    <div class="game-intro"><h3>Sequence interrupted.</h3><p>{adventure ? "Your level is safe." : "Your life is safe."} Restart this round with a new sequence.</p><button class="arcade-button primary" onclick={show}>Restart round</button></div>
  {:else}
    <div class="game-stats"><div><span>Round</span><strong>{adventure ? round : `${round} / 8`}</strong></div><div><span>Span</span><strong>{length}</strong></div>{#if adventure}<div><span>Level</span><strong>{level.toFixed(1)}</strong></div><div><span>Score</span><strong>{score}</strong></div>{:else}<div><span>Lives</span><strong>{lives}</strong></div>{/if}</div>
    {#if phase === "feedback"}
      <div class="game-intro"><h3>{successful ? "Well remembered." : "Try a shorter trail."}</h3><p>{message}</p><button class="arcade-button primary" onclick={next}>Next sequence</button>{#if adventure} <button class="arcade-button subtle" onclick={finish}>Finish</button>{/if}</div>
    {:else}
      <p class="level-caption" role="status">{phase === "show" ? `${adventure ? `${nameOf(mode)} — w` : "W"}atch the sequence…` : `Your turn${mode === "reverse" ? " — in reverse" : ""}. ${input.length} / ${length} entered.`}</p>
      {#if mode === "digits" && phase === "show"}
        <div class="digit-cue" aria-live="off">{lit ?? "·"}</div>
      {:else}
        <div class="memory-grid" role="group" aria-label={mode === "digits" ? "Digit keypad" : "Recall grid"}>
          {#each Array.from({ length: 9 }, (_, i) => i + 1) as value}
            <button class="memory-pad" class:lit={phase === "show" && lit === value} disabled={phase !== "recall"} aria-label={`${mode === "digits" ? "Digit" : "Position"} ${value}`} use:press={() => respond(value)}>{value}</button>
          {/each}
        </div>
      {/if}
      {#if phase === "recall"}<div class="recall-progress" aria-label={`${input.length} of ${length} entered`}>{#each sequence as _, i}<span class:entered={i < input.length}></span>{/each}</div><button class="arcade-button subtle" disabled={!input.length} use:press={() => { input = input.slice(0, -1); }}>Undo last</button>{/if}
    {/if}
  {/if}
</div>
