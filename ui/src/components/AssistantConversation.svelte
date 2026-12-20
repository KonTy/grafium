<script lang="ts">
  import { tick, untrack } from "svelte";
  import { open as openExternal } from "@tauri-apps/plugin-shell";
  import { open as chooseFile } from "@tauri-apps/plugin-dialog";
  import ChatMessageBubble from "./ChatMessageBubble.svelte";
  import AssistantDiagnostics from "./AssistantDiagnostics.svelte";
  import PageAssistantTools from "./PageAssistantTools.svelte";
  import AIEditPlanCard from "./AIEditPlanCard.svelte";
  import AssistantWorkflowCard from "./AssistantWorkflowCard.svelte";
  import {
    applyAssistantWorkflow, detectAssistantWorkflow, prepareAssistantWorkflow, WORKFLOW_LABELS, WORKFLOW_REQUESTS,
    type AssistantWorkflowKind, type WorkflowProposal,
  } from "../lib/assistantWorkflows";
  import ChatStatusTrail from "./ChatStatusTrail.svelte";
  import { isNearBottom, scrollToBottom } from "../lib/scrollToBottom";
  import { assistantModes, assistantProvider } from "./assistantPresentation";
  import { cycleChoice, registerChatComposer, type CycleStep } from "../lib/chatShortcuts";
  import { bindingAria, formatBinding } from "../lib/shortcuts";
  import { onShortcutsChanged, shortcutBindings } from "../lib/shortcutRegistry";
  import { getPage, listBlocks } from "../lib/api";
  import { isOriginalBookPage } from "../lib/books";
  import { aiHealthCheck, aiGetConfig, type AiConfig, type WebSource } from "../lib/knowledge";
  import { collectAssistantPlan } from "../lib/assistantPlanning";
  import { buildPlannerPrompt, hydratePlan, looksLikeEditRequest, parseEditPlan, type EditAction } from "../lib/aiActions";
  import { applyEditPlan, summarizeApplyResult, type BlockTarget } from "../lib/aiActionsApply";
  import { captureResearchSource } from "../lib/researchSource";
  import { pushUndo, runUndoOperation } from "../lib/undoStack";
  import { flushAllPageEditors, flushPageEditors, reloadPageEditors, withPageEditorsLocked } from "../lib/editorPersistence";
  import { assistantContextInfo, libraryChatAvailable, type AssistantContext, type AssistantContextInfo, type AssistantMode } from "../lib/assistant";
  import { libraryIndexStatus, subscribeLibraryIndexUpdated } from "../lib/libraryIndex";
  import {
    assistantConversationChanges, updateAssistantConversation, assistantConversationRunning,
    sendAssistantQuestion, stopAssistantConversation, newAssistantConversation, GRAPH_CONTEXT_LABEL,
    type AssistantThread,
    initializeAssistantModel,
  } from "../lib/assistantConversations";
  import { readingSelection } from "../lib/readingSelection";
  import { getLatestCurrentBlockAnchor, type CurrentBlockAnchor } from "../lib/currentBlockAnchor";
  import { selectionIntersectsTranscript } from "../lib/transcriptSelection";
  import { initialState, statusDisplay, statusTrail, finishedTrail } from "../lib/chatStatus";
  import type { ChatThinkingTone } from "../lib/chatMessage";
  import type { PageNavigationTarget } from "../lib/navigation";
  import {
    chatModelSettings, chatLocalModels, isEmbeddedSelection, releaseChatModel, modelSelectionValue, parseModelSelection, selectedEndpointModel,
    type ChatModelSettings, type LocalChatModel,
  } from "../lib/chatModels";
  import { persistConversation } from "../lib/assistantConversations";

  let { thread, active = true, compact = false, blockId = null, openTools = false,
    onNavigate = () => {}, onOpenSettings = () => {}, onExpand, onFindLinks,
  }: {
    thread: AssistantThread; active?: boolean; compact?: boolean; blockId?: string | null; openTools?: boolean;
    onNavigate?: (target: PageNavigationTarget) => void; onOpenSettings?: () => void;
    onExpand?: (id: string) => void;
    onFindLinks?: (page: { id: string; title: string }, exactOnly?: boolean) => void;
  } = $props();

  let info = $state<AssistantContextInfo | null>(null);
  let sourceError = $state("");
  let readOnlySource = $state(true);
  let sourceVerified = $state(false);
  let defaultConnected = $state(false);
  let modelSettings = $state<ChatModelSettings>({ connections: [], defaultModel: null });
  let modelsLoaded = $state(false);
  let modelsError = $state("");
  let localModels = $state<LocalChatModel[]>([]);
  let defaultResolving = $state(false);
  let defaultRequestKey = "";
  let releasing = $state(false);
  let releaseMessage = $state("");
  let defaultChecking = $state(true);
  let connectionError = $state("");
  let config = $state<AiConfig | null>(null);
  let anchor = $state<CurrentBlockAnchor | null>(null);
  let now = $state(Date.now());
  let reducedMotion = $state(false);
  let scrollEl: HTMLDivElement | undefined;
  let inputEl: HTMLTextAreaElement | undefined;
  let paneEl: HTMLElement | undefined;
  let footerEl: HTMLDivElement | undefined;
  let diagnostics = $state<{ openMenu: () => void }>();
  let modelNotice = $state<{ text: string; error: boolean } | null>(null);
  let libraryIndexEnabled = $state<boolean | null>(null);
  let libraryChatAllowed = $state<boolean | null>(null);
  let libraryIndexNote = $state("");
  let libraryChatNote = $state("");
  function updateModelNotice(notice: { text: string; error: boolean } | null) { modelNotice = notice; }
  let followAnswer = $state(true);
  let blockPreview = $state("");
  let planning = $state(false);
  let planningController = $state<AbortController | null>(null);
  let applyingPlan = $state(false);
  let planError = $state("");
  let planResult = $state("");
  let planLinks = $state<{ id: string; title: string }[]>([]);
  let pendingPlan = $state<{ request: string; actions: EditAction[] } | null>(null);
  let workflowChoice = $state<"auto" | AssistantWorkflowKind>("auto");
  let workflowRun = $state<{ controller: AbortController } | null>(null);
  let workflowProgress = $state("");
  let pendingWorkflow = $state<WorkflowProposal | null>(null);
  let pointerDown = false;
  let refocusPending = false;
  const view = $derived.by(() => {
    $assistantConversationChanges;
    return { ...thread, messages: thread.messages.map((message) => ({ ...message })) };
  });
  const running = $derived(assistantConversationRunning(view));
  const busy = $derived(running || planning || applyingPlan || !!workflowRun);
  const requestedWorkflow = $derived(workflowChoice === "auto" ? detectAssistantWorkflow(view.draft) : workflowChoice);
  const status = $derived(statusDisplay(view.state ?? initialState(), now, reducedMotion));
  const trail = $derived(statusTrail(view.state ?? initialState(), now, reducedMotion));
  const selectedModel = $derived(selectedEndpointModel(modelSettings, view.modelSelection));
  const embeddedSelection = $derived(isEmbeddedSelection(view.modelSelection) ? view.modelSelection : null);
  const modelSelectionKey = $derived(modelSelectionValue(view.modelSelection));
  const connected = $derived(!view.modelSelectionError && (embeddedSelection ? true : view.modelSelection ? !!selectedModel : defaultConnected));
  const checking = $derived(defaultResolving || (view.modelSelection ? !modelsLoaded : defaultChecking || !modelsLoaded));
  const provider = $derived(selectedModel
    ? { label: selectedModel.connection.name, detail: selectedModel.model.name || selectedModel.model.id }
    : embeddedSelection ? { label: "On this computer", detail: embeddedSelection.localModelPath.split(/[\\/]/).at(-1) || "Embedded model" }
    : assistantProvider(config));
  const contextPageId = $derived(thread.sourcePageId ?? ("pageId" in view.context ? view.context.pageId : null));
  const focusedBlockId = $derived(blockId ?? (anchor?.pageId === contextPageId ? anchor?.blockId : null));
  const workflowIdentity = $derived(JSON.stringify([thread.id, thread.graphPath, contextPageId, view.context]));
  const pageLabel = $derived(info?.isJournal ? "This day" : "This page");
  const selection = $derived(view.context.kind === "selection" ? view.context.selection : null);
  const scopeUnavailable = $derived(
    (view.context.kind === "selection" && (!view.context.selection.blockIds.length || !view.context.selection.text.trim()))
    || (["block", "section"].includes(view.context.kind) && !("blockId" in view.context && view.context.blockId))
  );
  const libraryContextActive = $derived(view.context.kind === "library");
  const libraryContextAvailable = $derived(libraryIndexEnabled !== false && libraryChatAllowed !== false);
  // One list drives both the menu and its keyboard cycle; `enabled` mirrors chooseContext.
  const contextChoices = $derived([
    { value: "selection", label: "Selection", enabled: !!view.selection && !view.selectionError },
    { value: "block", label: "Block including children", enabled: !!focusedBlockId && !!contextPageId },
    { value: "section", label: "Section / Chapter", enabled: !!info?.section && !!contextPageId },
    { value: "page", label: pageLabel, enabled: !!contextPageId },
    { value: "book", label: "Whole book", enabled: !!info?.book || (!!info?.isBook && !!contextPageId) },
    { value: "graph", label: GRAPH_CONTEXT_LABEL, enabled: true },
    { value: "library", label: "Library", enabled: libraryContextAvailable },
    { value: "none", label: "No notes", enabled: true },
  ]);
  let shortcutAnnouncement = $state("");
  const thinkingTone = $derived<ChatThinkingTone>(status.kind === "stalled" ? "stalled"
    : status.phase === "searching_web" || status.phase === "reading_sources" ? "web"
    : status.phase === "thinking" ? "thinking" : "working");


  async function refreshLibraryChatAvailability(selectionKey: string, conversationId: string): Promise<void> {
    try {
      const result = await libraryChatAvailable(parseModelSelection(selectionKey), conversationId);
      if (selectionKey !== modelSelectionKey || conversationId !== thread.id) return;
      libraryChatAllowed = result.available;
      libraryChatNote = result.available ? "" : (result.reason || "Library questions need a chat model on this computer.");
    } catch (cause) {
      if (selectionKey !== modelSelectionKey || conversationId !== thread.id) return;
      libraryChatAllowed = false;
      libraryChatNote = `Library context unavailable: ${String(cause)}`;
    }
  }

  $effect(() => {
    workflowIdentity;
    return () => untrack(() => {
      planningController?.abort();
      workflowRun?.controller.abort();
      workflowRun = null;
      pendingWorkflow = null;
      workflowProgress = "";
    });
  });


  $effect(() => {
    if (!active) return;
    let disposed = false;
    const refresh = async () => {
      try {
        const settings = await chatModelSettings();
        if (!disposed) { modelSettings = settings; modelsLoaded = true; modelsError = ""; }
      } catch (cause) {
        if (!disposed) modelsError = `Could not load Chat models: ${String(cause)}`;
      }
    };
    void refresh();
    window.addEventListener("chat-models-changed", refresh);
    return () => { disposed = true; window.removeEventListener("chat-models-changed", refresh); };
  });

  $effect(() => {
    if (!active || !modelsLoaded || view.modelSelection !== undefined) return;
    const destination = thread;
    const generation = destination.generation;
    const key = `${destination.id}:${generation}`;
    if (defaultRequestKey === key) return;
    defaultRequestKey = key;
    defaultResolving = true;
    void initializeAssistantModel(destination, modelSettings).catch(cause => {
      if (destination.modelSelection === undefined && destination.generation === generation) {
        destination.modelSelectionError = `Could not choose the default model: ${String(cause)}`;
      }
    }).finally(() => { if (defaultRequestKey === key) defaultResolving = false; updateAssistantConversation(); });
  });

  let configuredLabel = $state("Configured AI model");
  async function refreshConfiguredLabel() {
    try {
      const config = await aiGetConfig();
      if (!config?.enabled) { configuredLabel = "Configured AI model"; return; }
      if (config.mode === "cloud") {
        configuredLabel = `Cloud · ${config.cloud?.llm_model || "configured model"}`;
      } else if (config.local?.provider === "huggingface") {
        const file = (config.local.local_llm?.model || "").split(/[\\/]/).at(-1);
        configuredLabel = `Local · ${file || "auto-detected model"}`;
      } else {
        configuredLabel = `Network · ${config.local?.llm_model || "configured model"}`;
      }
    } catch { configuredLabel = "Configured AI model"; }
  }
  async function refreshLocalModels() {
    void refreshConfiguredLabel();
    try { localModels = await chatLocalModels(); }
    catch (cause) { modelsError = `Could not list local models: ${String(cause)}`; }
  }
  $effect(() => {
    if (!active) return;
    void refreshLocalModels();
    window.addEventListener("ai-configuration-changed", refreshLocalModels);
    return () => window.removeEventListener("ai-configuration-changed", refreshLocalModels);
  });
  async function browseChatModel() {
    try {
      const path = await chooseFile({ multiple: false, title: "Choose a local Chat GGUF", filters: [{ name: "GGUF model", extensions: ["gguf"] }] });
      if (typeof path !== "string") return;
      thread.modelSelection = { localModelPath: path };
      thread.modelSelectionError = null;
      releaseMessage = "";
      updateAssistantConversation();
      void persistConversation(thread);
    } catch (cause) { modelsError = `Could not choose a local model: ${String(cause)}`; }
  }

  async function releaseReservation() {
    if (!thread.modelSelection || busy || releasing) return;
    releasing = true; releaseMessage = ""; modelsError = "";
    try {
      await releaseChatModel(thread.modelSelection, thread.id);
      releaseMessage = "This conversation's reservation was released.";
    } catch (cause) { modelsError = `Could not release reservation: ${String(cause)}`; }
    finally { releasing = false; }
  }

  $effect(() => {
    if (!active) return;
    const selectionKey = modelSelectionKey;
    const conversationId = thread.id;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const refreshChat = () => { if (!disposed) void refreshLibraryChatAvailability(selectionKey, conversationId); };
    refreshChat();
    window.addEventListener("ai-configuration-changed", refreshChat);
    window.addEventListener("chat-models-changed", refreshChat);
    void libraryIndexStatus().then(status => {
      if (!disposed) { libraryIndexEnabled = status.enabled; libraryIndexNote = status.enabled ? "" : "Library index is off in Settings → Library."; }
    }).catch(cause => { if (!disposed) { libraryIndexEnabled = false; libraryIndexNote = `Library context unavailable: ${String(cause)}`; } });
    void subscribeLibraryIndexUpdated(status => {
      if (!disposed) { libraryIndexEnabled = status.enabled; libraryIndexNote = status.enabled ? "" : "Library index is off in Settings → Library."; }
    }, message => { if (!disposed) { libraryIndexEnabled = false; libraryIndexNote = `Library context unavailable: ${message}`; } }).then(stop => { unlisten = stop; }).catch(cause => {
      if (!disposed) { libraryIndexEnabled = false; libraryIndexNote = `Library context unavailable: ${String(cause)}`; }
    });
    return () => {
      disposed = true; unlisten?.();
      window.removeEventListener("ai-configuration-changed", refreshChat);
      window.removeEventListener("chat-models-changed", refreshChat);
    };
  });

  $effect(() => {
    if (!active) return;
    let disposed = false;
    async function refresh() {
      defaultChecking = true;
      const [healthResult, configResult] = await Promise.allSettled([aiHealthCheck(), aiGetConfig()]);
      if (disposed) return;
      defaultConnected = healthResult.status === "fulfilled" && healthResult.value.enabled && healthResult.value.llm_available;
      connectionError = healthResult.status === "rejected" ? `Could not check the model: ${String(healthResult.reason)}` : "";
      config = configResult.status === "fulfilled" ? configResult.value : null;
      defaultChecking = false;
    }
    void refresh();
    window.addEventListener("ai-configuration-changed", refresh);
    return () => { disposed = true; window.removeEventListener("ai-configuration-changed", refresh); };
  });

  $effect(() => {
    anchor = getLatestCurrentBlockAnchor();
    const changed = () => { anchor = getLatestCurrentBlockAnchor(); };
    window.addEventListener("page-content-focus-changed", changed);
    return () => window.removeEventListener("page-content-focus-changed", changed);
  });

  $effect(() => {
    const id = contextPageId;
    const graphPath = thread.graphPath;
    const block = focusedBlockId;
    if (!active) return;
    let disposed = false;
    info = null; sourceError = ""; sourceVerified = false;
    if (!id) return;
    void Promise.all([assistantContextInfo(graphPath, id, block ?? undefined), getPage({ id })]).then(([result, page]) => {
      if (disposed) return;
      if (result.pageId !== id) throw new Error("Source page changed. Select the context again.");
      info = result;
      readOnlySource = isOriginalBookPage(page);
      sourceVerified = true;
    }).catch((cause) => { if (!disposed) sourceError = `Could not read context: ${String(cause)}`; });
    return () => { disposed = true; };
  });

  $effect(() => {
    const context = view.context;
    blockPreview = "";
    if (context.kind !== "block" && context.kind !== "section") return;
    let disposed = false;
    void listBlocks(context.pageId).then((blocks) => {
      if (!disposed) blockPreview = blocks.find((block) => block.id === context.blockId)?.content ?? "This block is no longer available. Choose context again.";
    }).catch(() => { if (!disposed) blockPreview = "Could not preview this block."; });
    return () => { disposed = true; };
  });

  $effect(() => {
    const captured = $readingSelection;
    const destination = thread;
    if (untrack(() => assistantConversationRunning(destination))) return;
    if (!contextPageId || !captured.pageIds.includes(contextPageId)) return;
    destination.selection = captured.selection?.pageId === contextPageId ? captured.selection : null;
    destination.selectionError = captured.error;
    updateAssistantConversation();
  });

  $effect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    reducedMotion = mq.matches;
    const changed = () => { reducedMotion = mq.matches; };
    mq.addEventListener("change", changed);
    return () => mq.removeEventListener("change", changed);
  });

  $effect(() => {
    if (!active || !running) return;
    now = Date.now();
    const clock = setInterval(() => { now = Date.now(); }, 1000);
    return () => clearInterval(clock);
  });

  $effect(() => {
    view.messages;
    // A new step row grows the transcript just like a new message does, so the
    // trail has to drive the same follow-scroll or the live step slides out of
    // view exactly when it matters.
    trail.rows.length;
    if (!active || !followAnswer) return;
    void tick().then(() => {
      if (active && !window.getSelection()?.toString()) scrollToBottom(scrollEl);
    });
  });

  function resizeComposer() {
    if (!inputEl || !paneEl) return;
    const style = getComputedStyle(paneEl);
    const availableHeight = paneEl.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
    const maximum = Math.max(32, Math.floor(availableHeight / 2) - (footerEl?.offsetHeight ?? 64) - 2);
    inputEl.style.height = "0px";
    inputEl.style.height = `${Math.min(maximum, Math.max(48, inputEl.scrollHeight))}px`;
    inputEl.style.overflowY = inputEl.scrollHeight > maximum ? "auto" : "hidden";
  }
  $effect(() => {
    view.draft;
    active;
    void tick().then(resizeComposer);
  });
  $effect(() => {
    thread.id;
    if (!active || compact) return;
    void tick().then(() => { if (active && inputEl?.isConnected) inputEl.focus(); });
  });
  function restoreInputFocus(afterRun = false) {
    if (!active || compact || running || !inputEl?.isConnected || inputEl.disabled) return;
    if (pointerDown) { refocusPending = true; return; }
    if (selectionIntersectsTranscript(window.getSelection(), scrollEl ?? null)) return;
    const focused = document.activeElement;
    if (focused instanceof Element && focused !== inputEl
      && !(afterRun && focused.matches(".send-button"))
      && focused.closest("input, textarea, select, button, a, summary, [contenteditable=true], [role=separator]")) return;
    inputEl.focus();
  }
  function onInputBlur() {
    if (pointerDown) refocusPending = true;
    else requestAnimationFrame(() => restoreInputFocus());
  }
  $effect(() => {
    if (!active || compact) return;
    const down = () => { pointerDown = true; };
    const up = () => {
      pointerDown = false;
      if (refocusPending) { refocusPending = false; requestAnimationFrame(() => restoreInputFocus()); }
    };
    document.addEventListener("mousedown", down);
    document.addEventListener("mouseup", up);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("mouseup", up);
      pointerDown = false; refocusPending = false;
    };
  });
  $effect(() => {
    if (!active || compact || running) return;
    void tick().then(() => restoreInputFocus(true));
  });
  $effect(() => {
    if (!paneEl) return;
    const observer = new ResizeObserver(resizeComposer);
    observer.observe(paneEl);
    if (footerEl) observer.observe(footerEl);
    return () => observer.disconnect();
  });

  function chooseContext(kind: string) {
    if (busy) return;
    const pageId = contextPageId;
    let context: AssistantContext;
    let label = "";
    const title = info?.pageTitle || thread.sourcePageTitle || "Source";
    if (kind === "none") { context = { kind: "none" }; label = "No notes"; }
    else if (kind === "graph") { context = { kind: "graph" }; label = GRAPH_CONTEXT_LABEL; }
    else if (kind === "library" && libraryContextAvailable) { context = { kind: "library" }; label = "Library"; thread.mode = "answer"; }
    else if (kind === "page" && pageId) { context = { kind: "page", pageId }; label = `${pageLabel} · ${title}`; }
    else if (kind === "book" && info?.book) { context = { kind: "book", pageId: info.book.pageId }; label = `Whole book · ${info.book.title}`; }
    else if (kind === "book" && info?.isBook && pageId) { context = { kind: "book", pageId }; label = `Whole book · ${title}`; }
    else if (kind === "block" && focusedBlockId && pageId) {
      context = { kind: "block", pageId, blockId: focusedBlockId }; label = `Block including children · ${title}`;
    } else if (kind === "section" && info?.section && pageId) {
      context = { kind: "section", pageId, blockId: info.section.blockId }; label = `Section / Chapter · ${info.section.title} · ${title}`;
    } else if (kind === "selection" && view.selection && !view.selectionError) {
      context = { kind: "selection", pageId: view.selection.pageId, selection: { blockIds: [...view.selection.blockIds], text: view.selection.text } };
      label = `Selection · ${title}`;
    } else return;
    thread.context = context;
    thread.contextLabel = label;
    updateAssistantConversation();
  }

  // The menus' keys as set in Settings > Keyboard Shortcuts > Chat.
  let shortcutVersion = $state(0);
  $effect(() => onShortcutsChanged(() => { shortcutVersion += 1; }));
  const cycleKeys = $derived.by(() => {
    void shortcutVersion;
    return {
      context: { next: shortcutBindings("chat-context-next"), previous: shortcutBindings("chat-context-previous") },
      mode: { next: shortcutBindings("chat-mode-next"), previous: shortcutBindings("chat-mode-previous") },
    };
  });
  function cycleTitle(label: string, keys: { next: string[]; previous: string[] }): string {
    const parts = [
      keys.next.length ? `${keys.next.map(formatBinding).join(" or ")} next` : "",
      keys.previous.length ? `${keys.previous.map(formatBinding).join(" or ")} previous` : "",
    ].filter(Boolean);
    return parts.length ? `${label} (${parts.join(", ")})` : label;
  }
  /** Sequences such as `c n` have no ARIA form, so only combinations are listed. */
  function cycleAria(keys: { next: string[]; previous: string[] }): string | undefined {
    return [...keys.next, ...keys.previous].filter((binding) => !binding.includes(" ")).map(bindingAria).join(" ")
      || undefined;
  }
  function cycleContext(step: CycleStep) {
    if (busy) return;
    const next = cycleChoice(contextChoices, view.context.kind, step);
    if (!next) return;
    chooseContext(next);
    shortcutAnnouncement = `Notes context: ${thread.contextLabel}`;
  }
  function cycleMode(step: CycleStep) {
    if (busy || requestedWorkflow || libraryContextActive) return;
    const modes = (Object.keys(assistantModes) as AssistantMode[]).map((value) => ({ value, enabled: true }));
    const next = cycleChoice(modes, view.mode, step);
    if (!next) return;
    thread.mode = next;
    updateAssistantConversation();
    shortcutAnnouncement = `Answer mode: ${assistantModes[next].label}`;
  }
  $effect(() => {
    if (!active) return;
    return registerChatComposer({ root: () => paneEl, compact, cycleContext, cycleMode });
  });

  async function send() {
    if (busy || checking || !modelsLoaded || !connected || !thread.draft.trim()) return;
    const request = thread.draft.trim();
    followAnswer = true;
    inputEl?.focus();
    if (requestedWorkflow) { await proposeWorkflow(requestedWorkflow, request); return; }
    if (scopeUnavailable) return;
    // An instruction ("add that to my journal") should change notes, not produce
    // another paragraph of prose. Questions skip this entirely so ordinary chat
    // keeps its current latency.
    if (looksLikeEditRequest(request) && (await proposeEdits(request))) return;
    if (thread.context.kind === "library") {
      thread.mode = "answer";
      if (!libraryContextAvailable) {
        libraryChatNote ||= "Library questions need a chat model on this computer.";
        updateAssistantConversation();
        return;
      }
    }
    await sendAssistantQuestion(thread, thread.context, thread.contextLabel);
  }

  async function proposeWorkflow(kind: AssistantWorkflowKind, request: string) {
    const operation = { controller: new AbortController() };
    const destination = thread;
    const modelSelection = destination.modelSelection ? { ...destination.modelSelection } : null;
    workflowRun = operation;
    pendingWorkflow = null; pendingPlan = null; planError = ""; planResult = ""; planLinks = [];
    const current = () => workflowRun?.controller === operation.controller && !operation.controller.signal.aborted;
    try {
      await flushAllPageEditors();
      if (!current()) return;
      const proposal = await prepareAssistantWorkflow(kind, destination.graphPath, destination.context,
        contextPageId, request, { signal: operation.controller.signal, modelSelection, conversationId: destination.id,
          onProgress: message => { if (current()) workflowProgress = message; } });
      if (!current()) return;
      pendingWorkflow = proposal;
      destination.draft = "";
      workflowChoice = "auto";
      updateAssistantConversation();
      await tick();
      scrollToBottom(scrollEl);
    } catch (cause) {
      if (workflowRun?.controller !== operation.controller) return;
      planError = operation.controller.signal.aborted ? "Analysis stopped. No changes were saved."
        : `Could not prepare changes: ${cause instanceof Error ? cause.message : String(cause)}`;
    } finally {
      if (workflowRun?.controller === operation.controller) {
        workflowRun = null; workflowProgress = "";
      }
    }
  }

  function dismissWorkflow() {
    if (pendingWorkflow && !thread.draft.trim()) {
      thread.draft = pendingWorkflow.request;
      updateAssistantConversation();
    }
    pendingWorkflow = null; planError = "";
    inputEl?.focus();
  }

  async function applyWorkflow() {
    const proposal = pendingWorkflow;
    if (!proposal || busy) return;
    applyingPlan = true; planError = "";
    let refreshError = "";
    try {
      if (proposal.snapshot.graphPath !== thread.graphPath) throw new Error("The graph changed. Prepare the action again.");
      const apply = async () => {
        await flushAllPageEditors();
        const result = await applyAssistantWorkflow(proposal);
        pushUndo({ type: "insert_blocks", pageId: result.pageId, anchorBlockId: null,
          beforeContent: null, afterContent: null, insertedBlocks: result.insertedBlocks });
        return result;
      };
      const result = await runUndoOperation(() => proposal.snapshot.kind === "rewrite" && proposal.snapshot.sourcePageId
        ? withPageEditorsLocked(proposal.snapshot.sourcePageId, async () => {
            const result = await apply();
            try { await reloadPageEditors(result.pageId); }
            catch (cause) {
              console.error("ASK draft saved, but editor refresh failed", cause);
              refreshError = `The draft was saved, but the editor could not refresh: ${String(cause)}. Reopen the page before editing.`;
            }
            return result;
          }) : apply());
      window.dispatchEvent(new CustomEvent("page-content-reload-blocks", { detail: { pageId: result.pageId } }));
      planResult = `${result.pageCreated ? "Created reference page" : "Appended suggested rewrite"}: ${result.pageTitle}. Original sources unchanged. Undo removes the inserted blocks.`;
      planLinks = [{ id: result.pageId, title: result.pageTitle }];
      pendingWorkflow = null;
      planError = refreshError;
    } catch (cause) {
      planError = `Could not apply the changes: ${cause instanceof Error ? cause.message : String(cause)}`;
    } finally { applyingPlan = false; }
  }

  function chooseWorkflow(value: string) {
    if (busy || (value !== "auto" && !(value in WORKFLOW_LABELS))) return;
    workflowChoice = value as "auto" | AssistantWorkflowKind;
    if (value !== "auto" && (!thread.draft.trim() || Object.values(WORKFLOW_REQUESTS).includes(thread.draft))) {
      thread.draft = WORKFLOW_REQUESTS[value as AssistantWorkflowKind];
      updateAssistantConversation();
    }
    inputEl?.focus();
  }

  function lastAnswer(): string {
    return [...view.messages].reverse().find((message) => message.role === "assistant")?.content ?? "";
  }

  /**
   * Ask the model for an edit plan. Returns true when a card is showing.
   *
   * Only a valid non-action response falls through to ordinary chat.
   * Cancellation or provider errors must never start another model request.
   */
  async function proposeEdits(request: string): Promise<boolean> {
    const controller = new AbortController();
    const identity = workflowIdentity;
    planningController = controller;
    planning = true;
    planError = "";
    try {
      const answer = lastAnswer();
      const prompt = buildPlannerPrompt(request, answer, !!focusedBlockId);
      const response = await collectAssistantPlan(thread.graphPath, prompt, thread.context, controller.signal,
        thread.modelSelection ? { ...thread.modelSelection } : null, thread.id);
      const plan = hydratePlan(parseEditPlan(response), answer);
      if (!plan.actions.length) return false;
      pendingPlan = { request, actions: plan.actions };
      thread.draft = "";
      updateAssistantConversation();
      return true;
    } catch (cause) {
      if (controller.signal.aborted) {
        if (identity === workflowIdentity) planError = "Planning stopped. No changes were saved.";
        return true;
      }
      console.error("Could not plan edits:", cause);
      planError = `Could not plan edits: ${cause instanceof Error ? cause.message : String(cause)}`;
      return true;
    } finally {
      planningController = null;
      planning = false;
    }
  }

  function dismissPlan() {
    // Hand the request back so a near-miss can be rephrased instead of retyped.
    if (pendingPlan && !thread.draft.trim()) {
      thread.draft = pendingPlan.request;
      updateAssistantConversation();
    }
    pendingPlan = null;
    planError = "";
    inputEl?.focus();
  }

  async function captureBlockTarget(actions: EditAction[]): Promise<BlockTarget | null> {
    if (!actions.some((action) => action.type === "replace_block")) return null;
    if (!contextPageId || !focusedBlockId) throw new Error("This conversation is not attached to a block.");
    const source = await captureResearchSource(contextPageId, focusedBlockId);
    const target = source.snapshot.find((block) => block.id === focusedBlockId);
    if (!target) throw new Error("The block this conversation was about is no longer there.");
    return {
      graphPath: source.graphPath,
      pageId: source.pageId,
      blockId: focusedBlockId,
      content: target.content,
      snapshot: source.snapshot,
    };
  }

  async function applyPlan() {
    const plan = pendingPlan;
    if (!plan || applyingPlan) return;
    applyingPlan = true;
    planError = "";
    try {
      const actions = plan.actions.map((action) => ({ ...action, tags: [...action.tags] }));
      const blockTarget = await captureBlockTarget(actions);
      const run = () => applyEditPlan({ actions }, { blockTarget });
      // Only a block rewrite races an open editor; appends to other pages do not.
      const result = await runUndoOperation(() =>
        blockTarget
          ? withPageEditorsLocked(blockTarget.pageId, async () => {
              await flushPageEditors(blockTarget.pageId);
              return run();
            })
          : run()
      );

      for (const touched of new Set(result.applied.map((entry) => entry.pageId))) {
        window.dispatchEvent(new CustomEvent("page-content-reload-blocks", { detail: { pageId: touched } }));
      }
      for (const target of result.findLinks) onFindLinks?.({ id: target.pageId, title: target.title });

      if (result.applied.length) {
        planResult = summarizeApplyResult(result);
        planLinks = result.applied
          .filter((entry) => entry.pageTitle)
          .map((entry) => ({ id: entry.pageId, title: entry.pageTitle }));
        pendingPlan = null;
      } else {
        planError = result.errors.join("; ") || "Nothing was applied.";
      }
    } catch (cause) {
      planError = `Could not apply the changes: ${cause instanceof Error ? cause.message : String(cause)}`;
    } finally {
      applyingPlan = false;
    }
  }

  function shortcut(question: string) {
    if (busy) return;
    workflowChoice = "auto";
    thread.draft = question;
    updateAssistantConversation();
    inputEl?.focus();
  }
  function openLibrarySource(source: import("../lib/libraryIndex").LibrarySource) {
    window.dispatchEvent(new CustomEvent("grafium-open-library-source", { detail: {
      bookId: source.bookId, trackId: source.trackId, startMs: source.startMs, quote: source.quote, chapter: source.chapter,
    } }));
  }

  async function openWebSource(source: WebSource) {
    try {
      const url = new URL(source.url);
      if (!["https:", "http:"].includes(url.protocol)) throw new Error("Only HTTP and HTTPS sources can be opened.");
      await openExternal(url.href);
    } catch (cause) { thread.error = `Could not open source: ${String(cause)}`; updateAssistantConversation(); }
  }
</script>

<section class="assistant-conversation" class:compact aria-label="Chat conversation" bind:this={paneEl}>
  <header class="conversation-header">
    <div class="source-heading">
      <strong>{view.sourcePageTitle || "Chat"}</strong>
    </div>
    <div class="header-actions">
      {#if compact && onExpand}<button class="quiet-button" onclick={() => onExpand?.(thread.id)} title="Open this same conversation in full Chat">Expand</button>{/if}
      <button class="quiet-button" disabled={busy || (!view.messages.length && !view.draft)}
        onclick={() => { newAssistantConversation(thread); inputEl?.focus(); }}>New conversation</button>
    </div>
  </header>

  <div class="conversation-scroll chat-log" bind:this={scrollEl}
    onscroll={() => { followAnswer = isNearBottom(scrollEl); }}>
    {#if contextPageId && !readOnlySource}
      <div hidden={!sourceVerified} inert={!sourceVerified}>
        <PageAssistantTools pageId={contextPageId} pageTitle={info?.pageTitle || view.sourcePageTitle}
          blockId={focusedBlockId} {thread} {openTools} active={active && sourceVerified} {onFindLinks} {onNavigate} {onOpenSettings} />
      </div>
    {:else if contextPageId && info && readOnlySource}
      <p>Original books are read-only. Chat uses indexed book text; save your own writing in Notes rather than rewriting the book.</p>
    {/if}
    {#each view.messages as message, index}
      <div class="conversation-turn">
        {#if message.role === "assistant" && (message.contextLabel || message.mode)}
          <div class="answer-badges"><span>{message.contextLabel || "Context recorded for this answer"}</span><span>{assistantModes[message.mode ?? "answer"].label}</span></div>
        {/if}
        {#if message.role === "assistant"}
          {#if view.pendingIndex === index}
            <ChatStatusTrail {trail} note={view.note} meta={status.meta}
              notice={status.kind === "stalled" || status.kind === "error" ? status.label : ""} />
          {:else if message.steps?.length}
            <ChatStatusTrail trail={finishedTrail(message.steps)} collapsed />
          {/if}
        {/if}
        <ChatMessageBubble {message} {index} streaming={running && view.pendingIndex === index}
          animateCursor={status.animate} thinkingLabel={status.announce} {thinkingTone}
          trailed={view.pendingIndex === index && trail.any}
          onOpenSource={(source) => window.dispatchEvent(new CustomEvent("navigate-page", { detail: { pageName: source.page_title, targetBlockId: source.block_id } }))}
          onOpenWebSource={openWebSource} onOpenLibrarySource={openLibrarySource} />
      </div>
    {/each}
    {#if view.error}<p class="error-message" role="alert">{view.error}</p>{/if}
    {#if planning}<p class="status-message" role="status"><span class="shimmer">Working out what to change…</span></p>{/if}
    {#if workflowRun}<p class="status-message" role="status">{workflowProgress || "Preparing analysis…"} No notes are being changed.</p>{/if}
    {#if pendingWorkflow}
      <AssistantWorkflowCard proposal={pendingWorkflow} applying={applyingPlan} error={planError}
        onApply={applyWorkflow} onDismiss={dismissWorkflow}
        onEdit={update => { if (pendingWorkflow && !applyingPlan) pendingWorkflow = { ...pendingWorkflow, ...update }; }} />
    {/if}
    {#if pendingPlan}
      <AIEditPlanCard request={pendingPlan.request} actions={pendingPlan.actions}
        applying={applyingPlan} error={planError} onApply={applyPlan} onDismiss={dismissPlan} />
    {:else if planError && !pendingWorkflow}
      <p class="error-message" role="alert">{planError}</p>
    {/if}
    {#if planResult}
      <p class="status-message" role="status">
        {planResult}
        {#each planLinks as link}
          <button class="text-button" onclick={() => onNavigate({ id: link.id, title: link.title })}>Open {link.title}</button>
        {/each}
        <button class="text-button" onclick={() => { planResult = ""; planLinks = []; }}>Dismiss</button>
      </p>
    {/if}
    {#if view.state.kind === "cancelled"}<p class="status-message" role="status">Stopped. Any partial answer is kept above.</p>{/if}
    {#if sourceError}<p class="error-message" role="alert">{sourceError}</p>{/if}
    {#if connectionError && !view.modelSelection}<p class="error-message" role="alert">{connectionError}</p>{/if}
    {#if modelsError || view.modelSelectionError}<p class="error-message" role="alert">{modelsError || view.modelSelectionError}</p>{/if}
    {#if releaseMessage}<p class="status-message" role="status">{releaseMessage}</p>{/if}
    {#if view.modelSelection && !embeddedSelection && !selectedModel && modelsLoaded}<p class="error-message" role="alert">This chat's model is unavailable. Choose a model below or enable it in Settings.</p>{/if}
    {#if !checking && !connected}
      <p class="connection-notice">Connect a model to send questions. <button class="text-button" onclick={onOpenSettings}>Configure in Settings</button>. Drafts and manual Notes remain available.</p>
    {/if}
    {#if view.selectionError}<p class="error-message" role="alert">{view.selectionError}</p>{/if}
    {#if view.context.kind === "library"}<p class="status-message">Library chats are kept in memory only and are not saved to your graph.</p>{/if}
    {#if libraryContextActive && libraryContextAvailable}<p class="status-message">Library answers stay on this device; web search is off for Library questions.</p>{/if}
    {#if libraryIndexNote}<p class="status-message">{libraryIndexNote}</p>{/if}
    {#if libraryChatNote}<p class="status-message">{libraryChatNote}</p>{/if}
  </div>

  <div class="conversation-controls">
    {#if modelNotice}
      <div class="model-notice" class:error={modelNotice.error} role={modelNotice.error ? "alert" : "status"}>
        <span>{modelNotice.text}</span>
        <button type="button" class="text-button" onclick={() => diagnostics?.openMenu()}>Model status</button>
      </div>
    {/if}
    {#if view.selection && !view.selectionError && !busy}
      <button class="text-button refresh-context" onmousedown={(event) => event.preventDefault()} onclick={() => chooseContext("selection")}>Use selection</button>
    {/if}
    {#if !busy && view.context.kind === "block" && focusedBlockId && view.context.blockId !== focusedBlockId}
      <button class="text-button refresh-context" onclick={() => chooseContext("block")}>Use the newly focused block</button>
    {:else if !busy && view.context.kind === "section" && info?.section && view.context.blockId !== info.section.blockId}
      <button class="text-button refresh-context" onclick={() => chooseContext("section")}>Use section: {info.section.title}</button>
    {/if}
    {#if selection}<blockquote class="selection-preview">{selection.text}</blockquote>
    {:else if blockPreview}<blockquote class="selection-preview">{blockPreview}</blockquote>{/if}
    {#if requestedWorkflow}
      <p class="mode-hint">Action scope: {requestedWorkflow === "tasks" ? "all open tasks in this graph" : requestedWorkflow === "topics" ? "this page and saved Markdown notes in this graph" : "the selected writing on this page"}. Review before saving.</p>
    {/if}
    <form class="conversation-composer" role="group" aria-label="Chat composer" onsubmit={(event) => { event.preventDefault(); void send(); }}>
      <textarea bind:this={inputEl} aria-label="Message" placeholder="Ask a question or describe a task…" rows="2" value={view.draft}
        disabled={busy} onblur={onInputBlur}
        oninput={(event) => { thread.draft = event.currentTarget.value; updateAssistantConversation(); }}
        onkeydown={(event) => {
          if (event.key === "Enter" && !event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey && !event.isComposing) {
            event.preventDefault(); void send();
          }
        }}></textarea>
      <div class="composer-options" bind:this={footerEl}>
        <label class="model-choice"><span class="control-label">Chat model</span>
          <select aria-label="Chat model" value={modelSelectionValue(view.modelSelection)}
            disabled={busy || !modelsLoaded || releasing} onchange={event => {
              if (event.currentTarget.value === "local-refresh" || event.currentTarget.value === "local-browse") {
                const value = event.currentTarget.value;
                event.currentTarget.value = modelSelectionValue(thread.modelSelection);
                if (value === "local-refresh") void refreshLocalModels(); else void browseChatModel();
                return;
              }
              thread.modelSelection = parseModelSelection(event.currentTarget.value);
              thread.modelSelectionError = null;
              releaseMessage = "";
              updateAssistantConversation();
              void persistConversation(thread);
            }}>
            <option value="">{configuredLabel}</option>
            {#if view.modelSelection && !embeddedSelection && !selectedModel && "modelId" in view.modelSelection}
              <option value={modelSelectionValue(view.modelSelection)}>Unavailable: {view.modelSelection.modelId}</option>
            {/if}
            <optgroup label="Local — on this computer">
              {#if embeddedSelection && !localModels.some(model => model.localModelPath === embeddedSelection?.localModelPath)}
                <option value={modelSelectionValue(embeddedSelection)}>{provider.detail}</option>
              {/if}
              {#each localModels as model (model.localModelPath)}
                <option value={modelSelectionValue({ localModelPath: model.localModelPath })}>{model.name}</option>
              {/each}
              <option value="local-browse">Choose GGUF file…</option>
              <option value="local-refresh">Refresh local models</option>
            </optgroup>
            {#each modelSettings.connections as connection (connection.id)}
              <optgroup label={`Network — ${connection.name}`}>
                {#each connection.models as model (model.id)}
                  <option value={modelSelectionValue({ connectionId: connection.id, modelId: model.id })}>{model.name || model.id}</option>
                {/each}
              </optgroup>
            {/each}
          </select>
        </label>
        {#if selectedModel?.model.owned_by === "spark-model-gateway"}
          <button type="button" class="text-button" disabled={busy || releasing}
            title="Release only this conversation's Spark reservation; other conversations remain protected"
            onclick={releaseReservation}>{releasing ? "Releasing…" : "Release reservation"}</button>
        {/if}
        <label class="context-choice"><span class="control-label">Notes context</span>
          <select aria-label="Context" title={cycleTitle(`Notes to include: ${view.contextLabel}`, cycleKeys.context)}
            aria-keyshortcuts={cycleAria(cycleKeys.context)}
            value={view.context.kind} disabled={busy} onchange={(event) => chooseContext(event.currentTarget.value)}>
            {#each contextChoices as choice (choice.value)}<option value={choice.value} disabled={!choice.enabled}>{choice.label}</option>{/each}
          </select>
        </label>
        <label class="mode-choice"><span class="control-label">Answer mode</span>
          <select aria-label="Mode" value={libraryContextActive ? "answer" : view.mode} disabled={busy || !!requestedWorkflow || libraryContextActive} title={libraryContextActive && libraryContextAvailable ? "Library answers stay on this device; web search is off for Library questions." : cycleTitle(assistantModes[view.mode].description, cycleKeys.mode)}
            aria-keyshortcuts={cycleAria(cycleKeys.mode)}
            onchange={(event) => { thread.mode = event.currentTarget.value as AssistantMode; updateAssistantConversation(); }}>
            {#each Object.entries(assistantModes) as [mode, choice]}<option value={mode} disabled={libraryContextActive && mode !== "answer"}>{choice.label}</option>{/each}
          </select>
        </label>
        <span class="control-label" aria-live="polite">{shortcutAnnouncement}</span>
        <label class="workflow-choice"><span class="control-label">Prompts and actions</span>
          <select aria-label="ASK action" title="Choose a prompt or a reviewable note action" value={workflowChoice} disabled={busy}
            onchange={event => {
              const prompts: Record<string, string> = {
                summary: "Summarize the main ideas in the chosen context.",
                explain: "Explain the main idea in the chosen context, with an example.",
                compare: "Compare the ideas in the chosen context: ",
              };
              const question = prompts[event.currentTarget.value];
              if (question) { shortcut(question); event.currentTarget.value = "auto"; }
              else chooseWorkflow(event.currentTarget.value);
            }}>
            <option value="auto">Actions</option>
            <optgroup label="Draft a question"><option value="summary">Summary</option><option value="explain">Explain</option><option value="compare">Compare</option></optgroup>
            <optgroup label="Reviewable changes">{#each Object.entries(WORKFLOW_LABELS) as [kind, label]}<option value={kind}>{label}</option>{/each}</optgroup>
          </select>
        </label>
        <div class="send-actions">
          {#if selectedModel || embeddedSelection}
            <button type="button" class="quiet-button" title={embeddedSelection
              ? `${provider.detail}. Uses the shared local worker and existing acceleration settings. Loads when you send.`
              : `${provider.detail}. Requests go only to this endpoint. A cold model may take several minutes to load.`}
              onclick={onOpenSettings}>{embeddedSelection ? "Embedded model" : "Server model"}</button>
          {:else}{#key thread.graphPath}
            <AssistantDiagnostics bind:this={diagnostics} {active} running={busy} {provider} {connected} {checking}
              noNotesExcludesHistory={view.context.kind === "none" && view.messages.length > 0}
              onNotice={updateModelNotice} {onOpenSettings} />
          {/key}{/if}
          {#if workflowRun || running || planning}
            <button type="button" class="send-button stop-button"
              aria-label={workflowRun ? "Stop analysis" : "Stop"} title={workflowRun ? "Stop analysis" : planning ? "Stop planning" : "Stop generating"}
              disabled={!!workflowRun?.controller.signal.aborted || !!planningController?.signal.aborted}
              onclick={() => { if (workflowRun) workflowRun.controller.abort(); else if (planningController) planningController.abort(); else void stopAssistantConversation(thread); }}>
              <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" /></svg>
            </button>
          {:else}
            <button class="send-button" type="submit"
              aria-label={applyingPlan ? "Saving changes" : "Send"}
              title={applyingPlan ? "Saving reviewed changes" : "Send message (Enter)"}
              disabled={!view.draft.trim() || !connected || checking || !modelsLoaded || (scopeUnavailable && !requestedWorkflow) || busy}>
              {#if applyingPlan}
                <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="8" stroke-dasharray="12 6" /></svg>
              {:else}
                <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5m-6 6 6-6 6 6" /></svg>
              {/if}
            </button>
          {/if}
        </div>
      </div>
    </form>
    {#if requestedWorkflow || workflowRun}
      <p class="mode-hint">Analysis uses the selected Chat model without web searches. Large scopes require multiple model requests.</p>
    {:else if view.mode !== "answer"}
      <p class="mode-hint">{assistantModes[view.mode].description}</p>
    {/if}
  </div>
</section>

<style>
  .assistant-conversation { --chat-outline: color-mix(in srgb, var(--text-secondary) 42%, var(--bg-primary)); display: flex; flex-direction: column; flex: 1; height: 100%; min-width: 0; min-height: 0; box-sizing: border-box; padding: 10px; border: 1px solid var(--chat-outline); border-radius: 10px; gap: 10px; color: var(--text-primary); background: var(--bg-primary); font-size: 13px; container-type: inline-size; }
  .conversation-header { display: flex; flex-wrap: wrap; align-items: start; justify-content: space-between; gap: 8px; flex-shrink: 0; }
  .source-heading { min-width: 0; flex: 1 1 180px; display: grid; gap: 4px; }
  .source-heading strong { font-size: 15px; overflow-wrap: anywhere; }
  .header-actions { display: flex; flex-wrap: wrap; gap: 6px; }
  button, textarea, select { font: inherit; }
  button { cursor: pointer; border-radius: 5px; }
  button:disabled, select:disabled { cursor: default; opacity: .55; }
  button:focus-visible, select:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  textarea:focus-visible { outline: none; }
  .quiet-button { color: var(--text-primary); background: var(--bg-primary); border: 1px solid var(--border); padding: 5px 8px; }
  .quiet-button:hover:not(:disabled) { background: var(--bg-hover); }
  .conversation-scroll { flex: 1; min-height: 40px; overflow-y: auto; overflow-x: hidden; display: flex; flex-direction: column; gap: 12px; overscroll-behavior: contain; padding-bottom: 14px; }
  .conversation-scroll > :global(*) { flex-shrink: 0; }
  .conversation-turn { min-width: 0; }
  .conversation-scroll :global(.msg) { min-width: 0; overflow-wrap: anywhere; }
  .conversation-scroll :global(.msg pre), .conversation-scroll :global(.msg table) { max-width: 100%; overflow-x: auto; }
  .answer-badges { display: flex; flex-wrap: wrap; gap: 4px 12px; color: var(--text-secondary); font-size: 11px; margin-bottom: 5px; }
  .conversation-controls { flex-shrink: 0; min-height: 0; display: flex; flex-direction: column; gap: 6px; min-width: 0; max-height: 62%; overflow-y: auto; }
  .control-label { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .text-button { border: none; background: transparent; color: var(--accent); padding: 0; text-decoration: underline; flex-shrink: 0; }
  .refresh-context { align-self: flex-start; font-size: 12px; }
  .selection-preview { margin: 0; font-size: 12px; line-height: 1.4; max-height: 56px; overflow: auto; border-left: 1px solid var(--border); padding-left: 8px; color: var(--text-secondary); overflow-wrap: anywhere; flex-shrink: 0; }
  .conversation-composer { border: 1px solid var(--chat-outline); background: var(--bg-secondary); border-radius: 9px; min-width: 0; flex-shrink: 0; }
  .conversation-composer:focus-within { border-color: var(--text-secondary); }
  textarea { display: block; box-sizing: border-box; width: 100%; height: 64px; min-height: 32px; resize: none; border: none; padding: 10px; color: var(--text-primary); background: transparent; line-height: 1.5; }
  textarea::placeholder { color: var(--text-secondary); }
  .composer-options { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; padding: 4px; }
  .composer-options label { display: flex; flex: 1 1 100px; min-width: 0; color: var(--text-secondary); font-size: 12px; }
  .composer-options .mode-choice { flex-basis: 120px; }
  .composer-options .workflow-choice { flex: 0 1 86px; }
  select { width: 100%; min-width: 0; height: 30px; color: var(--text-primary); background-color: var(--bg-primary); border: 1px solid var(--border); padding: 4px; border-radius: 5px; }
  .send-actions { display: flex; flex: 0 0 auto; align-items: center; gap: 4px; margin-left: auto; }
  .send-button { display: inline-flex; align-items: center; justify-content: center; flex: 0 0 32px; width: 32px; height: 32px; border: 1px solid transparent; border-radius: 50%; padding: 0; color: var(--btn-primary-fg, var(--bg-primary)); background: var(--btn-primary-bg, var(--accent)); }
  .send-button:hover:not(:disabled) { filter: brightness(1.1); }
  .stop-button { background: var(--bg-secondary); color: var(--text-primary); border-color: var(--border); }
  .error-message { color: var(--danger, #c0392b); overflow-wrap: anywhere; margin: 0; font-size: 12px; line-height: 1.5; }
  .connection-notice, .mode-hint, .status-message { margin: 0; line-height: 1.5; overflow-wrap: anywhere; font-size: 12px; color: var(--text-secondary); }
  .model-notice { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 8px; color: var(--text-secondary); font-size: 12px; }
  .model-notice.error { color: var(--danger); }
  @container (max-width: 380px) { .composer-options .context-choice, .composer-options .mode-choice { flex-basis: calc(50% - 4px); } .composer-options .workflow-choice { flex-basis: 120px; } }
  @media (max-height: 550px) { .selection-preview { max-height: 28px; } .mode-hint { display: none; } .assistant-conversation { gap: 6px; } }
</style>
