<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { mediaTrySpeechModel, type SpeechTrial } from "../lib/api";
  import SettingsHelp from "./SettingsHelp.svelte";

  let { models, modelsDir, language, onUse }: {
    models: string[];
    modelsDir: string;
    language: string;
    onUse: (model: string) => void;
  } = $props();

  type Outcome = { model: string; trial?: SpeechTrial; error?: string };

  const isCohere = (model: string) => model.toLowerCase().includes("cohere-transcribe");
  let first = $state("");
  let second = $state("");
  // Start with one of each kind, and recover when a chosen file disappears.
  $effect(() => {
    if (!models.includes(first)) first = models.find((m) => !isCohere(m)) ?? models[0] ?? "";
    if (!models.includes(second) || second === first) {
      second = models.find((m) => m !== first && isCohere(m)) ?? models.find((m) => m !== first) ?? "";
    }
  });

  let running = $state("");
  let fileName = $state("");
  let error = $state("");
  let outcomes = $state<Outcome[]>([]);

  async function compare() {
    error = "";
    let path: string | string[] | null;
    try {
      path = await open({
        multiple: false,
        directory: false,
        title: "Choose Audio or Video to Compare",
        filters: [{
          name: "Video and audio",
          extensions: [
            "webm", "mp4", "mkv", "mov", "avi", "m4v", "flv", "wmv", "mpg", "mpeg", "ts", "3gp",
            "mp3", "m4a", "aac", "wav", "flac", "ogg", "opus",
          ],
        }],
      });
    } catch (e) {
      error = `Could not open the file picker: ${e}`;
      return;
    }
    if (typeof path !== "string") return;
    fileName = path.split(/[\\/]/).pop() ?? path;
    outcomes = [];
    // One at a time: running both together would slow each other down.
    for (const model of [first, second]) {
      running = model;
      try {
        const trial = await mediaTrySpeechModel(path, model, modelsDir || undefined, language || undefined);
        outcomes.push({ model, trial });
      } catch (e) {
        outcomes.push({ model, error: String(e) });
      }
    }
    running = "";
  }

  function speed(trial: SpeechTrial): string {
    const times = trial.audio_seconds / Math.max(trial.seconds, 0.01);
    return `${trial.seconds.toFixed(1)} s for ${Math.round(trial.audio_seconds)} s of audio (${times.toFixed(1)}× real time)`;
  }
</script>

<div class="field-group">
  <div class="help-row">
    <span class="field-label">Compare two models</span>
    <SettingsHelp title="Compare speech models">
      <p>Transcribes the first 5 minutes of a file you choose with both models, one after the other,
        and shows the text and the time each took. Nothing is saved.</p>
      <p>The time includes loading the model. Whisper may use the graphics card; Cohere uses the processor.</p>
    </SettingsHelp>
  </div>
  <div class="browse-row">
    <select bind:value={first} class="field-select" aria-label="First model to compare" disabled={!!running}>
      {#each models as model (model)}<option value={model} disabled={model === second}>{model}</option>{/each}
    </select>
    <select bind:value={second} class="field-select" aria-label="Second model to compare" disabled={!!running}>
      {#each models as model (model)}<option value={model} disabled={model === first}>{model}</option>{/each}
    </select>
    <button type="button" class="browse-btn" onclick={compare} disabled={!!running}>Choose file and compare</button>
  </div>
  <p class="field-hint" role="status">{running ? `Transcribing ${fileName} with ${running}…` : ""}</p>
  {#if error}<p class="field-hint warning">{error}</p>{/if}
  {#if outcomes.length > 0}
    <div class="results">
      {#each outcomes as { model, trial, error } (model)}
        <section aria-label={model}>
          <strong>{model}</strong>
          {#if trial}
            <p class="field-hint">{speed(trial)}</p>
            <div class="text">{trial.text || "No speech found."}</div>
            <button type="button" class="browse-btn" onclick={() => onUse(model)}>Select this model</button>
          {:else}
            <p class="field-hint warning">{error}</p>
          {/if}
        </section>
      {/each}
    </div>
  {/if}
</div>

<style>
  .results {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    font-size: 13px;
    color: var(--text-primary, #fff);
    overflow-wrap: anywhere;
  }

  .text {
    max-height: 260px;
    overflow-y: auto;
    padding: 8px;
    border-radius: 6px;
    background: var(--bg-tertiary, #252535);
    line-height: 1.45;
    user-select: text;
  }

  section .browse-btn {
    align-self: flex-start;
  }
</style>
