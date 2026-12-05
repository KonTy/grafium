<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import RuntimeRecovery from "./RuntimeRecovery.svelte";
  import RuntimeWarnings from "./RuntimeWarnings.svelte";
  import SettingsHelp from "./SettingsHelp.svelte";
  import ChatModelSettings from "./ChatModelSettings.svelte";
  import EndpointModelDiscovery from "./EndpointModelDiscovery.svelte";
  import { type EndpointModel, type ChatConnection } from "../lib/chatModels";
  import {
    aiGetConfig,
    aiSetConfig,
    aiDefaultConceptEdgePrompt,
    aiDefaultWritingAnalysisPrompt,
    aiHealthCheck,
    aiAllowGpuRetry,
    aiUseCpuForModel,
    aiRetryLlmOnGpu,
    aiIndexAllPages,
    aiCreateDefaultSchemas,
    type AiConfig,
    type AiConfigPayload,
    type HealthStatus,
  } from "../lib/knowledge";
  import { mediaGetConfig, mediaSetConfig, listLocalModels, mediaWhisperDownloads, mediaDownloadWhisperModel, ocrToolsStatus, type MediaConfigPayload, type LocalModelInfo, type WhisperDownloadOption } from "../lib/api";

  let config = $state<AiConfig | null>(null);
  let health = $state<HealthStatus | null>(null);
  let isLoading = $state(false);
  let isSaving = $state(false);
  let isIndexing = $state(false);
  let retryingGpu = $state(false);
  let speedError = $state("");
  let indexCount = $state<number | null>(null);
  let message = $state("");
  let messageType = $state<"success" | "error">("success");
  let endpointModels = $state<EndpointModel[]>([]);
  let savingChatEndpoint = $state(false);
  let chatSettings = $state<{ useConnection: (connection: ChatConnection) => Promise<void> }>();
  $effect(() => {
    localBaseUrl; localApiKey; cloudBaseUrl; cloudApiKey; mode; localProvider; cloudProvider;
    endpointModels = [];
  });
  async function useEndpointInChat() {
    savingChatEndpoint = true;
    try {
      const connection = $state.snapshot(editedEndpoint);
      connection.models = $state.snapshot(endpointModels);
      if (!chatSettings) throw new Error("Chat settings are still loading.");
      await chatSettings.useConnection(connection);
      message = "Endpoint saved for Chat; other AI settings are unchanged.";
      messageType = "success";
    } catch (cause) { message = `Could not save the Chat endpoint: ${String(cause)}`; messageType = "error"; }
    finally { savingChatEndpoint = false; }
  }

  // Form state
  let enabled = $state(false);
  let mode = $state("local");
  let localProvider = $state("openai_compatible");
  let localBaseUrl = $state("http://localhost:8000/v1");
  let localApiKey = $state("");
  let localModelPath = $state("");
  let localEmbeddingModelPath = $state("");
  let localModelsDir = $state("");
  let llmModel = $state("llama3.2");
  let embeddingModel = $state("nomic-embed-text");
  let cloudProvider = $state("openai");
  let cloudBaseUrl = $state("");
  let cloudLlmModel = $state("gpt-4o");
  let cloudApiKey = $state("");
  let cloudEmbeddingProvider = $state("openai");
  let cloudEmbeddingBaseUrl = $state("");
  let cloudEmbeddingApiKey = $state("");
  let cloudEmbeddingModel = $state("text-embedding-3-small");
  const editedEndpoint = $derived<ChatConnection>({
    id: "provider-form", name: "Model server", models: [],
    baseUrl: mode === "local" ? localBaseUrl : cloudBaseUrl,
    apiKey: mode === "local" ? localApiKey : cloudApiKey,
  });
  let conceptEdgePrompt = $state("");
  let defaultConceptEdgePrompt = $state("");
  let promptAdvancedOpen = $state(false);
  let writingAnalysisPrompt = $state("");
  let defaultWritingAnalysisPrompt = $state("");
  let writingPromptOpen = $state(false);
  const savedChatModel = $derived(
    config?.enabled === enabled && config?.mode === mode
    && normalizeProvider(config?.local?.provider) === localProvider
    && (config?.local?.local_llm?.model ?? "") === localModelPath
    && (config?.local?.models_dir ?? "") === localModelsDir
  );

  // Whisper transcription (video/audio import fallback) — independent of
  // the chat/search config above, since it's used by "Import Video" rather
  // than the assistant, but lives in this same dialog since that's where
  // users look for anything AI/model-related.
  let mediaEnabled = $state(true);
  let mediaModelPath = $state("");
  let mediaModelsDir = $state("");
  let mediaLanguage = $state("");
  let isSavingMedia = $state(false);

  function normalizeProvider(p?: string): string {
    if (!p) return "openai_compatible";
    if (p === "openaicompatible" || p === "vllm") return "openai_compatible";
    return p;
  }

  // Sensible default Base URL per local provider, so switching providers
  // doesn't leave a stale/wrong-looking URL behind (e.g. an OpenAI-compatible
  // `/v1` URL left in place after switching to Ollama). Only auto-fills when
  // the field still holds one of these known defaults (or is empty) — never
  // clobbers a URL the user actually typed in themselves.
  const LOCAL_BASE_URL_DEFAULTS: Record<string, string> = {
    openai_compatible: "http://localhost:8000/v1",
    ollama: "http://localhost:11434",
  };

  const CHAT_SOURCES = [
    { id: "local", label: "Local (this computer)", hint: "Runs a model file from your models folder with the llama.cpp built into Grafium. Nothing leaves this computer." },
    { id: "network", label: "Network (Spark, vLLM, Ollama)", hint: "Uses a server on your network or VPN, such as Spark, vLLM, LM Studio or Ollama. Add connections and enable the models you want in Chat." },
    { id: "cloud", label: "Cloud", hint: "Uses a provider such as OpenAI or Anthropic with your API key. Prompts and the selected notes are sent to that provider." },
  ] as const;
  type ChatSource = (typeof CHAT_SOURCES)[number]["id"];
  const chatSource = $derived<ChatSource>(mode === "cloud" ? "cloud" : localProvider === "huggingface" ? "local" : "network");
  function selectChatSource(source: ChatSource) {
    if (source === "cloud") { mode = "cloud"; return; }
    mode = "local";
    if (source === "local") selectLocalProvider("huggingface");
    else if (localProvider === "huggingface") selectLocalProvider("openai_compatible");
  }
  function selectLocalProvider(provider: string) {
    const knownDefaults = Object.values(LOCAL_BASE_URL_DEFAULTS);
    if (!localBaseUrl.trim() || knownDefaults.includes(localBaseUrl)) {
      localBaseUrl = LOCAL_BASE_URL_DEFAULTS[provider] || "";
    }
    localProvider = provider;
  }

  // The embedded (llama.cpp) provider only implements chat/completion —
  // there's no local embedding backend behind it yet (see
  // `KnowledgeEngine::initialize_providers` in core/src/knowledge/engine.rs,
  // which leaves `self.embedder` unset for `ProviderType::HuggingFace`).
  // Semantic search / "Index All Pages" needs an embedder, so the Embedding
  // Model field (and the LLM Model field, which Embedded also ignores in
  // favor of its own GGUF file) only make sense for the endpoint-based
  // providers.
  // Locally-downloaded model files, scanned from the configured (or
  // default) Models Directory so Settings can offer a dropdown instead of
  // asking the user to type an exact file name.
  let localModelOptions = $state<LocalModelInfo[]>([]);
  let localEmbeddingModelOptions = $state<LocalModelInfo[]>([]);
  let mediaModelOptions = $state<LocalModelInfo[]>([]);

  async function refreshLocalModelOptions() {
    try {
      const all = await listLocalModels(localModelsDir || undefined);
      localModelOptions = all.filter((m) => m.kind === "llm");
      localEmbeddingModelOptions = all.filter((m) => m.kind === "embedding");
    } catch {
      localModelOptions = [];
      localEmbeddingModelOptions = [];
    }
  }

  // A one-glance speed verdict in the option label itself. Without this the
  // dropdown shows only a name and a size, which gives no hint that a 13.6 GB
  // model on a 16 GB card drops to CPU and runs ~40x slower than a 2.4 GB one.
  function fitSuffix(m: LocalModelInfo): string {
    switch (m.gpu_fit) {
      case "fits":
        return " — fast";
      case "tight":
        return " — tight fit";
      case "cpu_only":
        return " — slow (CPU)";
      default:
        return "";
    }
  }

  let selectedModelFit = $derived(
    localModelOptions.find((m) => m.file_name === localModelPath && m.gpu_fit_detail),
  );

  async function refreshMediaModelOptions() {
    try {
      const all = await listLocalModels(mediaModelsDir || undefined);
      mediaModelOptions = all.filter((m) => m.kind === "whisper");
    } catch {
      mediaModelOptions = [];
    }
  }

  let whisperDownloads = $state<WhisperDownloadOption[]>([]);
  let whisperDownloadChoice = $state("ggml-large-v3-turbo.bin");
  void mediaWhisperDownloads().then((o) => (whisperDownloads = o)).catch(() => {});

  async function downloadWhisperModel() {
    try {
      await mediaDownloadWhisperModel(whisperDownloadChoice, mediaModelsDir || undefined);
      showMessage("Download started. Follow it in the Jobs view, then press Refresh.", "success");
    } catch (e: any) {
      showMessage("Could not start the download: " + e, "error");
    }
  }

  async function browseLocalModelsDir() {
    const selected = await open({ directory: true, multiple: false, title: "Choose Models Directory" });
    if (selected && typeof selected === "string") {
      localModelsDir = selected;
    }
  }

  async function browseMediaModelsDir() {
    const selected = await open({ directory: true, multiple: false, title: "Choose Models Directory" });
    if (selected && typeof selected === "string") {
      mediaModelsDir = selected;
    }
  }

  function fmtModelSize(bytes: number): string {
    if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
    if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(0)} MB`;
    return `${bytes} B`;
  }

  // Re-scan whenever the directory changes — manual edits, a "Browse..."
  // pick, or the initial value loaded from saved config all flow through
  // this same reactive read.
  $effect(() => {
    localModelsDir;
    void refreshLocalModelOptions();
  });
  $effect(() => {
    mediaModelsDir;
    void refreshMediaModelOptions();
  });

  type AiTab = "chat" | "search" | "transcription" | "ocr";
  const AI_TABS: { id: AiTab; label: string; hint: string }[] = [
    { id: "chat", label: "Chat", hint: "Models that write, summarize and answer: on this computer, on your network, or in the cloud." },
    { id: "search", label: "Search", hint: "The model that finds related notes by meaning." },
    { id: "transcription", label: "Transcription", hint: "Turns audio and video into text on import." },
    { id: "ocr", label: "Scanned PDFs", hint: "Reads PDFs that have no text layer." },
  ];
  let tab = $state<AiTab>("chat");
  let ocrTools = $state<{ missing: string[] } | null>(null);
  async function refreshOcrTools() {
    try { ocrTools = await ocrToolsStatus(); } catch { ocrTools = null; }
  }
  $effect(() => { if (tab === "ocr" && !ocrTools) void refreshOcrTools(); });

  // Load config on mount
  $effect(() => {
    loadConfig();
    loadMediaConfig();
  });

  async function loadConfig() {
    isLoading = true;
    try {
      defaultConceptEdgePrompt = await aiDefaultConceptEdgePrompt();
      defaultWritingAnalysisPrompt = await aiDefaultWritingAnalysisPrompt();
      config = await aiGetConfig();
      if (config) {
        enabled = config.enabled;
        // Hybrid mode is no longer offered in this UI (it mixed too many
        // concepts — base URLs, LLM models, and embedding models across two
        // providers at once). Gracefully fall back to Local for anyone with
        // an old config that still says "hybrid" rather than getting stuck
        // on a mode with no matching button.
        mode = config.mode === "hybrid" ? "local" : config.mode || "local";
        if (config.local) {
          localProvider = normalizeProvider(config.local.provider);
          localBaseUrl = config.local.base_url || "http://localhost:8000/v1";
          localApiKey = config.local.api_key || "";
          localModelPath = config.local.local_llm?.model || "";
          localEmbeddingModelPath = config.local.local_embedding?.model || "";
          localModelsDir = config.local.models_dir || "";
          llmModel = config.local.llm_model || "llama3.2";
          embeddingModel = config.local.embedding_model || "nomic-embed-text";
        }
        if (config.cloud) {
          cloudProvider = normalizeProvider(config.cloud.llm_provider);
          cloudBaseUrl = config.cloud.llm_base_url || "";
          cloudLlmModel = config.cloud.llm_model || "gpt-4o";
          cloudApiKey = config.cloud.llm_api_key || "";
          cloudEmbeddingProvider = normalizeProvider(config.cloud.embedding_provider);
          cloudEmbeddingBaseUrl = config.cloud.embedding_base_url || "";
          cloudEmbeddingApiKey = config.cloud.embedding_api_key || "";
          cloudEmbeddingModel = config.cloud.embedding_model || "text-embedding-3-small";
        }
        conceptEdgePrompt =
          config.references?.concept_edge_prompt || defaultConceptEdgePrompt;
        writingAnalysisPrompt = config.writing_analysis_prompt || defaultWritingAnalysisPrompt;
      }
      health = await aiHealthCheck();
    } catch (e: any) {
      showMessage("Failed to load config: " + e, "error");
    } finally {
      isLoading = false;
    }
  }

  async function saveConfig() {
    isSaving = true;
    try {
      const payload: AiConfigPayload = {
        enabled,
        mode,
        local_provider: localProvider,
        local_base_url: localBaseUrl,
        local_api_key: localApiKey || undefined,
        local_model_path: localModelPath || undefined,
        local_embedding_model_path: localEmbeddingModelPath || undefined,
        local_models_dir: localModelsDir || undefined,
        llm_model: llmModel,
        embedding_model: embeddingModel,
        cloud_provider: cloudProvider,
        cloud_base_url: cloudBaseUrl || undefined,
        cloud_llm_model: cloudLlmModel,
        cloud_api_key: cloudApiKey || undefined,
        cloud_embedding_provider: cloudEmbeddingProvider,
        cloud_embedding_base_url: cloudEmbeddingBaseUrl || undefined,
        cloud_embedding_api_key: cloudEmbeddingApiKey || undefined,
        cloud_embedding_model: cloudEmbeddingModel,
        concept_edge_prompt:
          conceptEdgePrompt.trim() && conceptEdgePrompt.trim() !== defaultConceptEdgePrompt.trim()
            ? conceptEdgePrompt
            : undefined,
        writing_analysis_prompt:
          writingAnalysisPrompt.trim() && writingAnalysisPrompt.trim() !== defaultWritingAnalysisPrompt.trim()
            ? writingAnalysisPrompt : undefined,
      };
      await aiSetConfig(payload);
      config = await aiGetConfig();
      window.dispatchEvent(new CustomEvent("ai-configuration-changed"));
      health = await aiHealthCheck();
      showMessage("Configuration saved!", "success");
    } catch (e: any) {
      showMessage("Failed to save: " + e, "error");
    } finally {
      isSaving = false;
    }

  }

  async function retryGpu(key?: string, useCpu = false) {
    if (retryingGpu) return;
    retryingGpu = true;
    speedError = "";
    try {
      if (key && useCpu) await aiUseCpuForModel(key);
      else if (key) await aiAllowGpuRetry(key);
      else await aiRetryLlmOnGpu();
      health = await aiHealthCheck();
      showMessage(useCpu ? "Slower mode saved." : "Faster mode will be checked on your next request.", "success");
      window.dispatchEvent(new CustomEvent("ai-configuration-changed"));
    } catch (error) {
      speedError = String(error);
    } finally {
      retryingGpu = false;
    }
  }

  async function indexAll() {
    isIndexing = true;
    indexCount = null;
    try {
      const result = await aiIndexAllPages();
      indexCount = result.indexed_chunks;
      const failed =
        result.pages_failed > 0 ? `, ${result.pages_failed} page(s) failed` : "";
      showMessage(
        `Indexed ${result.indexed_chunks} chunks from ${result.pages_processed} page(s)${failed}`,
        result.pages_failed > 0 ? "error" : "success"
      );
      health = await aiHealthCheck();
    } catch (e: any) {
      showMessage("Indexing failed: " + e, "error");
    } finally {
      isIndexing = false;
    }
  }

  async function loadMediaConfig() {
    try {
      const mediaConfig = await mediaGetConfig();
      mediaEnabled = mediaConfig.enabled;
      mediaModelPath = mediaConfig.whisper?.model || "";
      mediaModelsDir = mediaConfig.models_dir || "";
      mediaLanguage = mediaConfig.whisper?.language || "";
    } catch (e: any) {
      showMessage("Failed to load transcription config: " + e, "error");
    }
  }

  async function saveMediaConfig() {
    isSavingMedia = true;
    try {
      const payload: MediaConfigPayload = {
        enabled: mediaEnabled,
        models_dir: mediaModelsDir || undefined,
        whisper_model_path: mediaModelPath || undefined,
        language: mediaLanguage || undefined,
      };
      await mediaSetConfig(payload);
      showMessage("Transcription settings saved!", "success");
    } catch (e: any) {
      showMessage("Failed to save: " + e, "error");
    } finally {
      isSavingMedia = false;
    }
  }

  async function createSchemas() {
    try {
      await aiCreateDefaultSchemas();
      showMessage("Default schemas created!", "success");
    } catch (e: any) {
      showMessage("Failed: " + e, "error");
    }
  }

  function showMessage(msg: string, type: "success" | "error") {
    message = msg;
    messageType = type;
    setTimeout(() => (message = ""), 4000);
  }

  function resetConceptEdgePrompt() {
    conceptEdgePrompt = defaultConceptEdgePrompt;
  }

  const MODE_DESCRIPTIONS: Record<string, string> = {
    local: "Chat and semantic search both run on this machine (or a local-network endpoint). Nothing leaves your computer.",
    cloud: "Chat and semantic search both use a cloud API (OpenAI, Anthropic, or a compatible endpoint). Requires an API key; your notes' content is sent to that provider.",
  };

  const LOCAL_PROVIDER_DESCRIPTIONS: Record<string, string> = {
    openai_compatible: "Connects to a server you run yourself that speaks the OpenAI API (vLLM, llama-server, LM Studio, etc.).",
    ollama: "Connects to a running Ollama server on this machine or your local network.",
    huggingface: "Runs llama.cpp in a supervised worker built into Grafium — no server to manage. Unknown or insufficient GPU headroom uses CPU with a warning.",
  };
</script>

<div class="ai-settings" data-help-context="ai">
  <h3>AI / Knowledge Engine</h3>
  {#if !isLoading}
    <label class="toggle-row master-toggle">
      <input type="checkbox" bind:checked={enabled} onchange={() => void saveConfig()} />
      <span>Enable AI features</span>
    </label>
  {/if}
  <div class="tab-bar" role="tablist" aria-label="AI settings">
    {#each AI_TABS as t (t.id)}
      <button type="button" role="tab" class="tab-btn" class:active={tab === t.id} aria-selected={tab === t.id}
        onclick={() => (tab = t.id)}>{t.label}</button>
    {/each}
  </div>
  <p class="field-hint tab-hint">{AI_TABS.find(t => t.id === tab)?.hint}</p>
  <div hidden={tab !== "chat" || chatSource !== "network"}><ChatModelSettings bind:this={chatSettings} /></div>

  {#if isLoading}
    <div class="loading shimmer">Loading configuration...</div>
  {:else}
    <!-- Status -->
    {#if health && (tab === "chat" || tab === "search")}
      <div class="status-bar" class:active={health.enabled && health.llm_available}>
        <span class="status-dot"></span>
        <span>
          {#if !health.enabled}
            Disabled
          {:else if health.llm_available}
            Connected ({health.mode})
          {:else if health.llm_load_error}
            Model failed to load
          {:else}
            Not connected
          {/if}
        </span>
        {#if !health.llm_load_error && health.enabled && health.llm_available && !health.embedder_available}
          <span class="status-vectors warning">no search embedder</span>
        {:else if health.vector_count > 0}
          <span class="status-vectors">{health.vector_count} vectors</span>
        {/if}
      </div>
      {#if health.llm_load_error}
        <p class="warning" role="alert">This model couldn't start. Choose another model below, then save.</p>
      {/if}
      <RuntimeRecovery records={health.runtime_recovery ?? []} busy={retryingGpu || isSaving || isIndexing}
        onRetry={retryGpu} onUseCpu={key => retryGpu(key, true)} />
      {#if enabled && mode === "local" && localProvider === "huggingface" && !health.runtime_recovery?.length}
        <button disabled={retryingGpu || isSaving || isIndexing || !savedChatModel} onclick={() => retryGpu()}>Try faster mode</button>
        {#if !savedChatModel}<p>Save the selected model before changing its speed.</p>{/if}
      {/if}
      {#if speedError}<p class="warning" role="alert">Couldn't change model speed. Let current work finish, then try again.</p>{/if}
      <RuntimeWarnings warnings={health.runtime_warnings ?? []} details={[health.llm_load_error ?? "", speedError]} />
    {/if}

    {#if enabled}
      <!-- Where Chat models come from: this computer, the network, or a cloud provider -->
      {#if tab === "chat"}
      <div class="field-group">
        <div class="help-row">
          <span class="field-label" id="ai-source-label">Chat models from</span>
          <SettingsHelp title="Where chat models come from"><p>{CHAT_SOURCES.find(c => c.id === chatSource)?.hint}</p></SettingsHelp>
        </div>
        <div class="choice-row" role="group" aria-labelledby="ai-source-label">
          {#each CHAT_SOURCES as c (c.id)}
            <button class="choice-btn" class:active={chatSource === c.id} onclick={() => selectChatSource(c.id)}>{c.label}</button>
          {/each}
        </div>
      </div>
      {/if}

      <!-- Local settings -->
      {#if mode === "local" && (tab === "chat" || tab === "search")}
        <div class="settings-section">
          <h4>{tab === "chat" ? "Local chat model" : "Local search model"}</h4>
          {#if tab === "chat" && chatSource === "network"}
          <div class="field-group">
            <div class="help-row">
              <span class="field-label" id="ai-local-provider-label">Server type</span>
              <SettingsHelp title="Local AI provider"><p>{LOCAL_PROVIDER_DESCRIPTIONS[localProvider]}</p></SettingsHelp>
            </div>
            <div class="choice-row" role="group" aria-labelledby="ai-local-provider-label">
              <button class="choice-btn" class:active={localProvider === "openai_compatible"} onclick={() => selectLocalProvider("openai_compatible")}>OpenAI-compatible server (vLLM, LM Studio)</button>
              <button class="choice-btn" class:active={localProvider === "ollama"} onclick={() => selectLocalProvider("ollama")}>Ollama server</button>
            </div>
          </div>
          {/if}

          {#if localProvider === "huggingface"}
            <!-- Embedded (llama.cpp): no server/URL/key involved at all. -->
            <div class="field-group">
              <div class="help-row">
                <label class="field-label" for="ai-local-models-dir">Models Directory</label>
                <SettingsHelp title="Local models directory">
                  <p>Point this at a folder you already keep local models in (shared with Ollama, LM
                    Studio, another app, etc.) so Grafium never duplicates multi-gigabyte model files.
                    Leave blank to use Grafium's own managed models folder.</p>
                </SettingsHelp>
              </div>
              <div class="browse-row">
                <input type="text" id="ai-local-models-dir" bind:value={localModelsDir} class="field-input" placeholder="e.g. ~/Documents/models — shared folder to search for model files" />
                <button type="button" class="browse-btn" onclick={browseLocalModelsDir}>Browse...</button>
                <button type="button" class="browse-btn" onclick={refreshLocalModelOptions} title="Re-scan this folder">Refresh</button>
              </div>
            </div>
            {#if tab === "chat"}
            <div class="field-group">
              <div class="help-row">
                <label class="field-label" for="ai-local-model-file">Chat model — writes, summarizes, answers</label>
                <SettingsHelp title="Chat model">
                  <p>Download a chat GGUF file into the Models Directory above,
                    then hit Refresh — it'll show up here instead of needing to be typed by hand.</p>
                </SettingsHelp>
              </div>
              {#if localModelOptions.length > 0}
                <select id="ai-local-model-file" bind:value={localModelPath} class="field-select">
                  <option value="">Auto-detect (only chat GGUF file in folder)</option>
                  {#each localModelOptions as m (m.file_name)}
                    <option value={m.file_name}>{m.file_name} ({fmtModelSize(m.size_bytes)}){fitSuffix(m)}</option>
                  {/each}
                </select>
                {#if selectedModelFit}
                  <p class="field-hint fit-hint" class:fit-warn={selectedModelFit.gpu_fit === "cpu_only"} class:fit-caution={selectedModelFit.gpu_fit === "tight"}>
                    {selectedModelFit.gpu_fit_detail}
                  </p>
                {/if}
              {:else}
                <p class="field-hint">
                  No chat GGUF files found yet in the Models Directory above.
                </p>
              {/if}
            </div>
            {/if}
            {#if tab === "search"}
            <div class="field-group">
              <div class="help-row">
                <label class="field-label" for="ai-local-embedding-model-file">Search model — finds related notes by meaning</label>
                <SettingsHelp title="Search model (embedding)">
                  <p>A small model that turns each page into numbers describing its meaning, so Grafium
                    can find related notes and power "Analyze this Page". It never writes text, and it
                    is separate from the chat model above. If you switch it, pages are re-indexed.</p>
                  <p>Download an embedding GGUF file (e.g. nomic-embed-text-v1.5-GGUF or
                    bge-small-en-v1.5-gguf from Hugging Face) into the Models Directory above, then
                    hit Refresh.</p>
                </SettingsHelp>
              </div>
              {#if localEmbeddingModelOptions.length > 0}
                <select id="ai-local-embedding-model-file" bind:value={localEmbeddingModelPath} class="field-select">
                  <option value="">Auto-detect (only embedding GGUF file in folder)</option>
                  {#each localEmbeddingModelOptions as m (m.file_name)}
                    <option value={m.file_name}>{m.file_name} ({fmtModelSize(m.size_bytes)})</option>
                  {/each}
                </select>
              {:else}
                <p class="field-hint warning">
                  No search model found in this folder, so finding related notes and "Analyze this
                  Page" are off. Add a small embedding model (for example nomic-embed-text-v1.5, 84 MB),
                  then press Refresh.
                </p>
              {/if}
            </div>
            {/if}
          {:else}
            <!-- Ollama / vLLM-OpenAI-compatible: a real endpoint to reach. -->
            {#if tab === "chat"}
            <div class="field-group">
              <label class="field-label" for="ai-local-base-url">Base URL</label>
              <input type="text" id="ai-local-base-url" bind:value={localBaseUrl} class="field-input" placeholder={LOCAL_BASE_URL_DEFAULTS[localProvider]} />
            </div>
            {#if localProvider === "openai_compatible"}
              <div class="field-group">
                <label class="field-label" for="ai-local-api-key">API Key (optional)</label>
                <input type="password" id="ai-local-api-key" bind:value={localApiKey} class="field-input" placeholder="****** if endpoint requires auth" />
              </div>
              <EndpointModelDiscovery connection={editedEndpoint} onModels={models => { endpointModels = models; }} />
              {#if endpointModels.length}
                <button type="button" class="browse-btn" disabled={savingChatEndpoint} onclick={useEndpointInChat}>Save endpoint for Chat</button>
              {/if}
            {/if}
            <div class="field-group">
              <label class="field-label" for="ai-local-llm-model">Chat model</label>
              {#if endpointModels.length}
                <select id="ai-local-llm-model" class="field-select" bind:value={llmModel}>
                  {#if !endpointModels.some(model => model.id === llmModel)}<option value={llmModel}>{llmModel} — choose a discovered model</option>{/if}
                  {#each endpointModels as model (model.id)}<option value={model.id}>{model.name || model.id}</option>{/each}
                </select>
              {:else}
                <input type="text" id="ai-local-llm-model" bind:value={llmModel} class="field-input" placeholder="qwen2.5-coder-14b-instruct-awq, llama3.2, etc." />
              {/if}
            </div>
            {:else}
            <div class="field-group">
              <label class="field-label" for="ai-local-embedding-model">Search model (embedding)</label>
              <input type="text" id="ai-local-embedding-model" bind:value={embeddingModel} class="field-input" placeholder="nomic-embed-text" />
            </div>
            {/if}
          {/if}
        </div>
      {/if}

      <!-- Cloud settings -->
      {#if mode === "cloud" && (tab === "chat" || tab === "search")}
        <div class="settings-section">
          <h4>{tab === "chat" ? "Cloud chat model" : "Cloud search model"}</h4>
          {#if tab === "chat"}
          <div class="field-group">
            <span class="field-label" id="ai-cloud-provider-label">Provider</span>
            <div class="choice-row" role="group" aria-labelledby="ai-cloud-provider-label">
              <button class="choice-btn" class:active={cloudProvider === "openai"} onclick={() => (cloudProvider = "openai")}>OpenAI</button>
              <button class="choice-btn" class:active={cloudProvider === "anthropic"} onclick={() => (cloudProvider = "anthropic")}>Anthropic</button>
              <button class="choice-btn" class:active={cloudProvider === "openai_compatible"} onclick={() => (cloudProvider = "openai_compatible")}>vLLM / OpenAI-compatible</button>
            </div>
          </div>
          <div class="field-group">
            <label class="field-label" for="ai-cloud-base-url">Cloud Base URL (optional)</label>
            <input type="text" id="ai-cloud-base-url" bind:value={cloudBaseUrl} class="field-input" placeholder="Leave empty for official provider endpoint" />
          </div>
          <div class="field-group">
            <label class="field-label" for="ai-cloud-model">Model</label>
            {#if cloudProvider === "openai_compatible" && endpointModels.length}
              <select id="ai-cloud-model" class="field-select" bind:value={cloudLlmModel}>
                {#if !endpointModels.some(model => model.id === cloudLlmModel)}<option value={cloudLlmModel}>{cloudLlmModel} — choose a discovered model</option>{/if}
                {#each endpointModels as model (model.id)}<option value={model.id}>{model.name || model.id}</option>{/each}
              </select>
            {:else}
              <input type="text" id="ai-cloud-model" bind:value={cloudLlmModel} class="field-input"
                placeholder={cloudProvider === "openai" ? "gpt-4o" : "claude-sonnet-4-20250514"} />
            {/if}
          </div>
          <div class="field-group">
            <label class="field-label" for="ai-cloud-api-key">API Key</label>
            <input type="password" id="ai-cloud-api-key" bind:value={cloudApiKey} class="field-input" placeholder="sk-..." />
          </div>
          {#if cloudProvider === "openai_compatible"}
            <EndpointModelDiscovery connection={editedEndpoint} onModels={models => { endpointModels = models; }} />
            {#if endpointModels.length}
              <button type="button" class="browse-btn" disabled={savingChatEndpoint} onclick={useEndpointInChat}>Save endpoint for Chat</button>
            {/if}
          {/if}
          {:else}
          <div class="field-group">
            <span class="field-label" id="ai-cloud-embedding-provider-label">Embedding Provider</span>
            <div class="choice-row" role="group" aria-labelledby="ai-cloud-embedding-provider-label">
              <button class="choice-btn" class:active={cloudEmbeddingProvider === "openai"} onclick={() => (cloudEmbeddingProvider = "openai")}>OpenAI</button>
              <button class="choice-btn" class:active={cloudEmbeddingProvider === "openai_compatible"} onclick={() => (cloudEmbeddingProvider = "openai_compatible")}>vLLM / OpenAI-compatible</button>
            </div>
          </div>
          <div class="field-group">
            <label class="field-label" for="ai-cloud-embedding-base-url">Embedding Base URL (optional)</label>
            <input type="text" id="ai-cloud-embedding-base-url" bind:value={cloudEmbeddingBaseUrl} class="field-input" placeholder="Defaults to cloud base URL" />
          </div>
          <div class="field-group">
            <label class="field-label" for="ai-cloud-embedding-model">Embedding Model</label>
            <input type="text" id="ai-cloud-embedding-model" bind:value={cloudEmbeddingModel} class="field-input" />
          </div>
          <div class="field-group">
            <label class="field-label" for="ai-cloud-embedding-api-key">Embedding API Key (optional)</label>
            <input type="password" id="ai-cloud-embedding-api-key" bind:value={cloudEmbeddingApiKey} class="field-input" placeholder="defaults to cloud API key" />
          </div>
          {/if}
        </div>
      {/if}


      {#if tab === "chat"}
      <div class="settings-section field-group">
        <div class="help-row">
          <button class="advanced-toggle" type="button" onclick={() => (writingPromptOpen = !writingPromptOpen)} aria-expanded={writingPromptOpen}>
            <span>AI writing assessment prompt</span><span>{writingPromptOpen ? "Hide" : "Edit"}</span>
          </button>
          <SettingsHelp title="AI writing assessment prompt">
            <p>Used for the independent LLM estimate in Analysis and Writing assistance, not for procedural scoring. Save configuration to apply it; reset restores Grafium's default rubric. Grafium appends its fixed JSON and exact-quote requirements.</p>
            <p>The default is an original, research-informed rubric—not a validated detector. It weighs counterevidence and permits inconclusive results. Estimates are uncalibrated; models cannot verify watermarks or prove misconduct.</p>
            <p>Research: <a href="https://arxiv.org/abs/2502.12743" target="_blank" rel="noreferrer">LLM detection and explanation limitations</a> and <a href="https://arxiv.org/abs/2304.02819" target="_blank" rel="noreferrer">bias against non-native writers</a>.</p>
          </SettingsHelp>
        </div>
        {#if writingPromptOpen}
          <div class="field-group">
            <div class="prompt-header">
              <label class="field-label" for="writing-analysis-prompt">AI writing assessment prompt</label>
              <button type="button" class="browse-btn" onclick={() => (writingAnalysisPrompt = defaultWritingAnalysisPrompt)}>Reset to default</button>
            </div>
            <textarea id="writing-analysis-prompt" class="field-input prompt-textarea" bind:value={writingAnalysisPrompt} spellcheck="false"></textarea>
          </div>
        {/if}
      </div>
      <div class="settings-section field-group">
        <div class="help-row">
        <button
          class="advanced-toggle"
          type="button"
          onclick={() => (promptAdvancedOpen = !promptAdvancedOpen)}
          aria-expanded={promptAdvancedOpen}
        >
          <span>Advanced concept-edge prompt</span>
          <span>{promptAdvancedOpen ? "Hide" : "Edit"}</span>
        </button>
        <SettingsHelp title="Concept-edge prompt">
          <p>Controls what AI edges consider worth linking. Grafium still enforces the
            fixed JSON schema, so change the selection criteria here, not the output format.</p>
          <p>Advanced: weak or schema-breaking instructions can reduce edge quality. Keep the
            prompt focused on durable graph concepts; the backend will append the required
            {`{ term, qualified }[]`} output contract.</p>
        </SettingsHelp>
        </div>
        {#if promptAdvancedOpen}
          <div class="field-group">
            <div class="prompt-header">
              <label class="field-label" for="concept-edge-prompt">Concept edge prompt</label>
              <button type="button" class="browse-btn" onclick={resetConceptEdgePrompt}>
                Reset to default
              </button>
            </div>
            <textarea
              id="concept-edge-prompt"
              class="field-input prompt-textarea"
              bind:value={conceptEdgePrompt}
              spellcheck="false"
            ></textarea>
          </div>
        {/if}
      </div>

      {/if}

      <!-- Actions -->
      {#if tab === "chat" || tab === "search"}
      <div class="actions-section">
        <button class="action-btn primary" onclick={saveConfig} disabled={isSaving}>
          {isSaving ? "Saving..." : "Save Configuration"}
        </button>
        {#if tab === "search"}
        <button
          class="action-btn"
          onclick={indexAll}
          disabled={isIndexing || !health?.enabled || !health?.embedder_available}
          title={health?.enabled && !health?.embedder_available
            ? "No search embedder configured — pick Ollama or vLLM/OpenAI-compatible as the local provider (or a cloud provider) to enable this."
            : undefined}
        >
          {isIndexing ? "Indexing..." : "Index All Pages"}
        </button>
        <button class="action-btn" onclick={createSchemas}>
          Create Default Schemas
        </button>
        {/if}
      </div>
      {/if}

      {#if tab === "search" && indexCount !== null}
        <div class="index-result">Indexed {indexCount} chunks into vector store.</div>
      {/if}
    {/if}

    <!-- Whisper transcription (video/audio import) — independent of the
         chat/search "Enable AI features" toggle above, since importing a
         video and transcribing it locally doesn't need chat or search at
         all, and is the thing "Import Video" reaches for regardless. -->
    {#if tab === "transcription"}
    <div class="settings-section">
      <div class="help-row">
        <h4>Transcription model (Whisper) — video/audio import</h4>
        <SettingsHelp title="Whisper transcription">
          <p>When importing a video/audio URL, Grafium scrapes existing captions
            first (fast, free). If none exist, it falls back to transcribing the
            audio locally with Whisper — no cloud service or API key involved.</p>
        </SettingsHelp>
      </div>
      <label class="toggle-row">
        <input type="checkbox" bind:checked={mediaEnabled} />
        <span>Fall back to local Whisper transcription when no captions exist</span>
      </label>
      {#if mediaEnabled}
        <div class="field-group">
          <div class="help-row">
            <label class="field-label" for="media-models-dir">Models Directory</label>
            <SettingsHelp title="Whisper models directory">
              <p>Point this at a folder you already keep local models in so Grafium never duplicates
                multi-gigabyte model files. Leave blank to use Grafium's own managed models folder
                (the same one Embedded local chat uses).</p>
            </SettingsHelp>
          </div>
          <div class="browse-row">
            <input type="text" id="media-models-dir" bind:value={mediaModelsDir} class="field-input" placeholder="e.g. ~/Documents/models — shared folder to search for model files" />
            <button type="button" class="browse-btn" onclick={browseMediaModelsDir}>Browse...</button>
            <button type="button" class="browse-btn" onclick={refreshMediaModelOptions} title="Re-scan this folder">Refresh</button>
          </div>
        </div>
        <div class="field-group">
          <div class="help-row">
            <label class="field-label" for="media-model-file">Whisper Model File</label>
            <SettingsHelp title="Whisper model file">
              <p>Download a Whisper model into the Models Directory above
                (e.g. ggml-base.en.bin), then hit Refresh. Or pick one below and let Grafium download it
                from Hugging Face (whisper.cpp) into that folder.</p>
            </SettingsHelp>
          </div>
          {#if mediaModelOptions.length > 0}
            <select id="media-model-file" bind:value={mediaModelPath} class="field-select">
              <option value="">Auto-detect (only Whisper model in folder)</option>
              {#each mediaModelOptions as m (m.file_name)}
                <option value={m.file_name}>{m.file_name} ({fmtModelSize(m.size_bytes)})</option>
              {/each}
            </select>
          {:else}
            <p class="field-hint">
              No Whisper model files found yet in the Models Directory above.
            </p>
          {/if}
          {#if whisperDownloads.length > 0}
            <div class="browse-row">
              <select bind:value={whisperDownloadChoice} class="field-select" aria-label="Whisper model to download">
                {#each whisperDownloads as d (d.file_name)}
                  <option value={d.file_name}>{d.label}</option>
                {/each}
              </select>
              <button type="button" class="browse-btn" onclick={downloadWhisperModel}>Download from Hugging Face</button>
            </div>
          {/if}
        </div>
        <div class="field-group">
          <label class="field-label" for="media-language">Language (optional)</label>
          <input type="text" id="media-language" bind:value={mediaLanguage} class="field-input" placeholder="en — leave blank to auto-detect" />
        </div>
      {/if}
      <div class="actions-section">
        <button class="action-btn primary" onclick={saveMediaConfig} disabled={isSavingMedia}>
          {isSavingMedia ? "Saving..." : "Save Transcription Settings"}
        </button>
      </div>
    </div>
    {/if}

    {#if tab === "ocr"}
    <div class="settings-section">
      <div class="help-row">
        <h4>Scanned PDFs (OCR)</h4>
        <SettingsHelp title="OCR for scanned PDFs">
          <p>When a PDF has no text layer, Grafium rasterizes each page and reads it with the
            Tesseract program. It needs <code>pdftoppm</code> (poppler) and <code>tesseract</code> on your PATH.</p>
          <p>A vision-model proofreading pass is planned; it needs a vision-capable model and is not available yet.</p>
        </SettingsHelp>
      </div>
      {#if ocrTools}
        <p class="field-hint" class:warning={ocrTools.missing.length > 0}>
          {#if ocrTools.missing.length === 0}Ready: Tesseract and pdftoppm were found.
          {:else}Missing: {ocrTools.missing.join(", ")}. Install them to import scanned PDFs.{/if}
        </p>
      {/if}
      <button type="button" class="browse-btn" onclick={refreshOcrTools}>Check again</button>
    </div>
    {/if}

    {#if message}
      <div class="message" class:error={messageType === "error"}>
        {message}
      </div>
    {/if}
  {/if}
</div>

<style>
  .tab-bar { display: flex; flex-wrap: wrap; gap: 6px; margin: 8px 0 4px; border-bottom: 1px solid var(--border); }
  .tab-btn { background: none; border: 1px solid transparent; border-bottom: 2px solid transparent; color: var(--text-secondary); padding: 8px 14px; cursor: pointer; font: inherit; }
  .tab-btn.active { color: var(--text-primary); border-bottom-color: var(--accent); font-weight: 600; }
  .master-toggle { margin: 4px 0 8px; }
  .tab-hint { margin: 4px 0 8px; }
  .help-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .help-row h4 {
    margin: 0;
  }

  .ai-settings {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  h3 {
    font-size: 16px;
    font-weight: 600;
    margin: 0;
    color: var(--text-primary, #fff);
  }

  h4 {
    font-size: 13px;
    font-weight: 600;
    margin: 0 0 8px 0;
    color: var(--text-secondary, #aaa);
  }

  .loading {
    color: var(--text-muted, #888);
    font-size: 13px;
    padding: 12px 0;
  }

  .status-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background: var(--bg-tertiary, #252535);
    border-radius: 6px;
    font-size: 13px;
    color: var(--text-muted, #888);
  }

  .status-bar.active {
    color: var(--text-primary, #fff);
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #666;
  }

  .status-bar.active .status-dot {
    background: #4ade80;
  }

  .status-vectors {
    margin-left: auto;
    font-size: 11px;
    opacity: 0.7;
  }

  .status-vectors.warning {
    color: #fbbf24;
    opacity: 1;
  }

  .toggle-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    cursor: pointer;
    color: var(--text-primary, #fff);
  }

  .settings-section {
    background: var(--bg-tertiary, #252535);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .field-label {
    font-size: 12px;
    color: var(--text-muted, #888);
  }

  .field-hint {
    font-size: 11px;
    color: var(--text-muted, #888);
    margin: 2px 0 0;
    line-height: 1.4;
  }

  .field-hint.warning {
    color: #fbbf24;
  }

  .advanced-toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-primary, #fff);
    cursor: pointer;
    font-size: 13px;
    font-weight: 600;
    padding: 0;
    text-align: left;
  }

  .advanced-toggle span:last-child {
    color: var(--text-muted, #888);
    font-size: 12px;
    font-weight: 400;
  }

  .prompt-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .prompt-textarea {
    min-height: 260px;
    resize: vertical;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", monospace;
    line-height: 1.45;
    white-space: pre-wrap;
  }

  /* Speed verdict for the selected chat model. Escalates in weight with the
     severity so a CPU-bound choice is hard to scroll past, while a comfortable
     fit stays quiet. Uses theme accents rather than fixed hex so it stays
     legible (and WCAG-checked) across every theme, including OLED. */
  .fit-hint {
    margin-top: 4px;
  }

  .fit-hint.fit-caution {
    color: var(--accent-yellow, #fbbf24);
  }

  .fit-hint.fit-warn {
    color: var(--accent-orange, #fb923c);
    font-weight: 500;
  }

  .field-input {
    background: var(--bg-secondary, #1e1e2e);
    border: 1px solid var(--border-color, #333);
    color: var(--text-primary, #fff);
    padding: 8px 10px;
    border-radius: 6px;
    font-size: 13px;
    outline: none;
  }

  .choice-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .choice-btn {
    background: var(--bg-input, #252536);
    border: 1px solid var(--border, #333);
    color: var(--text-primary, #fff);
    border-radius: 6px;
    padding: 7px 10px;
    font-size: 12px;
    cursor: pointer;
  }

  .choice-btn.active {
    background: color-mix(in srgb, var(--accent, #7c3aed) 22%, var(--bg-input, #252536));
    border-color: var(--accent, #7c3aed);
  }

  .field-input:focus {
    border-color: var(--accent-color, #7c3aed);
  }

  .field-select {
    background: var(--bg-secondary, #1e1e2e);
    border: 1px solid var(--border-color, #333);
    color: var(--text-primary, #fff);
    padding: 8px 10px;
    border-radius: 6px;
    font-size: 13px;
    outline: none;
  }

  .field-select:focus {
    border-color: var(--accent-color, #7c3aed);
  }

  .browse-row {
    display: flex;
    gap: 8px;
  }

  .browse-row .field-input {
    flex: 1;
  }

  .browse-btn {
    background: var(--bg-input, #252536);
    border: 1px solid var(--border, #333);
    color: var(--text-primary, #fff);
    border-radius: 6px;
    padding: 7px 10px;
    font-size: 12px;
    cursor: pointer;
    white-space: nowrap;
  }

  .browse-btn:hover {
    border-color: var(--accent, #7c3aed);
  }

  .actions-section {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .action-btn {
    background: var(--bg-tertiary, #252535);
    border: 1px solid var(--border-color, #333);
    color: var(--text-primary, #fff);
    padding: 8px 14px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
    transition: background 0.15s;
  }

  .action-btn:hover:not(:disabled) {
    background: var(--bg-hover, #2a2a3e);
  }

  .action-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .action-btn.primary {
    background: var(--btn-primary-bg, var(--accent));
    border-color: transparent;
    color: var(--btn-primary-fg, var(--bg-primary));
  }

  .action-btn.primary:hover:not(:disabled) {
    opacity: 0.9;
  }

  .index-result {
    font-size: 12px;
    color: #4ade80;
    padding: 4px 0;
  }

  .message {
    font-size: 12px;
    padding: 8px 12px;
    border-radius: 6px;
    background: rgba(74, 222, 128, 0.1);
    border: 1px solid rgba(74, 222, 128, 0.3);
    color: #4ade80;
  }

  .message.error {
    background: rgba(220, 38, 38, 0.1);
    border: 1px solid rgba(220, 38, 38, 0.3);
    color: #f87171;
  }
</style>
