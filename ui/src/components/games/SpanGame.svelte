<script lang="ts">
  import { onDestroy } from "svelte";
  import { expectedSpan, spanSequence, type SpanMode } from "../../lib/memoryGames";
  import type { GameProps } from "../../lib/gameRegistry";
  import { playLevelUp, playMiss, playPadTone, playRunComplete } from "../../lib/gameAudio";
  import { press } from "../../lib/pressAction";
  let { records, onScore }: GameProps = $props();
  let mode = $state<SpanMode>("spatial");
  let root: HTMLDivElement | undefined;
  let phase = $state<"ready" | "show" | "recall" | "feedback" | "interrupted" | "over">("ready");
  let sequence = $state<number[]>([]);
  let input = $state<number[]>([]);
  let lit = $state<number | null>(null);
  let length = $state(3), round = $state(0), lives = $state(3), longest = $state(0);
  let message = $state("");
  let successful = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const recordId = $derived(`span-${mode}`);
  const modeName = $derived(mode === "spatial" ? "Forward path" : mode === "reverse" ? "Reverse path" : "Digits");
  onDestroy(() => clearTimeout(timer));
  function interrupt() {
    if (phase === "show") { clearTimeout(timer); lit = null; phase = "interrupted"; }
  }
  function show() {
    root?.focus();
    sequence = spanSequence(length); input = []; phase = "show"; lit = null;
    let index = 0;
    function cue() {
      if (phase !== "show") return;
      if (index >= sequence.length) { lit = null; phase = "recall"; return; }
      lit = sequence[index++];
      playPadTone(lit, true);
      timer = setTimeout(() => { lit = null; timer = setTimeout(cue, 300); }, 600);
    }
    timer = setTimeout(cue, 600);
  }
  function start() { length = 3; round = 1; lives = 3; longest = 0; show(); }
  function respond(value: number) {
    if (phase !== "recall") return;
    playPadTone(value, false);
    input = [...input, value];
    if (input.length < sequence.length) return;
    const expected = expectedSpan(sequence, mode);
    const prevBest = records[recordId] ?? 0;
    successful = input.every((item, index) => item === expected[index]);
    if (successful) {
      longest = Math.max(longest, length); onScore(longest, recordId);
      message = `Correct! Span ${length} recalled.`;
    } else {
      lives--;
      message = `The ${mode === "reverse" ? "reversed " : ""}sequence was ${expected.join(" → ")}.`;
    }
    const isOver = round >= 8 || lives === 0;
    phase = isOver ? "over" : "feedback";
    if (isOver) {
      playRunComplete(longest > prevBest, longest >= 4);
    } else if (successful) {
      playLevelUp(Math.max(1, length - 2));
    } else {
      playMiss();
    }
  }
  function next() { length = Math.max(2, Math.min(12, length + (successful ? 1 : -1))); round++; show(); }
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
  <div class="game-heading"><div><p class="eyebrow">WATCH. REMEMBER. REPLAY.</p><h2>Memory Trail</h2></div><div class="best-badge">Best span · {modeName}<strong>{records[recordId] ?? 0}</strong></div></div>
  {#if phase === "ready" || phase === "over"}
    {#if phase === "over"}<div class="game-intro"><span class="game-tag">RUN COMPLETE</span><h3>Longest span: {longest}</h3><p>{message}</p></div>{/if}
    <div class="game-intro">
      <label class="game-select-label">Recall mode <select bind:value={mode}><option value="spatial">Forward path</option><option value="reverse">Reverse path</option><option value="digits">Digits</option></select></label>
      <p>{mode === "digits" ? "Remember the digits, then enter them in order." : mode === "reverse" ? "Watch the path, then replay it in reverse order." : "Watch the path, then replay it in the same order."}</p>
      <p>Eight sequences, three lives. Correct recall lengthens the next sequence.</p>
      <button class="arcade-button primary" onclick={start}>{phase === "over" ? "Play again" : "Start run"}</button>
    </div>
  {:else if phase === "interrupted"}
    <div class="game-intro"><h3>Sequence interrupted.</h3><p>Your life is safe. Restart this round with a new sequence.</p><button class="arcade-button primary" onclick={show}>Restart round</button></div>
  {:else}
    <div class="game-stats"><div><span>Round</span><strong>{round} / 8</strong></div><div><span>Span</span><strong>{length}</strong></div><div><span>Lives</span><strong>{lives}</strong></div></div>
    {#if phase === "feedback"}
      <div class="game-intro"><h3>{successful ? "Well remembered." : "Try a shorter trail."}</h3><p>{message}</p><button class="arcade-button primary" onclick={next}>Next sequence</button></div>
    {:else}
      <p class="level-caption" role="status">{phase === "show" ? "Watch the sequence…" : `Your turn${mode === "reverse" ? " — in reverse" : ""}. ${input.length} / ${length} entered.`}</p>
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
