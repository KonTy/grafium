<script lang="ts">
  import { onDestroy } from "svelte";
  import type { SingingHost } from "./host";
  import { describeGap, earGap, earQuestion, type EarQuestion } from "./ear";
  import { midiToHz } from "./pitch";
  import Grasshopper from "./Grasshopper.svelte";
  let { host, fixedDo, onExit }: { host: SingingHost; fixedDo: number | null; onExit: () => void } = $props();
  const RECORD = "singing-pitch", TONE_MS = 600, GAP_MS = 160;
  // One entry per visit; the component is mounted afresh for every run.
  const start = () => host.levels.start("pitch");
  const firstQuestion = () => earQuestion(start(), Math.random, fixedDo);
  let level = $state(start()), score = $state(0), asked = $state(0), right = $state(0);
  let question = $state.raw<EarQuestion>(firstQuestion());
  /** The note sounding now, or -1. */
  let sounding = $state(-1), chosen = $state<number | null>(null), over = $state(false);
  let streak = 0;
  let timers: ReturnType<typeof setTimeout>[] = [];
  const runBest = host.records[RECORD] ?? 0;
  const correct = $derived(chosen === question.answer);
  const middle = $derived((Math.max(...question.notes) + Math.min(...question.notes)) / 2);
  const reach = $derived(Math.max(...question.notes) - middle || 1);
  /** Heights stay level until the answer is given, so nothing gives it away. */
  const height = (note: number) => chosen === null ? 0 : (note - middle) / reach * 34;
  const stand = $derived(question.kind === "three" && chosen !== null ? question.answer : question.notes.length - 1);
  const x = (i: number) => 180 + (i - (question.notes.length - 1) / 2) * 104;

  function hush() { timers.forEach(clearTimeout); timers = []; sounding = -1; }
  onDestroy(hush);
  function listen() {
    hush();
    question.notes.forEach((note, i) => {
      const at = i * (TONE_MS + GAP_MS);
      timers.push(setTimeout(() => { sounding = i; host.sound.tone(midiToHz(note), TONE_MS / 1000, 0); }, at), setTimeout(() => { sounding = -1; }, at + TONE_MS));
    });
  }
  function ask() { chosen = null; question = earQuestion(level, Math.random, fixedDo); listen(); }
  function answer(choice: number) {
    if (chosen !== null) return;
    hush();
    chosen = choice; asked++;
    const success = choice === question.answer;
    streak = success ? streak + 1 : 0;
    if (success) { right++; score += Math.floor(level) * 10; host.saveRecord(score, RECORD); host.sound.success(1); }
    else host.sound.miss();
    level = host.levels.next("pitch", level, success, streak);
    host.levels.remember("pitch", level);
  }
  function finish() { hush(); over = true; host.sound.finished(score > runBest, score > 0); }
  function again() { level = start(); score = 0; asked = 0; right = 0; streak = 0; over = false; ask(); }
  listen();
</script>

{#if over}
  <div class="game-intro"><span class="game-tag">RUN COMPLETE</span><div class="final-score">{score}</div><h3>{score > runBest ? "New personal best!" : "Good listening."}</h3><p>{right} of {asked} right.</p>
    <button class="arcade-button primary" onclick={again}>Play again</button> <button class="arcade-button subtle" onclick={onExit}>Change mode</button></div>
{:else}
  <div class="singing-title"><h3>Pitch Master</h3><p>Level {Math.floor(level)} · notes about {describeGap(earGap(level))} apart</p></div>
  <svg class="singing-scene pitch-scene" viewBox="0 0 360 250" role="img" aria-label={sounding < 0 ? "Notes on grass stems" : `Playing note ${sounding + 1}`}>
    <defs><linearGradient id="pitch-sky" x2="0" y2="1"><stop stop-color="#0d3a4c" /><stop offset=".7" stop-color="#2f8a5a" /><stop offset="1" stop-color="#a5b94a" /></linearGradient></defs>
    <rect width="360" height="250" fill="url(#pitch-sky)" /><path d="M0 226Q180 212 360 226V250H0Z" fill="#8ccb42" />
    {#each question.notes as note, i}
      <g>
        <path class="pitch-stem" d={`M${x(i)} 230V${180 - height(note)}`} stroke="#2f7f35" stroke-width="6" stroke-linecap="round" />
        <g class="pitch-stem" style={`transform:translate(${x(i)}px,${180 - height(note)}px)`}>
          <path d="M-32 1Q0-4 32 1Q0 14-32 1Z" fill={sounding === i ? "#ffe13b" : "#6cbf3f"} />
          {#if sounding === i}<circle r="22" fill="none" stroke="#ffe13b" stroke-width="3" opacity=".7" /><text y="-28" text-anchor="middle" font-size="26" fill="#ffe13b">♪</text>{/if}
          <text y="28" text-anchor="middle" fill="#fff" stroke="#123" stroke-width="4" paint-order="stroke" font-size="15" font-weight="800">{question.kind === "name" && i === 0 ? "Do" : i + 1}</text>
        </g>
      </g>
    {/each}
    <g class="pitch-stem" style={`transform:translate(${chosen === null ? 30 : x(stand)}px,${chosen === null ? 226 : 180 - height(question.notes[stand])}px)`}><g transform="scale(.72)"><Grasshopper pose={chosen === null ? "stand" : correct ? "cheer" : "grumpy"} look={-0.4} /></g></g>
  </svg>
  <p class="game-feedback singing-guide" role="status" aria-live="polite">{chosen === null ? question.prompt : `${correct ? "Yes!" : "Not quite."} ${question.explanation}`}</p>
  <div class="pitch-answers">
    {#each question.choices as choice, i}<button class="arcade-button" class:right={chosen !== null && i === question.answer} class:wrong={chosen === i && !correct} disabled={chosen !== null} onclick={() => answer(i)}>{choice}</button>{/each}
  </div>
  <div class="game-stats"><div><span>Score</span><strong>{score}</strong></div><div><span>Right</span><strong>{right} / {asked}</strong></div></div>
  <div class="singing-actions">
    <button class="arcade-button subtle" onclick={listen}>Hear again</button>
    {#if chosen !== null}<button class="arcade-button primary" onclick={ask}>Next</button>{/if}
    <button class="arcade-button subtle" onclick={finish}>Finish</button>
  </div>
{/if}
