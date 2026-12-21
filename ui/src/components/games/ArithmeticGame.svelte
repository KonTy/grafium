<script lang="ts">
  import { arithmeticQuestion, mathLevel, levelLabel } from "../../lib/games";
  import { isNumberRushConfirmEnabled } from "../../lib/gamePreferences";
  import { playLevelUp, playMiss, playRunComplete, playStreakHit } from "../../lib/gameAudio";
  let { previousBest, onScore }: { previousBest: number; onScore: (score: number) => void } = $props();
  let phase = $state<"ready" | "playing" | "paused" | "over">("ready");
  let score = $state(0), correct = $state(0), mistakes = $state(0), streak = $state(0);
  let remaining = $state(90_000);
  let question = $state(arithmeticQuestion(1));
  let answer = $state("");
  let feedback = $state("");
  let wrong = $state(false);
  let questionMistakes = $state(0);
  let confirmAnswer = $state(isNumberRushConfirmEnabled());
  let input: HTMLInputElement | undefined = $state();
  let lastTick = 0;
  let runBest = $state<number | null>(null);
  const best = $derived(runBest ?? previousBest);
  const level = $derived(mathLevel(correct));
  const seconds = $derived(Math.ceil(remaining / 1000));

  function advanceClock() {
    if (phase !== "playing") return;
    const now = performance.now();
    remaining = Math.max(0, remaining - (now - lastTick));
    lastTick = now;
    if (!remaining) { phase = "over"; feedback = "Time!"; playRunComplete(score > best, correct >= 5); }
  }
  $effect(() => {
    if (phase !== "playing") return;
    lastTick = performance.now();
    const timer = setInterval(advanceClock, 100);
    return () => clearInterval(timer);
  });
  $effect(() => {
    if (phase === "playing") input?.focus();
  });
  $effect(() => {
    const refresh = () => { confirmAnswer = isNumberRushConfirmEnabled(); };
    window.addEventListener("grafium-number-rush-confirm", refresh);
    return () => window.removeEventListener("grafium-number-rush-confirm", refresh);
  });
  function start() {
    runBest = Math.max(best, score);
    score = 0; correct = 0; mistakes = 0; streak = 0; remaining = 90_000;
    answer = ""; feedback = ""; wrong = false; questionMistakes = 0;
    question = arithmeticQuestion(1); phase = "playing"; lastTick = performance.now();
  }
  function pause() {
    if (phase !== "playing") return;
    advanceClock();
    if (phase === "playing") phase = "paused";
  }
  function next() { answer = ""; questionMistakes = 0; wrong = false; question = arithmeticQuestion(level); }
  function submit() {
    if (phase !== "playing" || !/^\d+$/.test(answer)) return;
    advanceClock();
    if (remaining === 0) return;
    if (Number(answer) === question.answer) {
      correct += 1; streak += 1;
      const points = mathLevel(correct - 1) * 10 + Math.min(streak, 10) * 2;
      score += points; onScore(score);
      wrong = false;
      if (correct % 5 === 0) {
        playLevelUp(level);
        feedback = `Level ${level} unlocked! ${levelLabel(level)}`;
      } else {
        playStreakHit(streak);
        feedback = `+${points} · ${streak} in a row`;
      }
      next();
    } else {
      mistakes += 1; questionMistakes += 1; streak = 0; wrong = true;
      const penalty = questionMistakes >= 2 ? 5 : 0;
      score = Math.max(0, score - penalty);
      feedback = penalty ? `Try again · −${penalty} points` : "Not quite — try again";
      playMiss();
      input?.select();
    }
  }
  function answerChanged(value: string) {
    answer = value;
    if (!confirmAnswer && /^\d+$/.test(value) && Number(value) === question.answer) {
      submit();
      if (input) input.value = "";
    }
  }
  function keypad(key: string) {
    if (phase !== "playing") return;
    if (key === "⌫") answer = answer.slice(0, -1);
    else if (answer.length < 6) answer += key;
    answerChanged(answer);
    input?.focus();
  }
</script>

<svelte:window onblur={pause} onkeydown={e => { if (e.key === "F1") pause(); }} />
<svelte:document onvisibilitychange={() => { if (document.hidden) pause(); }} />

<div class="arcade-panel math-panel">
  <div class="game-heading"><div><p class="eyebrow">MENTAL ARITHMETIC</p><h2>Number Rush</h2></div><div class="best-badge">Previous best <strong>{best}</strong></div></div>
  {#if phase === "ready"}
    <div class="game-intro"><div class="hero-symbol" aria-hidden="true">×</div><h3>Find your next gear.</h3><p>Addition → subtraction → multiplication → division → mixed.</p><p>Five correct answers unlock each level. Keep trying until the clock runs out.</p><button class="arcade-button primary" onclick={start}>Start 90-second run</button></div>
  {:else}
    <div class="game-stats">
      <div><span>Score</span><strong>{score}</strong></div>
      <div><span>Level</span><strong>{level}</strong></div>
      <div><span>Time</span><strong class:urgent={seconds <= 10}>{seconds}s</strong></div>
      <div><span>Mistakes</span><strong>{mistakes}</strong></div>
    </div>
    <div class="time-track" role="progressbar" aria-label="Time remaining" aria-valuenow={seconds} aria-valuemax={90} aria-valuemin={0}><span style={`width:${remaining / 900}%`}></span></div>
    {#if phase === "over"}
      <div class="game-intro"><span class="game-tag">RUN COMPLETE</span><h3>{score > best ? "A new personal best!" : "Nicely played."}</h3><div class="final-score">{score}</div><p>{correct} correct · {mistakes} mistakes · Level {level}</p>{#if wrong}<p>{feedback}</p>{/if}<button class="arcade-button primary" onclick={start}>Play again</button></div>
    {:else if phase === "paused"}
      <div class="game-intro"><div class="hero-symbol" aria-hidden="true">Ⅱ</div><h3>Take a breath.</h3><p>Your timer is paused.</p><button class="arcade-button primary" onclick={() => { lastTick = performance.now(); phase = "playing"; }}>Resume</button></div>
    {:else}
      <p class="level-caption">{levelLabel(level)} <span>· {correct % 5} / 5 to level up</span></p>
      <div class="equation" class:wrong>{question.left}<span>{question.operation}</span>{question.right}<span>=</span><span class="answer-mark">?</span></div>
      <form class="answer-form" onsubmit={(e) => { e.preventDefault(); submit(); }}>
        <label class="sr-only" for="math-answer">Your answer</label>
        <input id="math-answer" bind:this={input} value={answer} oninput={(event) => answerChanged((event.currentTarget as HTMLInputElement).value)} inputmode="numeric" autocomplete="off" maxlength="6" placeholder="Your answer" />
        {#if confirmAnswer}<button class="arcade-button primary" type="submit" disabled={!/^\d+$/.test(answer)}>Check →</button>{:else}<span class="auto-answer-hint">Auto-check on</span>{/if}
      </form>
      <p class="game-feedback" class:wrong role="status" aria-live="polite">{feedback || (confirmAnswer ? "Build a streak for bonus points." : "Correct answers advance automatically.")}</p>
      <div class="math-keypad" aria-label="Number keypad">{#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "⌫"] as key}<button aria-label={key === "⌫" ? "Backspace" : key} onclick={() => keypad(key)}>{key}</button>{/each}<button class="pause-key" onclick={pause}>Pause</button></div>
    {/if}
  {/if}
</div>
