<script lang="ts">
  import SettingsHelp from "./SettingsHelp.svelte";
  import EndpointModelDiscovery from "./EndpointModelDiscovery.svelte";
  import {
    chatModelSettings, saveChatModelSettings, modelSelectionValue, parseModelSelection, selectedEndpointModel,
    type ChatModelSettings, type ChatConnection, type EndpointModel,
  } from "../lib/chatModels";

  let settings = $state<ChatModelSettings>({ connections: [], defaultModel: null });
  let catalogs = $state<Record<string, EndpointModel[]>>({});
  let loading = $state(true);
  let loaded = $state(false);
  let busy = $state(false);
  let error = $state("");
  let message = $state("");
  $effect(() => {
    let disposed = false;
    void chatModelSettings().then(value => {
      if (disposed) return;
      catalogs = Object.fromEntries(value.connections.map(connection => [connection.id, connection.models]));
      settings = value;
      loaded = true;
    }).catch(cause => { if (!disposed) error = `Could not load Chat models: ${String(cause)}`; })
      .finally(() => { if (!disposed) loading = false; });
    return () => { disposed = true; };
  });

  function defaultValue() {
    return settings.defaultLoadedConnectionId
      ? `loaded:${settings.defaultLoadedConnectionId}` : modelSelectionValue(settings.defaultModel);
  }

  export async function useConnection(connection: ChatConnection) {
    if (!loaded || busy) throw new Error("Wait for Chat settings to finish loading or saving.");
    const existing = settings.connections.find(value => value.baseUrl.replace(/\/+$/, "") === connection.baseUrl.replace(/\/+$/, ""));
    const saved = { ...connection, id: existing?.id || crypto.randomUUID(), name: existing?.name || connection.name };
    settings.connections = [...settings.connections.filter(value => value.id !== saved.id), saved];
    catalogs = { ...catalogs, [saved.id]: saved.models };
    if (saved.models.some(model => model.owned_by === "spark-model-gateway")) {
      settings.defaultLoadedConnectionId = saved.id; settings.defaultModel = null;
    }
    if (!await save()) throw new Error(error);
  }

  async function save(): Promise<boolean> {
    if (busy) return false;
    busy = true; error = ""; message = "";
    try {
      await saveChatModelSettings($state.snapshot(settings));
      message = "Chat models saved. Existing conversations keep their selection.";
      return true;
    } catch (cause) { error = `Could not save Chat models: ${String(cause)}`; return false; }
    finally { busy = false; }
  }
</script>

<section class="chat-model-settings" aria-label="Chat model connections">
  <header>
    <h4>Chat model connections</h4>
    <SettingsHelp title="Chat models and discovery">
      <p>Add an OpenAI-compatible base URL ending in /v1 and an optional API key. Discovery only reads the model catalog; it never loads a model or sends notes.</p>
      <p>Enable the models you want in Chat, then save. Choose a model beside the prompt for each conversation. The default below applies to new conversations only. Indexing, embeddings, transcription, and other AI defaults below are unchanged.</p>
      <p>Use currently loaded model reads Spark readiness once for a new chat, then pins that choice. If no enabled model is ready, choose a model explicitly. Reservation checks remain server-owned; status does not grant permission to replace another user's model.</p>
      <p>Questions go to the selected endpoint with the context shown in Chat. There is no fallback to another model. A cold server may take several minutes to load. Private Library context requires an on-device model.</p>
      <p>Spark reservations are per conversation. Use Release reservation beside the prompt when finished; it never releases another conversation. Other sessions may need to release their reservations before you can switch models.</p>
    </SettingsHelp>
  </header>
  <p>Enter an endpoint URL, find its models, then save. Choose a model beside any Chat prompt.</p>
  {#if loading}<p role="status">Loading Chat models…</p>
  {:else}
    {#each settings.connections as connection (connection.id)}
      <fieldset disabled={busy}>
        <legend>{connection.name || "New connection"}</legend>
        <label>Name <input aria-label="Connection name" bind:value={connection.name} /></label>
        <label>Base URL <input aria-label="Connection base URL" type="url" placeholder="http://your-server:8000/v1" bind:value={connection.baseUrl} /></label>
        <label>API key (optional) <input aria-label="Connection API key" type="password" autocomplete="off" bind:value={connection.apiKey} /></label>
        <EndpointModelDiscovery {connection} onModels={models => {
          catalogs = { ...catalogs, [connection.id]: models };
          connection.models = models;
          if (!settings.defaultModel && !settings.defaultLoadedConnectionId
            && models.some(model => model.owned_by === "spark-model-gateway")) settings.defaultLoadedConnectionId = connection.id;
        }} />
        <div class="actions">
          <button type="button" onclick={() => { settings.connections = settings.connections.filter(value => value.id !== connection.id); }}>Remove connection</button>
        </div>
        {#if catalogs[connection.id]?.length}
          <div class="actions">
            <button type="button" onclick={() => { connection.models = [...catalogs[connection.id]]; }}>Enable all</button>
            <span>{connection.models.length} enabled</span>
          </div>
          <div class="model-list">
            {#each catalogs[connection.id] as model (model.id)}
              <label class="model">
                <input type="checkbox" checked={connection.models.some(value => value.id === model.id)}
                  onchange={event => {
                    connection.models = event.currentTarget.checked
                      ? [...connection.models.filter(value => value.id !== model.id), model]
                      : connection.models.filter(value => value.id !== model.id);
                  }} />
                <span>{model.name || model.id}{#if model.name && model.name !== model.id}<small>{model.id}</small>{/if}</span>
              </label>
            {/each}
          </div>
        {/if}
      </fieldset>
    {/each}
    <div class="actions">
      <button type="button" disabled={busy || !loaded} onclick={() => {
        settings.connections.push({ id: crypto.randomUUID(), name: "", baseUrl: "", apiKey: "", models: [] });
      }}>Add connection</button>
    </div>
    <label>Default for new chats
      <select aria-label="Default Chat model" disabled={busy || !loaded} value={defaultValue()}
        onchange={event => {
          const value = event.currentTarget.value;
          settings.defaultLoadedConnectionId = value.startsWith("loaded:") ? value.slice(7) : null;
          settings.defaultModel = settings.defaultLoadedConnectionId ? null : parseModelSelection(value);
        }}>
        <option value="">Local or Cloud model set above</option>
        {#if settings.defaultModel && !selectedEndpointModel(settings, settings.defaultModel)}
          <option value={modelSelectionValue(settings.defaultModel)}>Unavailable default — choose another model</option>
        {/if}
        {#if settings.defaultLoadedConnectionId && !settings.connections.some(connection => connection.id === settings.defaultLoadedConnectionId)}
          <option value={`loaded:${settings.defaultLoadedConnectionId}`}>Unavailable loaded-model default — choose a connection</option>
        {/if}
        {#each settings.connections as connection (connection.id)}
          <optgroup label={`Network — ${connection.name || "New connection"}`}>
            {#if connection.models.some(model => model.owned_by === "spark-model-gateway")}
              <option value={`loaded:${connection.id}`}>Use currently loaded model — {connection.name}</option>
            {/if}
            {#each connection.models as model (model.id)}
              <option value={modelSelectionValue({ connectionId: connection.id, modelId: model.id })}>{model.name || model.id}</option>
            {/each}
          </optgroup>
        {/each}
      </select>
    </label>
    <button type="button" disabled={busy || !loaded} onclick={save}>{busy ? "Working…" : "Save Chat models"}</button>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {#if message}<p role="status">{message}</p>{/if}
</section>

<style>
  .chat-model-settings { border: 1px solid var(--border); border-radius: 8px; padding: 14px; margin: 12px 0 20px; }
  header, .actions { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  h4 { margin: 0; }
  fieldset { min-width: 0; border: 1px solid var(--border); border-radius: 6px; margin: 12px 0; padding: 12px; }
  label { display: flex; flex-direction: column; gap: 5px; margin: 10px 0; font-size: 13px; }
  input, select, button { font: inherit; color: var(--text-primary); background: var(--bg-primary); border: 1px solid var(--border); border-radius: 5px; padding: 7px; min-width: 0; }
  input[type="checkbox"] { flex: 0 0 auto; }
  button { cursor: pointer; }
  button:disabled { opacity: .6; cursor: default; }
  .model-list { max-height: 240px; overflow-y: auto; overflow-wrap: anywhere; }
  .model { flex-direction: row; align-items: baseline; }
  small { display: block; color: var(--text-secondary); }
  [role="alert"] { color: var(--danger); }
</style>
