<script lang="ts">
  import { onDestroy } from "svelte";
  import type { SingingHost } from "./host";
  import { openMicrophone, type Microphone } from "./microphone";
  import { midiToHz, pitchSmoother } from "./pitch";
  import { chooseDo, HOLD_MS, holdNote, levelRules, nextPhrase, noteName, PHRASE, EXERCISES, songRules, SONGS, songStars, STANDARD_DO, steadyNote, type Anchor, type SingingLevel, type Song } from "./singing";
  import Grasshopper from "./Grasshopper.svelte";
  import PitchMaster from "./PitchMaster.svelte";
  import PitchPractice from "./PitchPractice.svelte";
  import SingingScene, { type SingingAction } from "./SingingScene.svelte";
  let { host }: { host: SingingHost } = $props();
  const DO_KEY = "grafium.games.singing.do", STARS_KEY = "grafium.games.singing.stars", ANCHOR_KEY = "grafium.games.singing.anchor";
  const ANCHORS = [["voice", "My voice"], ["low", "Low C"], ["middle", "Middle C"]] as const;
  const TUNES = [...EXERCISES, ...SONGS];
  const TONE_MS = 650, SETTLE_MS = 180, LEAP_MS = 620, FALL_MS = 850, GRUMPY_MS = 1000, READ_MS = 40;
  /** Longer than this without a time limit means the note was too hard. */
  const STRUGGLE_MS = 12_000;

  let mode = $state<"adventure" | "practice" | "tunes" | "pitch">("adventure");
  const adventure = $derived(mode === "adventure");
  let song = $state.raw<Song | null>(null);
  let phase = $state<"ready" | "tuning" | "playing" | "over" | "listening" | "practice">("ready");
  let own = $state<number | null>(savedDo()), stars = $state.raw<Readonly<Record<string, number>>>(savedStars());
  /** Do follows the player's voice, or is always a standard C so its sound can be memorised. */
  let anchor = $state<Anchor>(savedAnchor());
  const home = $derived(anchor === "voice" ? own : STANDARD_DO[anchor]);
  let opening = $state(false), problem = $state("");
  let level = $state(1), score = $state(0), hops = $state(0), runBest = $state(0);
  let rules = $state.raw<SingingLevel>(levelRules(1));
  /** Every stem so far, and the ones to come. The grasshopper stands on `at`. */
  let path = $state.raw<{ note: number; hidden: boolean }[]>([]), at = $state(0);
  let action = $state<SingingAction>("cue");
  let progress = $state(0), voice = $state<number | null>(null), volume = $state(0);
  let held = $state(0), waited = $state(0), camera = $state(0), message = $state("");
  let helped = false, streak = 0, offs: number[] = [], hold: number[] = [], accuracy = $state(0);
  let actionStart = 0, cueEnd = 0, lastFrame = 0, lastRead = 0, frame = 0;
  let microphone = $state.raw<Microphone>();
  let readings: number[] = [];
  let request = 0, awake: WakeLockSentinel | undefined;
  const smoother = pitchSmoother();

  const recordId = $derived(adventure ? "singing-adventure" : mode === "tunes" ? "singing-songs" : "singing-pitch");
  const starTotal = $derived(TUNES.reduce((sum, { id }) => sum + (stars[id] ?? 0), 0));
  const best = $derived(!adventure || phase === "ready" ? host.records[recordId] ?? 0 : runBest);
  const target = $derived(path[at + 1]);
  const needed = $derived(song?.holdMs ?? HOLD_MS);
  const offBy = $derived(voice === null || !target ? null : voice - target.note);
  const guide = $derived(offBy === null || action !== "listen" ? "" : Math.abs(offBy) <= rules.tolerance ? "Hold it…" : offBy < 0 ? "Higher ↑" : "Lower ↓");

  /** How far off, as a tuner would show it. */
  const cents = $derived(offBy === null || action !== "listen" ? null : Math.round(offBy * 100));
  function savedDo(): number | null {
    const saved = Number(host.storage.get(DO_KEY) ?? NaN);
    return Number.isInteger(saved) && chooseDo(saved) === saved ? saved : null;
  }
  function savedAnchor(): Anchor {
    const saved = host.storage.get(ANCHOR_KEY);
    return saved === "low" || saved === "middle" ? saved : "voice";
  }
  function anchorTo(next: Anchor) { anchor = next; host.storage.set(ANCHOR_KEY, next); }
  function savedStars(): Record<string, number> {
    try {
      const saved: unknown = JSON.parse(host.storage.get(STARS_KEY) ?? "{}");
      return saved && typeof saved === "object" ? Object.fromEntries(Object.entries(saved).filter(([, count]) => [1, 2, 3].includes(count))) : {};
    } catch {
      return {};
    }
  }
  function silence() {
    request++; opening = false;
    cancelAnimationFrame(frame);
    microphone?.close(); microphone = undefined;
    void awake?.release().catch(() => {}); awake = undefined;
    smoother.clear(); voice = null; volume = 0;
  }
  onDestroy(silence);
  /** Singing touches nothing, so the screen would otherwise go dark mid-song. */
  async function stayAwake() {
    const id = request;
    try {
      const lock = await navigator.wakeLock?.request("screen");
      if (id === request) awake = lock; else void lock?.release().catch(() => {});
    } catch { /* The usual screen timeout applies. */ }
  }
  async function backInView(): Promise<boolean> {
    for (let waits = 0; document.hidden && waits < 20; waits++) await new Promise(resolve => setTimeout(resolve, 100));
    return !document.hidden;
  }
  async function listen(): Promise<boolean> {
    const id = ++request;
    problem = ""; opening = true;
    try {
      const opened = await openMicrophone();
      // Android's permission question hides the page for a moment. Anyone who has really left gets no microphone.
      if (id !== request || !await backInView() || id !== request) { opened.close(); return false; }
      microphone = opened;
      void stayAwake();
      return true;
    } catch (error) {
      if (id === request) problem = error instanceof Error ? error.message : String(error);
      return false;
    } finally {
      if (id === request) opening = false;
    }
  }
  function run() { lastFrame = performance.now(); frame = requestAnimationFrame(tick); }
  function hear(now: number, lowest: number): number | null {
    if (now - lastRead < READ_MS || !microphone) return null;
    lastRead = now;
    const heard = microphone.read();
    volume = heard.volume;
    const midi = smoother.push(heard.midi);
    voice = midi === null ? null : midi - lowest;
    return midi;
  }
  function tick(now: number) {
    const elapsed = Math.min(100, now - lastFrame);
    lastFrame = now;
    if (phase === "tuning") tune(now);
    else if (phase === "playing") play(now, elapsed);
    if (microphone) frame = requestAnimationFrame(tick);
  }

  async function tuneVoice() {
    if (!await listen()) return;
    readings = []; own = null; voice = null; phase = "tuning";
    run();
  }
  function tune(now: number) {
    if (now < cueEnd) return;
    const midi = hear(now, 0);
    if (midi === null || home !== null) return;
    readings = [...readings, midi].slice(-20);
    const steady = steadyNote(readings);
    if (steady === null) return;
    own = chooseDo(steady);
    host.storage.set(DO_KEY, String(own));
    cueEnd = now + playNote(0) + SETTLE_MS;
  }
  function playNote(note: number, delay = 0): number {
    host.sound.tone(midiToHz(home! + note), TONE_MS / 1000, delay / 1000);
    return delay + TONE_MS;
  }

  async function start(chosen: Song | null = null) {
    song = chosen;
    if (home === null) { await tuneVoice(); return; }
    if (!microphone && !await listen()) return;
    begin();
  }
  function begin() {
    cancelAnimationFrame(frame);
    if (mode === "practice") { phase = "practice"; return; }
    runBest = host.records[recordId] ?? 0;
    score = 0; hops = 0; streak = 0; offs = []; at = 0; camera = 0; message = "";
    level = adventure ? host.levels.start("singing") : 1;
    if (song) { rules = songRules(song); path = [{ note: song.notes[0], hidden: false }, ...song.notes.map(note => ({ note, hidden: false }))]; }
    else { path = [{ note: 0, hidden: false }]; extend(); }
    phase = "playing";
    run(); cue(performance.now());
  }
  function extend() {
    rules = levelRules(level);
    path = [...path, ...nextPhrase(rules, path.at(-1)!.note).map(note => ({ note, hidden: rules.cue === "phrase" }))];
  }
  /** Plays what the level allows to be heard. The microphone waits so it does not hear the game itself. */
  function cue(now: number) {
    action = "cue"; held = 0; waited = 0; hold = []; helped = false;
    voice = null; smoother.clear();
    const first = !song && at % PHRASE === 0;
    let length = 0;
    if (rules.cue === "note") length = playNote(target.note);
    else if (first && rules.cue === "do") length = playNote(0);
    else if (first) for (const { note } of path.slice(at + 1, at + 1 + PHRASE)) length = playNote(note, length);
    cueEnd = now + length + (length ? SETTLE_MS : 0);
  }
  /** Hearing a note that should come from memory is help, and earns nothing. */
  function hearAgain() {
    if (action !== "listen") return;
    if (rules.cue !== "note") helped = true;
    action = "cue"; held = 0; voice = null; smoother.clear();
    cueEnd = performance.now() + playNote(target.note) + SETTLE_MS;
  }
  function adapt(success: boolean) {
    if (song) return;
    streak = success ? streak + 1 : 0;
    level = host.levels.next("singing", level, success, streak);
    host.levels.remember("singing", level);
  }
  function move(next: typeof action, now: number) { action = next; actionStart = now; progress = 0; voice = null; }
  function play(now: number, elapsed: number) {
    const goal = at + (action === "leap" ? progress : 0);
    camera += (goal - camera) * Math.min(1, elapsed / 160);
    if (action === "cue") { if (now >= cueEnd) { action = "listen"; message = ""; } return; }
    if (action === "leap") {
      progress = Math.min(1, (now - actionStart) / LEAP_MS);
      if (progress === 1) land(now);
      return;
    }
    if (action === "fall") {
      progress = Math.min(1, (now - actionStart) / FALL_MS);
      if (progress === 1) { at++; move("climb", now); }
      return;
    }
    if (action === "climb") { if (now - actionStart >= GRUMPY_MS) advance(now); return; }
    waited += elapsed;
    hear(now, home!);
    held = holdNote(held, offBy, rules.tolerance, elapsed, needed);
    if (offBy !== null && held > 0 && Math.abs(offBy) <= rules.tolerance) hold.push(Math.abs(offBy) * 100);
    if (held >= needed) { reward(); move("leap", now); }
    else if (rules.seconds && waited >= rules.seconds * 1000) miss(now);
  }
  function reward() {
    const cents = hold.length ? hold.reduce((sum, off) => sum + off, 0) / hold.length : 0;
    offs.push(cents); hops++;
    message = cents <= 12 ? "Spot on!" : cents <= 30 ? "Lovely!" : "Got it!";
    if (song || helped) return;
    const points = Math.floor(level) * 10 + Math.max(0, 10 - Math.floor(cents / 5));
    score += points;
    host.saveRecord(score, recordId);
    message += ` +${points}`;
    // Without a time limit, a long search is the sign that the level is too hard.
    adapt(waited < STRUGGLE_MS);
  }
  function miss(now: number) {
    adapt(false); host.sound.miss();
    message = `That was ${noteName(target.note)}.`;
    held = 0; move("fall", now);
  }
  function skip() { if (action === "listen" || action === "cue") miss(performance.now()); }
  function land(now: number) { at++; advance(now); }
  function advance(now: number) {
    if (at === path.length - 1) {
      if (song) { finishSong(); return; }
      extend();
    }
    cue(now);
  }
  function finishSong() {
    accuracy = offs.length ? offs.reduce((sum, off) => sum + off, 0) / offs.length : 100;
    // Skipped notes cost stars too.
    const earned = offs.length < song!.notes.length ? 1 : songStars(accuracy);
    score = earned;
    if (earned > (stars[song!.id] ?? 0)) { stars = { ...stars, [song!.id]: earned }; host.storage.set(STARS_KEY, JSON.stringify(stars)); }
    host.saveRecord(starTotal, recordId);
    silence(); phase = "over"; host.sound.success(earned * 2);
  }
  function finish() {
    silence();
    if (!adventure) { phase = "ready"; return; }
    phase = "over"; host.sound.finished(score > runBest, score > 0);
  }
  /** A microphone left on in the background would be a nasty surprise. */
  function hide() {
    if (!document.hidden || (phase !== "playing" && phase !== "tuning" && phase !== "practice")) return;
    if (phase === "playing" && adventure) finish(); else { silence(); phase = "ready"; }
  }
</script>

<svelte:document onvisibilitychange={hide} />

<div class="arcade-panel singing-panel">
  <div class="game-heading"><div><p class="eyebrow">DO RE MI</p><h2>Singing Grasshopper</h2></div>{#if mode !== "practice"}<div class="best-badge">{mode === "tunes" ? "Stars" : "Previous best"} <strong>{best}</strong></div>{/if}</div>
  {#if phase === "ready"}
    <div class="game-intro">
      <svg class="singing-hero" viewBox="-60 -148 120 154" aria-hidden="true"><path d="M-50 4Q0-4 50 4" stroke="#84d23c" stroke-width="5" stroke-linecap="round" fill="none" /><Grasshopper pose="cheer" /></svg>
      <h3>{mode === "practice" ? "See what you sing." : mode === "pitch" ? "Train your ear." : "Your voice makes him jump."}</h3>
      <div class="game-mode-picker" role="group" aria-label="Game mode">
        {#each [["adventure", "Adventure · endless"], ["practice", "Practice"], ["tunes", "Exercises & songs"], ["pitch", "Pitch Master"]] as const as [id, label]}<button class="arcade-button subtle" class:active={mode === id} aria-pressed={mode === id} disabled={opening} onclick={() => { mode = id; }}>{label}</button>{/each}
      </div>
      <p>{adventure ? "Hear a note, sing it back and hold it. Start with Do and Re; jumps, memory and sharps come as you improve." : mode === "practice" ? "Watch your voice as a line across the notes. Pick a note or an interval, hear it, and sing it as often as you like. No score, no clock." : mode === "pitch" ? "Just listen: which note is higher, which of three is lowest, which note is that? The gaps shrink as your ear sharpens. No singing needed." : `Warm up with an exercise or hop through a tune, as often as you like. Up to three stars for each. ${starTotal} of ${TUNES.length * 3} collected.`}</p>
      {#if host.sound.muted()}<p class="singing-problem">Game sound is muted, so you will not hear the notes. Turn it on above.</p>{/if}
      {#if problem}<p class="singing-problem" role="alert">{problem}</p>{/if}
      {#if adventure}
        <button class="arcade-button primary" disabled={opening} onclick={() => start()}>Start Adventure</button>
      {:else if mode === "practice"}
        <button class="arcade-button primary" disabled={opening} onclick={() => start()}>Start practising</button>
      {:else if mode === "pitch"}
        <button class="arcade-button primary" onclick={() => { phase = "listening"; }}>Start listening</button>
      {:else}
        {#each [["Exercises", EXERCISES], ["Songs", SONGS]] as const as [heading, items]}
          <h4>{heading}</h4>
          <div class="singing-songs">{#each items as item}<button class="arcade-button" disabled={opening} onclick={() => start(item)}><span>{item.title}</span><span aria-label={`${stars[item.id] ?? 0} stars`}>{"★".repeat(stars[item.id] ?? 0)}{"☆".repeat(3 - (stars[item.id] ?? 0))}</span></button>{/each}</div>
        {/each}
      {/if}
      <div class="singing-anchor">
        <span>Do is</span>
        <div role="group" aria-label="Which note is Do">{#each ANCHORS as [id, label]}<button class="arcade-button subtle" class:active={anchor === id} aria-pressed={anchor === id} disabled={opening} onclick={() => anchorTo(id)}>{label}</button>{/each}</div>
        <small>{anchor === "voice" ? "Easiest to sing: the scale starts where your voice is comfortable." : `Standard tuning, A = 440 Hz. Do is always ${anchor === "low" ? "C3, for lower voices" : "C4, for higher voices"}, so you can learn how each note sounds.`}</small>
      </div>
      {#if anchor === "voice" && own !== null && mode !== "pitch"}<button class="arcade-button subtle" disabled={opening} onclick={() => { song = null; void tuneVoice(); }}>Set my Do again</button>{/if}
      {#if mode !== "pitch"}<p class="control-hint">Your voice is only measured while you play. It is never recorded or sent.</p>{/if}
    </div>
  {:else if phase === "practice" && microphone && home !== null}
    <PitchPractice {host} {home} standard={anchor !== "voice"} {microphone} onExit={() => { silence(); phase = "ready"; }} />
  {:else if phase === "listening"}
    <PitchMaster {host} fixedDo={anchor === "voice" ? null : STANDARD_DO.middle} onExit={() => { phase = "ready"; }} />
  {:else if phase === "tuning"}
    <div class="game-intro">
      <svg class="singing-hero" viewBox="-60 -148 120 154" aria-hidden="true"><path d="M-50 4Q0-4 50 4" stroke="#84d23c" stroke-width="5" stroke-linecap="round" fill="none" /><Grasshopper pose="stand" mouth={volume} /></svg>
      {#if home === null}
        <h3>Hum a low, easy note.</h3><p role="status">{voice === null ? "Hold it for about a second. The scale climbs up from there." : "Keep holding…"}</p>
        <button class="arcade-button subtle" onclick={() => { silence(); own = savedDo(); phase = "ready"; }}>Cancel</button>
      {:else}
        <h3>That is your Do.</h3><p role="status">Every other note is counted from it. You can change it at any time.</p>
        <button class="arcade-button primary" onclick={begin}>{song ? song.title : mode === "practice" ? "Start practising" : "Start hopping"}</button> <button class="arcade-button subtle" onclick={() => { own = null; readings = []; smoother.clear(); }}>Try again</button>
      {/if}
    </div>
  {:else if phase === "over"}
    <div class="game-intro">
      {#if song}
        <svg class="singing-hero" viewBox="-60 -148 120 154" aria-hidden="true"><Grasshopper pose="cheer" /></svg><br /><span class="game-tag">WELL SUNG</span><div class="final-score" aria-label={`${score} stars`}>{"★".repeat(score)}{"☆".repeat(3 - score)}</div><h3>{song.title}</h3><p>{offs.length} of {song.notes.length} notes, {Math.round(accuracy)} cents off on average. A semitone is 100.</p>
        <button class="arcade-button primary" disabled={opening} onclick={() => start(song)}>Sing it again</button>
      {:else}
        <span class="game-tag">RUN COMPLETE</span><div class="final-score">{score}</div><h3>{score > runBest ? "New personal best!" : "Well sung."}</h3><p>{hops} {hops === 1 ? "hop" : "hops"}.</p>
        <button class="arcade-button primary" disabled={opening} onclick={() => start()}>Play again</button>
      {/if}
      <button class="arcade-button subtle" onclick={() => { phase = "ready"; }}>{song ? "All exercises" : "Change mode"}</button>
      {#if problem}<p class="singing-problem" role="alert">{problem}</p>{/if}
    </div>
  {:else}
    <div class="singing-title"><h3>{action === "climb" ? noteName(path[at].note) : target?.hidden && action !== "leap" && action !== "fall" ? "?" : noteName(path[at + 1].note)}</h3><p>{song ? `${song.title} · note ${Math.min(at + 1, song.notes.length)} of ${song.notes.length}` : `Level ${Math.floor(level)} · ${rules.title}`}</p></div>
    <SingingScene {path} {at} {action} {progress} {camera} {voice} {volume} {rules} {offBy} held={held / needed} />
    <div class="time-track singing-time" class:idle={!rules.seconds}><span style={`width:${rules.seconds ? Math.max(0, 100 - waited / rules.seconds / 10) : 0}%`}></span></div>
    <p class="game-feedback singing-guide" role="status" aria-live="polite">{action === "cue" && cueEnd ? message || "Listen…" : guide || message || "Now sing it."}</p>
    <div class="game-stats">{#if !song}<div><span>Score</span><strong>{score}</strong></div>{/if}<div><span>Hops</span><strong>{hops}</strong></div><div><span>Tuner, cents</span><strong>{cents === null ? "–" : cents > 0 ? `+${cents}` : cents}</strong></div></div>
    <div class="singing-actions">
      <button class="arcade-button subtle" disabled={action !== "listen"} onclick={hearAgain}>Hear the note</button>
      <button class="arcade-button subtle" disabled={action !== "listen"} onclick={skip}>Skip</button>
      <button class="arcade-button subtle" onclick={finish}>{song ? "Exercises" : "Finish"}</button>
    </div>
  {/if}
</div>
