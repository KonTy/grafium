<script lang="ts">
  import { adventurePattern, patternQuestion } from "../../lib/memoryGames";
  import type { GameProps } from "../../lib/gameRegistry";
  import { playMiss, playRunComplete, playStreakHit } from "../../lib/gameAudio";
  import { press } from "../../lib/pressAction";
  import { nextLevel, rememberLevel, startingLevel } from "../../lib/adventure";
  import GameModePicker from "./GameModePicker.svelte";
  let { records, onScore }: GameProps = $props();
  let adventure = $state(true);
  let level = $state(1);
  let round = $state(0), score = $state(0), correct = $state(0), streak = $state(0);
  let question = $state(patternQuestion(0));
  let chosen = $state<number | null>(null);
  let started = $state(false), over = $state(false);
  let runBest = $state(0);
  const recordId = $derived(adventure ? "patterns-adventure" : "patterns");
  const best = $derived(started ? runBest : records[recordId] ?? 0);
  const makeQuestion = () => adventure ? adventurePattern(level) : patternQuestion(round);
  function start() { runBest = records[recordId] ?? 0; level = adventure ? startingLevel("patterns") : 1; round = 0; score = 0; correct = 0; streak = 0; chosen = null; over = false; started = true; question = makeQuestion(); }
  function choose(answer: number) {
    if (chosen !== null || over) return;
    chosen = answer;
    if (answer === question.answer) {
      correct++; streak++; score += adventure ? Math.floor(level) * 10 + Math.min(streak, 10) * 2 : 10 + round * 2; onScore(score, recordId);
      playStreakHit(streak);
    } else {
      streak = 0;
      playMiss();
    }
    if (adventure) {
      level = nextLevel("patterns", level, answer === question.answer, streak);
      rememberLevel("patterns", level);
    }
  }
  function finish() {
    over = true;
    playRunComplete(score > best, correct >= 6);
  }
  function next() {
    if (!adventure && round === 9) { finish(); return; }
    round++; chosen = null; question = makeQuestion();
  }
  const dots = (mask: number) => Array.from({ length: 9 }, (_, i) => i + 1).filter(i => mask & (1 << (i - 1))).join(", ");
</script>

{#snippet tile(mask: number)}
  <span class="pattern-tile" role="img" aria-label={`Dots at positions ${dots(mask)}`}>
    {#each Array.from({ length: 9 }, (_, i) => i) as bit}<span class:dot-on={Boolean(mask & (1 << bit))}></span>{/each}
  </span>
{/snippet}

<div class="arcade-panel pattern-panel">
  <div class="game-heading"><div><p class="eyebrow">FIND THE HIDDEN RULE</p><h2>Pattern Lab</h2></div><div class="best-badge">Previous best <strong>{best}</strong></div></div>
  {#if !started}
    <div class="game-intro"><div class="hero-symbol" aria-hidden="true">∴</div><h3>Spot the connection.</h3><GameModePicker bind:adventure /><p>{adventure ? "Endless puzzles. New rules unlock as you solve them and ease off after misses." : "Ten original puzzles. Number sequences and visual dot patterns."}<br />No timer. Find the intended rule, then see the explanation.</p><button class="arcade-button primary" onclick={start}>Open the lab</button></div>
  {:else if over}
    <div class="game-intro"><span class="game-tag">SESSION COMPLETE</span><h3>{score > best ? "New personal best!" : "Patterns explored."}</h3><div class="final-score">{score}</div><p>{adventure ? `${correct} correct · Level ${level.toFixed(1)}` : `${correct} / 10 correct`}</p><button class="arcade-button primary" onclick={start}>Try new puzzles</button> <button class="arcade-button subtle" onclick={() => { started = false; }}>Change mode</button></div>
  {:else}
    <div class="game-stats"><div><span>Puzzle</span><strong>{adventure ? round + 1 : `${round + 1} / 10`}</strong></div><div><span>Score</span><strong>{score}</strong></div>{#if adventure}<div><span>Level</span><strong>{level.toFixed(1)}</strong></div>{:else}<div><span>Correct</span><strong>{correct}</strong></div>{/if}</div>
    <h3 class="pattern-prompt">{question.prompt}</h3>
    {#if question.kind === "numbers"}
      <div class="number-sequence">{#each question.sequence as value}<span>{value}</span>{/each}<span class="missing">?</span></div>
    {:else}
      <div class="pattern-matrix" role="group" aria-label="Three by three pattern matrix; read rows left to right">{#each question.sequence as mask}{@render tile(mask)}{/each}<span class="pattern-tile missing">?</span></div>
    {/if}
    <div class="pattern-choices" role="group" aria-label="Answer choices">
      {#each question.choices as answer, index}
        <button class="pattern-choice" class:correct={chosen !== null && answer === question.answer} class:incorrect={chosen === answer && answer !== question.answer} disabled={chosen !== null} aria-label={question.kind === "numbers" ? `Answer ${answer}` : `Option ${index + 1}: dots at positions ${dots(answer)}`} use:press={() => choose(answer)}>
          {#if question.kind === "matrix"}{@render tile(answer)}{:else}<strong>{answer}</strong>{/if}
          <span class="choice-marker" aria-hidden="true">{String.fromCharCode(65 + index)}</span>
        </button>
      {/each}
    </div>
    {#if chosen !== null}
      <div class="pattern-explanation" role="status"><strong>{chosen === question.answer ? "That's it!" : "Not this time."}</strong><p>{question.explanation}</p><button class="arcade-button primary" onclick={next}>{!adventure && round === 9 ? "See result" : "Next puzzle"}</button></div>
    {/if}
    {#if adventure}<p class="control-hint"><button class="arcade-button subtle" onclick={finish}>Finish</button></p>{/if}
  {/if}
</div>
