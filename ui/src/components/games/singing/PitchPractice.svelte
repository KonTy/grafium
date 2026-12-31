<script lang="ts">
  import { onMount } from "svelte";
  import type { SingingHost } from "./host";
  import type { Microphone } from "./microphone";
  import { drawVoice, intervalName, INTERVALS, letterName, rowAt, scaleName, SECONDS, LOWEST, HIGHEST, type Reading } from "./practice";
  import { midiToHz, pitchSmoother } from "./pitch";
  import { holdNote, steadyNote } from "./singing";
  let { host, home, standard, microphone, onExit }: { host: SingingHost; home: number; /** Do is a standard C rather than the player's own note. */ standard: boolean; microphone: Microphone; onExit: () => void } = $props();
  const CONCERT_A = 69;
  const TONE_MS = 800, SETTLE_MS = 180, READ_MS = 40, HOLD_MS = 700, IN_TUNE = 0.35, PRAISE_MS = 1500;
  const KINDS = [["free", "Free singing"], ["note", "One note"], ["interval", "Interval"]] as const;
  const STAGES = [["see", "See it"], ["ear", "By ear"], ["memory", "Memory"]] as const;
  const STEADY = 18, MOVED = 0.6;
  let stage = $state<(typeof STAGES)[number][0]>("see");
  /** What was sung without looking, shown once every note is done. */
  let sung = $state.raw<readonly number[]>([]);
  let steady: number[] = [], shownAt = 0;
  let kind = $state<(typeof KINDS)[number][0]>("free");
  let low = $state(0), size = $state(4), falling = $state(false);
  let step = $state(0), held = $state(0), done = $state(0);
  let voice = $state<number | null>(null), playing = $state(false), paused = $state(false);
  let canvas: HTMLCanvasElement;
  let readings: Reading[] = [], toneEnd = 0, praiseEnd = 0;
  const smoother = pitchSmoother();
  const pair = $derived(falling ? [low + size, low] : [low, low + size]);
  const targets = $derived(kind === "free" ? [] : kind === "note" ? [low] : pair);
  const target = $derived(targets[step] ?? null);
  const blind = $derived(kind !== "free" && stage !== "see");
  /** Without looking there are no hints until the attempt is over. */
  const secret = $derived(blind && target !== null);
  /** Without a target, the nearest note is the one to be in tune with. */
  const nearest = $derived(voice === null ? null : Math.round(voice));
  const cents = $derived(voice === null ? 0 : Math.round((voice - (target ?? nearest!)) * 100));
  const inTune = $derived(voice !== null && Math.abs(cents) <= IN_TUNE * 100);
  const advice = $derived(playing ? "Listen…" : blind && target === null ? sung.map((note, i) => `${scaleName(targets[i])} ${verdict(note - targets[i])}`).join(" · ") : paused ? "Paused" : targets.length && target === null ? "Well sung! Once more?"
    : voice === null ? target === null ? "Sing any note." : `Sing ${scaleName(target)}.`
    : secret ? `Hold ${scaleName(target!)}…` : inTune ? "In tune" : Math.abs(cents) >= 100 ? `${cents < 0 ? "Higher ↑" : "Lower ↓"} ${Math.round(Math.abs(cents) / 100)} ${Math.abs(cents) < 150 ? "semitone" : "semitones"}` : `${cents < 0 ? "A little higher ↑" : "A little lower ↓"} ${Math.abs(cents)} cents`);

  function verdict(off: number): string {
    const cents = Math.round(Math.abs(off) * 100);
    return cents <= IN_TUNE * 100 ? "✓" : `${cents >= 100 ? `${(cents / 100).toFixed(1)} semitones` : `${cents} cents`} too ${off < 0 ? "low" : "high"}`;
  }
  /** From memory, only the first note of an interval is given. A single note is counted from
      Do, or with standard notes recalled with no help unless an anchor button is pressed. */
  const hear = () => play(stage !== "memory" || kind === "free" ? targets : kind === "note" ? standard ? [] : [0] : targets.slice(0, 1));
  function play(notes: readonly number[]) {
    notes.forEach((note, i) => host.sound.tone(midiToHz(home + note), TONE_MS / 1000, i * TONE_MS / 1000));
    toneEnd = performance.now() + notes.length * TONE_MS + SETTLE_MS;
    playing = notes.length > 0; step = 0; held = 0; praiseEnd = 0; voice = null; smoother.clear(); sung = []; steady = []; shownAt = 0;
  }
  function choose(next: typeof kind) { kind = next; paused = false; step = 0; held = 0; done = 0; if (next !== "free") hear(); }
  function goTo(next: typeof stage) { stage = next; done = 0; hear(); }
  function changed() { size = Math.min(size, 12 - low || 1); done = 0; hear(); }
  function surprise() {
    if (kind === "note") low = (low + 1 + Math.floor(Math.random() * 12)) % 13;
    else { low = Math.floor(Math.random() * 12); size = 1 + Math.floor(Math.random() * (12 - low)); falling = Math.random() < 0.5; }
    done = 0; hear();
  }
  function tapRow(event: MouseEvent) {
    const box = canvas.getBoundingClientRect();
    if (box.height) play([Math.max(LOWEST, Math.min(HIGHEST, rowAt(event.clientY - box.top, box.height)))]);
  }
  /** Any steady note counts as the answer; the picture then shows how close it was. */
  function attempt(now: number) {
    const previous = sung.at(-1);
    if (voice === null) { steady = []; return; }
    if (previous !== undefined && Math.abs(voice - previous) < MOVED) return;
    if (steady.at(-1) !== voice) steady.push(voice);
    const note = steadyNote(steady, STEADY);
    if (note === null) return;
    sung = [...sung, note]; steady = []; step++;
    if (step < targets.length) return;
    shownAt = now;
    if (sung.every((note, i) => Math.abs(note - targets[i]) <= IN_TUNE)) done++;
  }
  onMount(() => {
    let frame = 0, last = performance.now(), read = 0;
    const context = canvas.getContext("2d")!;
    const tick = (now: number) => {
      frame = requestAnimationFrame(tick);
      const elapsed = Math.min(100, now - last);
      last = now;
      if (paused) return;
      if (playing && now >= toneEnd) playing = false;
      if (now - read >= READ_MS && !shownAt) {
        read = now;
        // The game's own notes must not be mistaken for the singer.
        const midi = playing ? null : smoother.push(microphone.read().midi);
        voice = midi === null ? null : midi - home;
        readings.push({ at: now, note: voice });
        while (readings[0].at < now - SECONDS * 1000) readings.shift();
      }
      if (secret && !playing) attempt(now);
      else if (target !== null && !playing) {
        held = holdNote(held, voice === null ? null : voice - target, IN_TUNE, elapsed, HOLD_MS);
        if (held >= HOLD_MS) {
          step++; held = 0;
          if (step === targets.length) { done++; praiseEnd = now + PRAISE_MS; }
        }
      } else if (praiseEnd && now >= praiseEnd) { praiseEnd = 0; step = 0; }
      const ratio = window.devicePixelRatio || 1, width = canvas.clientWidth, height = canvas.clientHeight;
      if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) { canvas.width = Math.round(width * ratio); canvas.height = Math.round(height * ratio); }
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      drawVoice(context, { width, height, now: shownAt || now, home, readings: secret ? [] : readings, targets, active: target, inTune: inTune && !secret });
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  });
</script>

<div class="practice">
  <div class="game-mode-picker" role="group" aria-label="What to practise">
    {#each KINDS as [id, label]}<button class="arcade-button subtle" class:active={kind === id} aria-pressed={kind === id} onclick={() => choose(id)}>{label}</button>{/each}
  </div>
  <!-- The same notes can be heard from the buttons below. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <canvas bind:this={canvas} class="practice-graph" role="img" aria-label="Your voice over the last six seconds. Tap a note to hear it." onclick={tapRow}></canvas>
  <div class="practice-note" class:in-tune={inTune && !secret}>
    <strong>{nearest === null || secret ? secret ? "?" : "–" : scaleName(nearest)}</strong>
    <span>{secret ? "The line appears when you finish" : nearest === null ? "Tap a line to hear its note" : `${letterName(home + nearest)} · ${midiToHz(home + voice!).toFixed(1)} Hz`}</span>
    {#if kind !== "free"}<span>{done} ✓</span>{/if}
  </div>
  <p class="game-feedback singing-guide" role="status">{advice}</p>
  {#if kind !== "free"}
    <div class="practice-stages" role="group" aria-label="How much help">
      {#each STAGES as [id, label], i}<button class="arcade-button subtle" class:active={stage === id} aria-pressed={stage === id} onclick={() => goTo(id)}>{i + 1}. {label}</button>{/each}
    </div>
    <div class="time-track"><span style={`width:${target === null ? 100 : blind ? step / targets.length * 100 : held / HOLD_MS * 100}%`}></span></div>
    <div class="practice-choices">
      <label>{kind === "note" ? "Note" : "From"}<select bind:value={low} onchange={changed}>{#each { length: kind === "note" ? 13 : 12 }, note}<option value={note}>{scaleName(note)}</option>{/each}</select></label>
      {#if kind === "interval"}
        <label>Interval<select bind:value={size} onchange={changed}>{#each INTERVALS.slice(0, 12 - low) as _, i}<option value={i + 1}>{intervalName(i + 1)} · {scaleName(low + i + 1)}</option>{/each}</select></label>
        <button class="arcade-button subtle" aria-label={falling ? "Going down" : "Going up"} onclick={() => { falling = !falling; changed(); }}>{falling ? "↓" : "↑"}</button>
      {/if}
    </div>
  {/if}
  <div class="practice-anchors" role="group" aria-label="Hear an anchor">
    <button class="arcade-button subtle" onclick={() => play([CONCERT_A - home])}>A 440</button>
    <button class="arcade-button subtle" onclick={() => play([0])}>Do</button>
    <button class="arcade-button subtle" onclick={() => play([0, 4, 7])}>Do Mi Sol</button>
    {#if kind === "interval"}<button class="arcade-button subtle" onclick={() => play(targets.slice(0, 1))}>First note</button>{/if}
  </div>
  <div class="singing-actions">
    {#if kind !== "free"}<button class="arcade-button primary" onclick={hear}>{blind && target === null ? "Try again" : stage === "memory" ? kind === "note" ? standard ? "Start again" : "Hear Do" : "Hear the first" : kind === "note" ? "Hear it" : "Hear both"}</button><button class="arcade-button subtle" onclick={surprise}>Surprise me</button>{/if}
    {#if kind === "free"}<button class="arcade-button subtle" aria-pressed={paused} onclick={() => { paused = !paused; }}>{paused ? "Resume" : "Pause"}</button>{/if}
    <button class="arcade-button subtle" onclick={onExit}>Done</button>
  </div>
</div>
