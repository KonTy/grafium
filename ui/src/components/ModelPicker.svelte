<script lang="ts">
  import { onMount } from "svelte";
  import {
    CURRENT_MODEL, choiceFromKey, listModelOptions, loadChoiceKey, optionKey, saveChoiceKey,
    type ModelChoice, type ModelOption,
  } from "../lib/modelChoices";

  let { feature, choice = $bindable(null), disabled = false, label = "Model" }: {
    feature: string;
    choice?: ModelChoice | null;
    disabled?: boolean;
    label?: string;
  } = $props();

  let options = $state<ModelOption[]>([]);
  let key = $state(CURRENT_MODEL);
  let failed = $state(false);

  async function refresh() {
    try {
      options = await listModelOptions();
      failed = false;
    } catch { options = []; failed = true; }
    // A remembered model that is no longer offered falls back to Settings.
    const remembered = loadChoiceKey(feature);
    key = remembered && choiceFromKey(remembered, options) ? remembered : CURRENT_MODEL;
    choice = choiceFromKey(key, options);
  }

  function pick() {
    saveChoiceKey(feature, key);
    choice = choiceFromKey(key, options);
  }

  onMount(refresh);
</script>

<label class="model-picker">
  <span>{label}</span>
  <select bind:value={key} onchange={pick} onfocus={refresh} {disabled} aria-label={label}>
    <option value={CURRENT_MODEL}>Current model (Settings)</option>
    {#each options as o (optionKey(o.choice))}
      <option value={optionKey(o.choice)}>{o.label} — {o.detail}{o.active ? " · in use" : ""}</option>
    {/each}
  </select>
  {#if failed}<small role="status">Could not list models.</small>{/if}
</label>

<style>
  .model-picker { display: flex; align-items: center; gap: 8px; }
  select { flex: 1; min-width: 0; background: var(--bg-secondary); color: var(--text-primary); border: 1px solid var(--border); border-radius: 6px; padding: 5px 8px; font: inherit; }
  small { color: var(--text-muted); }
</style>
