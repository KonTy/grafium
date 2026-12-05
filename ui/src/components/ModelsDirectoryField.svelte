<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import SettingsHelp from "./SettingsHelp.svelte";

  let { id, value = $bindable(""), helpTitle, onRefresh, children }: {
    id: string;
    value: string;
    helpTitle: string;
    onRefresh: () => void;
    children: import("svelte").Snippet;
  } = $props();

  async function browse() {
    const selected = await open({ directory: true, multiple: false, title: "Choose Models Directory" });
    if (selected && typeof selected === "string") value = selected;
  }
</script>

<div class="field-group">
  <div class="help-row">
    <label class="field-label" for={id}>Models Directory</label>
    <SettingsHelp title={helpTitle}>{@render children()}</SettingsHelp>
  </div>
  <div class="browse-row">
    <input type="text" {id} bind:value class="field-input" placeholder="e.g. ~/Documents/models — shared folder to search for model files" />
    <button type="button" class="browse-btn" onclick={browse}>Browse...</button>
    <button type="button" class="browse-btn" onclick={onRefresh} title="Re-scan this folder">Refresh</button>
  </div>
</div>
