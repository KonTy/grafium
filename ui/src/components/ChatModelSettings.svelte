<script lang="ts">
  import SettingsHelp from "./SettingsHelp.svelte";
  import {
    chatModelSettings, saveChatModelSettings, discoverChatModels, modelSelectionValue, parseModelSelection, selectedEndpointModel,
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

  async function discover(connection: ChatConnection) {
    if (busy) return;
    busy = true; error = ""; message = "";
    try {
      const models = await discoverChatModels($state.snapshot(connection));
      catalogs = { ...catalogs, [connection.id]: models };
      connection.models = models;
      message = models.length ? `Discovered ${models.length} models. Choose which to enable, then save.` : "The endpoint returned no models.";
    } catch (cause) { error = `Discovery failed: ${String(cause)}`; }
    finally { busy = false; }
  }

  async function save() {
    if (busy) return;
    busy = true; error = ""; message = "";
    try {
      await saveChatModelSettings($state.snapshot(settings));
      message = "Chat models saved. Existing conversations keep their selection.";
    } catch (cause) { error = `Could not save Chat models: ${String(cause)}`; }
    finally { busy = false; }
  }
</script>

<section class="chat-model-settings" aria-label="Chat model connections">
  <header>
    <h4>Chat model connections</h4>
    <SettingsHelp title="Chat models and discovery">
      <p>Add an OpenAI-compatible base URL ending in /v1 and an optional API key. Discovery only reads the model catalog; it never loads a model or sends notes.</p>
      <p>Enable the models you want in Chat, then save. Choose a model beside the prompt for each conversation. The default below applies to new conversations only. Indexing, embeddings, transcription, and other AI defaults below are unchanged.</p>
      <p>Questions go to the selected endpoint with the context shown in Chat. There is no fallback to another model. A cold server may take several minutes to load. Private Library context requires an on-device model.</p>
      <p>Spark reservations are per conversation. Use Release reservation beside the prompt when finished; it never releases another conversation. Other sessions may need to release their reservations before you can switch models.</p>
    </SettingsHelp>
  </header>
  {#if loading}<p role="status">Loading Chat models…</p>
  {:else}
    {#each settings.connections as connection (connection.id)}
      <fieldset disabled={busy}>
        <legend>{connection.name || "New connection"}</legend>
        <label>Name <input aria-label="Connection name" bind:value={connection.name} /></label>
        <label>Base URL <input aria-label="Connection base URL" type="url" placeholder="http://your-server:8000/v1" bind:value={connection.baseUrl} /></label>
        <label>API key (optional) <input aria-label="Connection API key" type="password" autocomplete="off" bind:value={connection.apiKey} /></label>
        <div class="actions">
          <button type="button" disabled={!connection.baseUrl.trim()} onclick={() => discover(connection)}>Discover models</button>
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
      <select aria-label="Default Chat model" disabled={busy || !loaded} value={modelSelectionValue(settings.defaultModel)}
        onchange={event => { settings.defaultModel = parseModelSelection(event.currentTarget.value); }}>
        <option value="">Configured AI model</option>
        {#if settings.defaultModel && !selectedEndpointModel(settings, settings.defaultModel)}
          <option value={modelSelectionValue(settings.defaultModel)}>Unavailable default — choose another model</option>
        {/if}
        {#each settings.connections as connection (connection.id)}
          <optgroup label={connection.name || "New connection"}>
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
