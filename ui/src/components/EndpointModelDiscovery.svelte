<script lang="ts">
  import { discoverChatModels, type ChatConnection, type EndpointModel } from "../lib/chatModels";
  let { connection, onModels }: {
    connection: ChatConnection;
    onModels: (models: EndpointModel[]) => void;
  } = $props();
  let busy = $state(false);
  let error = $state("");
  let message = $state("");
  async function discover() {
    if (busy) return;
    busy = true; error = ""; message = "";
    const request = $state.snapshot(connection);
    try {
      const models = await discoverChatModels(request);
      if (connection.baseUrl !== request.baseUrl || connection.apiKey !== request.apiKey) {
        error = "The endpoint changed. Find its models again.";
        return;
      }
      onModels(models);
      message = models.length ? `Found ${models.length} models.` : "This endpoint returned no models.";
    } catch (cause) { error = `Could not find models: ${String(cause)}`; }
    finally { busy = false; }
  }
</script>

<div class="endpoint-discovery">
  <button type="button" disabled={busy || !connection.baseUrl.trim()} onclick={discover}>
    {busy ? "Finding models…" : "Find all models"}
  </button>
  {#if message}<span role="status">{message}</span>{/if}
  {#if error}<span role="alert">{error}</span>{/if}
</div>

<style>
  .endpoint-discovery { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin: 8px 0; font-size: 13px; }
  button { font: inherit; color: var(--text-primary); background: var(--bg-primary); border: 1px solid var(--border); border-radius: 5px; padding: 7px 10px; cursor: pointer; }
  button:disabled { opacity: .6; cursor: default; }
  [role="alert"] { color: var(--danger); }
</style>
