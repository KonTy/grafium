<script lang="ts">
  import { patternQuestion } from "../../lib/memoryGames";
  import type { GameProps } from "../../lib/gameRegistry";
  import { playMiss, playRunComplete, playStreakHit } from "../../lib/gameAudio";
  import { press } from "../../lib/pressAction";
  let { previousBest, onScore }: GameProps = $props();
  let round = $state(0), score = $state(0), correct = $state(0), streak = $state(0);
  let question = $state(patternQuestion(0));
  let chosen = $state<number | null>(null);
  let started = $state(false), over = $state(false);
  let runBest = $state<number | null>(null);
  const best = $derived(runBest ?? previousBest);
  function start() { runBest = Math.max(best, score); round = 0; score = 0; correct = 0; streak = 0; chosen = null; over = false; started = true; question = patternQuestion(0); }
  function choose(answer: number) {
    if (chosen !== null || over) return;
    chosen = answer;
    if (answer === question.answer) {
      correct++; streak++; score += 10 + round * 2; onScore(score);
      playStreakHit(streak);
    } else {
      streak = 0;
      playMiss();
    }
  }
  function next() {
    if (round === 9) {
      over = true;
      playRunComplete(score > best, correct >= 6);
      return;
    }
    round++; chosen = null; question = patternQuestion(round);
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
    <div class="game-intro"><div class="hero-symbol" aria-hidden="true">∴</div><h3>Spot the connection.</h3><p>Ten original puzzles. Number sequences and visual dot patterns.<br />No timer. Find the intended rule, then see the explanation.</p><button class="arcade-button primary" onclick={start}>Open the lab</button></div>
  {:else if over}
    <div class="game-intro"><span class="game-tag">SESSION COMPLETE</span><h3>{score > best ? "New personal best!" : "Patterns explored."}</h3><div class="final-score">{score}</div><p>{correct} / 10 correct</p><button class="arcade-button primary" onclick={start}>Try new puzzles</button></div>
  {:else}
    <div class="game-stats"><div><span>Puzzle</span><strong>{round + 1} / 10</strong></div><div><span>Score</span><strong>{score}</strong></div><div><span>Correct</span><strong>{correct}</strong></div></div>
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
      <div class="pattern-explanation" role="status"><strong>{chosen === question.answer ? "That's it!" : "Not this time."}</strong><p>{question.explanation}</p><button class="arcade-button primary" onclick={next}>{round === 9 ? "See result" : "Next puzzle"}</button></div>
    {/if}
  {/if}
</div>
