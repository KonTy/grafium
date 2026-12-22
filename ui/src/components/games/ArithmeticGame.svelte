<script lang="ts">
  import { arithmeticQuestion, adventureQuestion, adventureQuestionKey, updateAdventureDifficulty, scheduleAdventureReview, advanceAdventureReviews, mathLevel, levelLabel, type AdventureQuestion, type AdventureReview } from "../../lib/games";
  import { isNumberRushConfirmEnabled } from "../../lib/gamePreferences";
  import { press } from "../../lib/pressAction";
  import { playLevelUp, playMiss, playRunComplete, playStreakHit } from "../../lib/gameAudio";
  let { previousBest, onScore }: { previousBest: number; onScore: (score: number) => void } = $props();
  type Mode = "sprint" | "adventure";
  let mode = $state<Mode>("adventure");
  let phase = $state<"ready" | "playing" | "paused" | "over">("ready");
  let score = $state(0), correct = $state(0), mistakes = $state(0), streak = $state(0);
  let remaining = $state(90_000);
  let question = $state<AdventureQuestion>({ ...adventureQuestion(1), difficulty: 1, isReview: false });
  let difficulty = $state(1);
  let reviews = $state<AdventureReview[]>([]);
  let reviewedCorrect = $state(false);
  let answer = $state("");
  let feedback = $state("");
  let wrong = $state(false);
  let questionMistakes = $state(0);
  let confirmAnswer = $state(isNumberRushConfirmEnabled());
  let input: HTMLInputElement | undefined = $state();
  let lastTick = 0;
  let runBest = $state<number | null>(null);
  const best = $derived(runBest ?? previousBest);
  const level = $derived(mode === "adventure" ? Math.max(1, Math.round(difficulty)) : mathLevel(correct));
  const seconds = $derived(Math.ceil(remaining / 1000));
  const displayExpression = $derived(question.expression ?? `${question.left} ${question.operation} ${question.right}`);

  function advanceClock() {
    if (phase !== "playing" || mode === "adventure") return;
    const now = performance.now();
    remaining = Math.max(0, remaining - (now - lastTick));
    lastTick = now;
    if (!remaining) { phase = "over"; feedback = "Time!"; playRunComplete(score > best, correct >= 5); }
  }
  $effect(() => {
    if (phase !== "playing" || mode === "adventure") return;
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
  function freshQuestion(review = false): AdventureQuestion {
    const due = reviews.find(item => item.dueIn === 0);
    if (review && due) return { ...due.question, difficulty, isReview: true };
    return { ...(mode === "adventure" ? adventureQuestion(difficulty) : arithmeticQuestion(1)), difficulty, isReview: false };
  }
  function start(nextMode = mode) {
    mode = nextMode;
    runBest = Math.max(best, score);
    score = 0; correct = 0; mistakes = 0; streak = 0; remaining = 90_000;
    difficulty = 1; reviews = []; reviewedCorrect = false;
    answer = ""; feedback = ""; wrong = false; questionMistakes = 0;
    question = freshQuestion(); phase = "playing"; lastTick = performance.now();
  }
  function pause() {
    if (phase !== "playing") return;
    advanceClock();
    if (phase === "playing") phase = "paused";
  }
  function next() {
    answer = ""; questionMistakes = 0; wrong = false; reviewedCorrect = false;
    reviews = advanceAdventureReviews(reviews);
    question = freshQuestion(mode === "adventure");
  }
  function submit() {
    if (phase !== "playing" || !/^\d+$/.test(answer)) return;
    advanceClock();
    if (mode === "sprint" && remaining === 0) return;
    if (Number(answer) === question.answer) {
      correct += 1; streak += 1;
      if (mode === "adventure") {
        difficulty = updateAdventureDifficulty(difficulty, true, streak);
        if (question.isReview && !wrong) {
          reviews = reviews.filter(item => adventureQuestionKey(item.question) !== adventureQuestionKey(question));
          reviewedCorrect = true;
        }
      }
      const points = (mode === "adventure" ? level : mathLevel(correct - 1)) * 10 + Math.min(streak, 10) * 2;
      score += points; onScore(score);
      wrong = false;
      if (mode === "adventure" && reviewedCorrect) {
        playStreakHit(streak);
        feedback = `Review cleared · +${points}`;
      } else if (mode === "sprint" && correct % 5 === 0) {
        playLevelUp(level);
        feedback = `Level ${level} unlocked! ${levelLabel(level)}`;
      } else {
        playStreakHit(streak);
        feedback = `+${points} · ${streak} in a row`;
      }
      next();
    } else {
      mistakes += 1; questionMistakes += 1; streak = 0; wrong = true;
      if (mode === "adventure") {
        difficulty = updateAdventureDifficulty(difficulty, false, 0);
        reviews = scheduleAdventureReview(reviews, question);
      }
      const penalty = questionMistakes >= 2 ? 5 : 0;
      score = Math.max(0, score - penalty);
      feedback = penalty ? `Try again · −${penalty} points` : "Not quite — try again";
      answer = "";
      playMiss();
      input?.focus();
    }
  }
  function answerChanged(value: string) {
    answer = value.replace(/\D/g, "").slice(0, 6);
    value = answer;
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
    <div class="game-intro">
      <div class="hero-symbol" aria-hidden="true">×</div><h3>Find your next gear.</h3>
      <div class="math-mode-picker" aria-label="Number Rush mode">
        <button class:active={mode === "adventure"} class="arcade-button subtle" aria-pressed={mode === "adventure"} onclick={() => mode = "adventure"}>Adventure · endless</button>
        <button class:active={mode === "sprint"} class="arcade-button subtle" aria-pressed={mode === "sprint"} onclick={() => mode = "sprint"}>Sprint · 90 seconds</button>
      </div>
      <p>{mode === "adventure" ? "Difficulty follows your accuracy. Missed calculations return later for review." : "Five correct answers unlock each level before the clock runs out."}</p>
      <button class="arcade-button primary" onclick={() => start(mode)}>{mode === "adventure" ? "Start Adventure" : "Start 90-second run"}</button>
    </div>
  {:else}
    <div class="game-stats">
      <div><span>Score</span><strong>{score}</strong></div>
      <div><span>Level</span><strong>{level}</strong></div>
      {#if mode === "sprint"}<div><span>Time</span><strong class:urgent={seconds <= 10}>{seconds}s</strong></div>{:else}<div><span>Tier</span><strong>{level} / 12</strong></div>{/if}
      <div><span>{mode === "adventure" ? "Reviews" : "Mistakes"}</span><strong>{mode === "adventure" ? reviews.length : mistakes}</strong></div>
    </div>
    {#if mode === "sprint"}<div class="time-track" role="progressbar" aria-label="Time remaining" aria-valuenow={seconds} aria-valuemax={90} aria-valuemin={0}><span style={`width:${remaining / 900}%`}></span></div>{/if}
    {#if phase === "over"}
      <div class="game-intro"><span class="game-tag">RUN COMPLETE</span><h3>{score > best ? "A new personal best!" : "Nicely played."}</h3><div class="final-score">{score}</div><p>{correct} correct · {mistakes} mistakes · Level {level}</p>{#if wrong}<p>{feedback}</p>{/if}<button class="arcade-button primary" onclick={() => start(mode)}>Play again</button></div>
    {:else if phase === "paused"}
      <div class="game-intro"><div class="hero-symbol" aria-hidden="true">Ⅱ</div><h3>Take a breath.</h3><p>Your timer is paused.</p><button class="arcade-button primary" onclick={() => { lastTick = performance.now(); phase = "playing"; }}>Resume</button></div>
    {:else}
      <p class="level-caption">{mode === "adventure" ? `Difficulty ${difficulty.toFixed(1)}${question.isReview ? " · Review" : ""}` : levelLabel(level)} <span>· {mode === "adventure" ? `${reviews.length} due later` : `${correct % 5} / 5 to level up`}</span></p>
      <div class="equation" class:wrong>{displayExpression}<span>=</span><span class="answer-mark">?</span></div>
      <form class="answer-form" onsubmit={(e) => { e.preventDefault(); submit(); }}>
        <label class="sr-only" for="math-answer">Your answer</label>
        <input id="math-answer" bind:this={input} value={answer} readonly inputmode="none" tabindex="-1" autocomplete="off" maxlength="6" aria-label="Current answer" placeholder="Your answer" />
        {#if confirmAnswer}<button class="arcade-button primary" type="submit" use:press={submit} disabled={!/^\d+$/.test(answer)}>Check →</button>{:else}<span class="auto-answer-hint">Auto-check on</span>{/if}
      </form>
      <p class="game-feedback" class:wrong role="status" aria-live="polite">{feedback || (confirmAnswer ? "Build a streak for bonus points." : "Correct answers advance automatically.")}</p>
      <div class="math-keypad" aria-label="Number keypad">{#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "⌫"] as key}<button aria-label={key === "⌫" ? "Backspace" : key} use:press={() => keypad(key)}>{key}</button>{/each}<button class="pause-key" onclick={() => { if (mode === "adventure") phase = "over"; else pause(); }}>{mode === "adventure" ? "Finish" : "Pause"}</button></div>
    {/if}
  {/if}
</div>
