<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { loadGameRecords, saveGameRecord, type GameRecords } from "../lib/games";
  import { GAME_REGISTRY, type GameDefinition } from "../lib/gameRegistry";
  import { isGameSoundMuted, setGameSoundMuted, playStreakHit, suspendGameAudio } from "../lib/gameAudio";
  import LazyView from "./LazyView.svelte";
  import "./games/games.css";

  let records = $state<GameRecords>({});
  let loading = $state(true);
  let loadError = $state("");
  let saveError = $state("");
  let saving = $state(false);
  let selected = $state<GameDefinition | null>(null);
  let previousBest = $state(0);
  let soundMuted = $state(isGameSoundMuted());
  const pending: GameRecords = {};

  function toggleSound() {
    soundMuted = !soundMuted;
    setGameSoundMuted(soundMuted);
    if (soundMuted) suspendGameAudio();
    else playStreakHit(1);
  }

  async function load() {
    loading = true;
    loadError = "";
    try { records = await loadGameRecords(); }
    catch (error) {
      console.error("Could not load game records", error);
      loadError = `Could not load personal records: ${String(error)}`;
    } finally { loading = false; }
  }
  onMount(() => { void load(); });
  onDestroy(suspendGameAudio);

  async function flushRecords() {
    if (saving) return;
    saving = true;
    saveError = "";
    try {
      let next: [string, number] | undefined;
      while ((next = Object.entries(pending).find(([, score]) => score > 0))) {
        const [game, score] = next;
        const saved = await saveGameRecord(game, score);
        for (const [id, value] of Object.entries(saved)) {
          records[id] = Math.max(records[id] ?? 0, value);
        }
        if (pending[game] <= score) delete pending[game];
      }
    } catch (error) {
      console.error("Could not save game record", error);
      saveError = `Record not saved: ${String(error)}. Keep this tab open and retry.`;
    } finally { saving = false; }
  }
  function record(game: string, score: number) {
    if (score <= (records[game] ?? 0)) return;
    records = { ...records, [game]: score };
    pending[game] = Math.max(pending[game] ?? 0, score);
    void flushRecords();
  }
  function play(game: GameDefinition) {
    previousBest = records[game.recordIds[0]] ?? 0;
    selected = game;
  }
</script>

<svelte:document onvisibilitychange={() => { if (document.hidden) suspendGameAudio(); }} />

<section class="games" data-help-context="games" aria-label="Games">
  <header class="arcade-header">
    <div><p class="eyebrow">YOUR OFFLINE ARCADE</p><h1>Games<span class="title-spark" aria-hidden="true">✦</span></h1></div>
    <div class="arcade-header-actions">
      <button
        class="arcade-button subtle sound-toggle"
        aria-pressed={!soundMuted}
        aria-label={soundMuted ? "Unmute game sounds" : "Mute game sounds"}
        onclick={toggleSound}
      >{soundMuted ? "🔇 Muted" : "🔊 Sound"}</button>
      {#if selected}<button class="arcade-button subtle" onclick={() => { selected = null; suspendGameAudio(); }}>← All games</button>{/if}
    </div>
  </header>
  {#if loadError}<div class="game-error" role="alert">{loadError} <button onclick={() => { void load(); }}>Retry loading</button></div>{/if}
  {#if saveError}<div class="game-error" role="alert">{saveError} <button disabled={saving} onclick={() => { void flushRecords(); }}>Retry saving</button></div>{/if}
  {#if loading}<p role="status">Loading personal records…</p>
  {:else if !loadError}
    {#if selected}
      {@const definition = selected}
      {#key selected.id}
        <LazyView load={selected.load} name={selected.title}>
          {#snippet children(Game)}
            <Game {previousBest} {records} onScore={(score, id) => {
              const recordId = id ?? definition.recordIds[0];
              if (!definition.recordIds.includes(recordId) || !Number.isSafeInteger(score) || score < 0 || score > 0xffffffff) {
                console.error("Invalid game score", recordId, score);
                saveError = "This game returned an invalid score; it was not saved.";
                return;
              }
              record(recordId, score);
            }} />
          {/snippet}
        </LazyView>
      {/key}
    {:else}
      <div class="game-catalog">
        {#each GAME_REGISTRY as game (game.id)}
          <button class="game-cover" style={`--accent:${game.accent}`} onclick={() => play(game)}>
            <div class="cover-art symbol-art" aria-hidden="true"><span>{game.symbol}</span><div class="art-orbit"></div></div>
            <div class="cover-copy"><span class="game-tag">{game.tag}</span><h2>{game.title}</h2><p>{game.description}</p><div class="cover-footer"><span>{game.recordLabel}<strong>{game.recordIds.map(id => records[id] ?? 0).join(" / ")}</strong></span><span class="play-chip">Play →</span></div></div>
          </button>
        {/each}
      </div>
      <p class="arcade-footnote">Local records only. No accounts, ads or downloads. F1 for rules.</p>
    {/if}
  {/if}
</section>
