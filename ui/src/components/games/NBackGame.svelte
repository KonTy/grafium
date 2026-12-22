<script lang="ts">
  import { onDestroy } from "svelte";
  import { nBackTrials, scoreNBack, type NBackTrial, type NBackResponse } from "../../lib/memoryGames";
  import type { GameProps } from "../../lib/gameRegistry";
  import { playRunComplete } from "../../lib/gameAudio";
  import { press } from "../../lib/pressAction";
  let { records, onScore }: GameProps = $props();
  let n = $state(2);
  let runN = $state(2);
  let root: HTMLDivElement | undefined;
  let phase = $state<"ready" | "running" | "interrupted" | "result">("ready");
  let trials = $state<NBackTrial[]>([]);
  let responses = $state<NBackResponse[]>([]);
  let index = $state(-1);
  let visible = $state(false);
  let error = $state("");
  let starting = $state(false);
  let audio: AudioContext | undefined;
  let tone: OscillatorNode | undefined;
  let advanceTimer: ReturnType<typeof setTimeout> | undefined;
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  let startGeneration = 0;
  const positions = [0, 1, 2, 3, 5, 6, 7, 8];
  const frequencies = [262, 294, 330, 349, 392, 440, 494, 523];
  const recordId = $derived(`nback-${n}`);
  const result = $derived(phase === "result" ? scoreNBack(trials, responses, runN) : null);

  function stop() {
    clearTimeout(advanceTimer); clearTimeout(hideTimer);
    tone?.stop(); tone = undefined; visible = false;
  }
  function interrupt() {
    startGeneration++;
    starting = false;
    if (phase === "running") { stop(); phase = "interrupted"; }
  }
  onDestroy(() => {
    startGeneration++; stop();
    void audio?.close().catch(e => console.error("Could not close game audio", e));
  });
  function sound(value: number) {
    if (!audio || audio.state !== "running") throw new Error("Audio is unavailable. Restart the block after enabling sound.");
    const oscillator = audio.createOscillator(), gain = audio.createGain();
    const now = audio.currentTime;
    oscillator.type = "sine"; oscillator.frequency.value = frequencies[value];
    gain.gain.setValueAtTime(0, now);
    gain.gain.linearRampToValueAtTime(.12, now + .02);
    gain.gain.setValueAtTime(.12, now + .35);
    gain.gain.linearRampToValueAtTime(0, now + .45);
    oscillator.connect(gain); gain.connect(audio.destination);
    oscillator.onended = () => { oscillator.disconnect(); gain.disconnect(); if (tone === oscillator) tone = undefined; };
    tone = oscillator; oscillator.start(now); oscillator.stop(now + .5);
  }
  function advance() {
    if (phase !== "running") return;
    if (index + 1 >= trials.length) {
      stop(); phase = "result";
      const prevBest = records[recordId] ?? 0;
      const scored = scoreNBack(trials, responses, runN);
      onScore(scored.score, recordId);
      playRunComplete(scored.score > prevBest, scored.score >= 75);
      return;
    }
    index++;
    visible = true;
    try { sound(trials[index].tone); }
    catch (e) { error = String(e); console.error("Dual N-back audio failed", e); stop(); phase = "interrupted"; return; }
    hideTimer = setTimeout(() => { visible = false; }, 500);
    advanceTimer = setTimeout(advance, 3000);
  }
  async function start() {
    if (starting) return;
    stop(); error = ""; starting = true;
    const generation = ++startGeneration;
    try {
      audio ??= new AudioContext();
      await audio.resume();
      if (generation !== startGeneration) return;
      if (audio.state !== "running") throw new Error("Enable device audio, then retry.");
      runN = n; trials = nBackTrials(n); responses = trials.map(() => ({ position: false, tone: false }));
      root?.focus();
      index = -1; phase = "running"; advance();
    } catch (e) {
      console.error("Could not start Dual N-back", e);
      error = `Could not start sound: ${String(e)}`;
      phase = "ready";
    } finally { if (generation === startGeneration) starting = false; }
  }
  function respond(channel: keyof NBackResponse) {
    if (phase === "running" && index >= n) responses[index][channel] = true;
  }
  function keydown(event: KeyboardEvent) {
    if (!(event.target instanceof Node) || !root?.contains(event.target)) return;
    if (event.key === "F1") { interrupt(); return; }
    if (phase !== "running" || event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key.toLowerCase() === "a" || event.key.toLowerCase() === "l") {
      respond(event.key.toLowerCase() === "a" ? "position" : "tone");
      event.preventDefault(); event.stopPropagation();
    }
  }
</script>

<svelte:window onblur={interrupt} />
<svelte:document onkeydown={keydown} onvisibilitychange={() => { if (document.hidden) interrupt(); }} />

<div class="arcade-panel memory-panel" bind:this={root} tabindex="-1" role="group" aria-label="Dual N-back controls">
  <div class="game-heading"><div><p class="eyebrow">LISTEN + LOCATE</p><h2>Dual N-back</h2></div><div class="best-badge">Best {n}-back <strong>{records[recordId] ?? 0}%</strong></div></div>
  {#if error}<div class="game-error" role="alert">{error}</div>{/if}
  {#if phase === "ready" || phase === "result"}
    {#if result}
      <div class="game-intro"><span class="game-tag">BLOCK COMPLETE</span><div class="final-score">{result.score}%</div><p>Balanced accuracy · {runN}-back</p></div>
      <table class="game-results"><thead><tr><th>Channel</th><th>Hits</th><th>Misses</th><th>False alarms</th></tr></thead><tbody>
        <tr><th>Position</th><td>{result.position.hits}</td><td>{result.position.misses}</td><td>{result.position.falseAlarms}</td></tr>
        <tr><th>Tone</th><td>{result.tone.hits}</td><td>{result.tone.misses}</td><td>{result.tone.falseAlarms}</td></tr>
      </tbody></table>
    {/if}
    <div class="game-intro">
      <label class="game-select-label">Steps back <select bind:value={n} disabled={starting}>{#each [1, 2, 3, 4] as value}<option value={value}>{value}-back</option>{/each}</select></label>
      <p>Press <strong>Position / A</strong> when the square matches {n} steps ago.<br />Press <strong>Tone / L</strong> when the sound matches {n} steps ago. Both can match.</p>
      <p>Headphones or speakers required. {n} warm-up cues + 20 scored cues, 3 seconds each.</p>
      <button class="arcade-button primary" disabled={starting} onclick={() => { void start(); }}>{starting ? "Enabling sound…" : "Start block"}</button>
    </div>
  {:else if phase === "interrupted"}
    <div class="game-intro"><h3>Block interrupted.</h3><p>No score saved. Restart with fresh cues when you are ready.</p><button class="arcade-button primary" disabled={starting} onclick={() => { void start(); }}>Restart block</button></div>
  {:else}
    <div class="game-stats"><div><span>N</span><strong>{n}</strong></div><div><span>{index < n ? "Warm-up" : "Scored cue"}</span><strong>{index < n ? index + 1 : index - n + 1} / {index < n ? n : 20}</strong></div></div>
    <div class="memory-grid nback-grid" aria-label="Position cue">
      {#each Array.from({ length: 9 }, (_, i) => i) as cell}
        <div class="memory-pad" class:lit={visible && positions[trials[index]?.position] === cell} class:center-pad={cell === 4} aria-label={`${cell === 4 ? "Center" : `Position ${cell + 1}`}${visible && positions[trials[index]?.position] === cell ? ", active" : ""}`}>{cell === 4 ? "+" : ""}</div>
      {/each}
    </div>
    <div class="nback-actions">
      <button class="arcade-button" class:latched={responses[index]?.position} disabled={index < n} aria-pressed={responses[index]?.position ?? false} use:press={() => respond("position")}>Position <kbd>A</kbd></button>
      <button class="arcade-button" class:latched={responses[index]?.tone} disabled={index < n} aria-pressed={responses[index]?.tone ?? false} use:press={() => respond("tone")}>Tone <kbd>L</kbd></button>
    </div>
    <p class="control-hint">{index < n ? "Remember these cues. Matching starts after warm-up." : "Press only for matches. Silence means no match."}</p>
    <button class="arcade-button subtle" onclick={interrupt}>Stop block</button>
  {/if}
</div>
