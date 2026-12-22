<script lang="ts">
  import {
    adventureQuestion, advanceReviews, arithmeticQuestion, completeReview, levelLabel, mathLevel,
    questionText, scheduleMissedReview, updateAdventureDifficulty, type AdventureReview, type ArithmeticQuestion,
  } from "../../lib/numberRush";
  import { isNumberRushConfirmEnabled } from "../../lib/gamePreferences";
  import type { GameProps } from "../../lib/gameRegistry";
  import { press } from "../../lib/pressAction";
  import { playLevelUp, playMiss, playRunComplete, playStreakHit } from "../../lib/gameAudio";
  let { records, onScore }: GameProps = $props();
  type Mode = "sprint" | "adventure";
  const RUN_MS = 90_000, MAX_DIGITS = 6, RETRY_PENALTY = 5;
  const confirmAnswer = isNumberRushConfirmEnabled();
  let mode = $state<Mode>("adventure");
  let phase = $state<"ready" | "playing" | "paused" | "over">("ready");
  let score = $state(0), correct = $state(0), mistakes = $state(0), streak = $state(0);
  let remaining = $state(RUN_MS);
  let difficulty = $state(1);
  let question = $state<ArithmeticQuestion>(adventureQuestion(1));
  let isReview = $state(false);
  let reviews = $state<AdventureReview[]>([]);
  let answer = $state("");
  let feedback = $state("");
  let wrong = $state(false);
  let questionMistakes = 0;
  let root: HTMLDivElement | undefined;
  let input: HTMLInputElement | undefined = $state();
  let lastTick = 0;
  let runBest = $state(0);
  const adventure = $derived(mode === "adventure");
  const recordId = $derived(adventure ? "arithmetic-adventure" : "arithmetic");
  const best = $derived(phase === "ready" ? records[recordId] ?? 0 : runBest);
  const level = $derived(adventure ? Math.round(difficulty) : mathLevel(correct));
  const seconds = $derived(Math.ceil(remaining / 1000));

  function finish() {
    phase = "over";
    playRunComplete(score > best, correct >= 5);
  }
  function advanceClock() {
    if (phase !== "playing" || adventure) return;
    const now = performance.now();
    remaining = Math.max(0, remaining - (now - lastTick));
    lastTick = now;
    if (!remaining) finish();
  }
  $effect(() => {
    if (phase !== "playing" || adventure) return;
    lastTick = performance.now();
    const timer = setInterval(advanceClock, 100);
    return () => clearInterval(timer);
  });
  $effect(() => {
    if (phase === "playing") input?.focus();
  });
  function nextQuestion() {
    answer = ""; questionMistakes = 0; wrong = false;
    const due = adventure ? reviews.find(item => item.dueIn === 0) : undefined;
    isReview = due !== undefined;
    question = due?.question ?? (adventure ? adventureQuestion(difficulty) : arithmeticQuestion(level));
  }
  function start() {
    runBest = records[recordId] ?? 0;
    score = 0; correct = 0; mistakes = 0; streak = 0; remaining = RUN_MS;
    difficulty = 1; reviews = []; feedback = "";
    nextQuestion();
    phase = "playing";
  }
  function pause() {
    if (phase !== "playing") return;
    advanceClock();
    if (phase === "playing") phase = "paused";
  }
  function acceptAnswer() {
    const points = level * 10 + Math.min(streak + 1, 10) * 2;
    correct += 1; streak += 1; score += points;
    onScore(score, recordId);
    feedback = `+${points} · ${streak} in a row`;
    if (adventure) {
      difficulty = updateAdventureDifficulty(difficulty, true, streak);
      if (isReview && questionMistakes === 0) {
        reviews = completeReview(reviews, question);
        feedback = `Review recalled · +${points}`;
      }
      reviews = advanceReviews(reviews, question);
    }
    if (!adventure && correct % 5 === 0) {
      playLevelUp(level);
      feedback = `Level ${level} unlocked! ${levelLabel(level)}`;
    } else {
      playStreakHit(streak);
    }
    nextQuestion();
  }
  function rejectAnswer() {
    mistakes += 1; questionMistakes += 1; streak = 0; wrong = true;
    if (adventure) {
      difficulty = updateAdventureDifficulty(difficulty, false, 0);
      if (questionMistakes === 1) reviews = scheduleMissedReview(reviews, question);
    }
    const penalty = questionMistakes > 1 ? RETRY_PENALTY : 0;
    score = Math.max(0, score - penalty);
    feedback = penalty ? `Not ${answer}. Try again · −${penalty} points` : `Not quite ${answer} — try again`;
    answer = "";
    playMiss();
  }
  function submit() {
    if (phase !== "playing" || !answer) return;
    advanceClock();
    if (phase !== "playing") return;
    if (Number(answer) === question.answer) acceptAnswer();
    else rejectAnswer();
  }
  function enter(key: string) {
    if (phase !== "playing") return;
    if (key === "⌫") { answer = answer.slice(0, -1); return; }
    if (answer.length >= MAX_DIGITS) return;
    answer += key;
    if (!confirmAnswer && answer.length >= String(question.answer).length) submit();
  }
  function keydown(event: KeyboardEvent) {
    if (event.key === "F1") { pause(); return; }
    if (phase !== "playing" || event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
    const target = event.target;
    if (target !== document.body && !(target instanceof Node && root?.contains(target))) return;
    if (/^[0-9]$/.test(event.key)) enter(event.key);
    else if (event.key === "Backspace") enter("⌫");
    else if (event.key === "Enter" && !(target instanceof HTMLButtonElement)) submit();
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onblur={pause} />
<svelte:document onkeydown={keydown} onvisibilitychange={() => { if (document.hidden) pause(); }} />

<div class="arcade-panel math-panel" bind:this={root}>
  <div class="game-heading"><div><p class="eyebrow">MENTAL ARITHMETIC</p><h2>Number Rush</h2></div><div class="best-badge">Previous best <strong>{best}</strong></div></div>
  {#if phase === "ready"}
    <div class="game-intro">
      <div class="hero-symbol" aria-hidden="true">×</div><h3>Find your next gear.</h3>
      <div class="math-mode-picker" aria-label="Number Rush mode">
        <button class:active={mode === "adventure"} class="arcade-button subtle" aria-pressed={mode === "adventure"} onclick={() => mode = "adventure"}>Adventure · endless</button>
        <button class:active={mode === "sprint"} class="arcade-button subtle" aria-pressed={mode === "sprint"} onclick={() => mode = "sprint"}>Sprint · 90 seconds</button>
      </div>
      <p>{adventure ? "Difficulty follows your accuracy. Missed calculations return later for review." : "Five correct answers unlock each level before the clock runs out."}</p>
      <button class="arcade-button primary" onclick={start}>{adventure ? "Start Adventure" : "Start 90-second run"}</button>
    </div>
  {:else}
    <div class="game-stats">
      <div><span>Score</span><strong>{score}</strong></div>
      <div><span>Level</span><strong>{level}</strong></div>
      {#if !adventure}<div><span>Time</span><strong class:urgent={seconds <= 10}>{seconds}s</strong></div>{:else}<div><span>Streak</span><strong>{streak}</strong></div>{/if}
      <div><span>{adventure ? "Reviews" : "Mistakes"}</span><strong>{adventure ? reviews.length : mistakes}</strong></div>
    </div>
    {#if !adventure}<div class="time-track" role="progressbar" aria-label="Time remaining" aria-valuenow={seconds} aria-valuemax={90} aria-valuemin={0}><span style={`width:${remaining / 900}%`}></span></div>{/if}
    {#if phase === "over"}
      <div class="game-intro"><span class="game-tag">RUN COMPLETE</span><h3>{score > best ? "A new personal best!" : "Nicely played."}</h3><div class="final-score">{score}</div><p>{correct} correct · {mistakes} mistakes · Level {level}</p><button class="arcade-button primary" onclick={start}>Play again</button></div>
    {:else if phase === "paused"}
      <div class="game-intro"><div class="hero-symbol" aria-hidden="true">Ⅱ</div><h3>Take a breath.</h3><p>{adventure ? "Your run is paused." : "Your timer is paused."}</p><button class="arcade-button primary" onclick={() => { phase = "playing"; }}>Resume</button></div>
    {:else}
      <p class="level-caption">{adventure ? `Difficulty ${difficulty.toFixed(1)}${isReview ? " · Review" : ""}` : levelLabel(level)} <span>· {adventure ? `${reviews.length} to review` : `${correct % 5} / 5 to level up`}</span></p>
      <div class="equation" class:wrong>{questionText(question)}<span>=</span><span class="answer-mark">?</span></div>
      <form class="answer-form" onsubmit={(e) => { e.preventDefault(); submit(); }}>
        <label class="sr-only" for="math-answer">Your answer</label>
        <input id="math-answer" bind:this={input} value={answer} readonly inputmode="none" tabindex="-1" autocomplete="off" aria-label="Current answer" placeholder="Your answer" />
        {#if confirmAnswer}<button class="arcade-button primary" type="submit" use:press={submit} disabled={!answer}>Check →</button>{:else}<span class="auto-answer-hint">Auto-check on</span>{/if}
      </form>
      <p class="game-feedback" class:wrong role="status" aria-live="polite">{feedback || (confirmAnswer ? "Build a streak for bonus points." : "Correct answers advance automatically.")}</p>
      <div class="math-keypad" aria-label="Number keypad">{#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "⌫"] as key}<button aria-label={key === "⌫" ? "Backspace" : key} use:press={() => enter(key)}>{key}</button>{/each}<button class="pause-key" onclick={adventure ? finish : pause}>{adventure ? "Finish" : "Pause"}</button></div>
    {/if}
  {/if}
</div>
