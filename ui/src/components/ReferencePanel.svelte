<script lang="ts">
  import AssistantConversation from "./AssistantConversation.svelte";
  import ReadingNotesPanel from "./ReadingNotesPanel.svelte";
  import AnalysisPanel from "./AnalysisPanel.svelte";
  import BookNotesPanel from "./BookNotesPanel.svelte";
  import SyncConflictResolution from "./SyncConflictResolution.svelte";
  import PendingMergeList from "./PendingMergeList.svelte";
  import { getGraphInfo, getPage } from "../lib/api";
  import { isOriginalBookPage, isBookAnnotationPage, bookAnnotationTarget } from "../lib/books";
  import { assistantContextInfo } from "../lib/assistant";
  import { getSourceConversation, getAssistantConversation, type AssistantThread } from "../lib/assistantConversations";
  import { getLatestCurrentBlockAnchor, type CurrentBlockAnchor } from "../lib/currentBlockAnchor";
  import type { PageNavigationTarget } from "../lib/navigation";
  import { loadSyncAttention, type PendingMergeNote, type SyncConflict } from "../lib/sync";
  import { syncConflictTarget } from "../lib/syncConflictTarget";
  import { refreshConflictCount, setConflictCount, shouldShowConflicts, syncActivity } from "../lib/syncActivity.svelte";

  let {
    visible = false, pageId = "", pageTitle = "", originalBook = false, conversationId = null, initialTab, focusTrigger = 0,
    noteFocusLabel = null, noteFocusPageId = null, noteFocusTrigger = 0,
    width = 380, preferFocusedPageForPageScope = false, onClose = () => {},
    onNavigate = () => {}, onFindLinks, onExpandConversation, onOpenSettings = () => onNavigate("__settings__"),
  }: {
    visible?: boolean; pageId?: string; pageTitle?: string; originalBook?: boolean; conversationId?: string | null;
    initialTab?: "chat" | "notes" | "references" | "ask" | "writing" | "search" | "conflicts" | "analysis"; focusTrigger?: number;
    noteFocusLabel?: string | null; noteFocusPageId?: string | null; noteFocusTrigger?: number;
    width?: number; preferFocusedPageForPageScope?: boolean; onClose?: () => void;
    onNavigate?: (target: PageNavigationTarget) => void;
    onFindLinks?: (page: { id: string; title: string }, exactOnly?: boolean) => void;
    onExpandConversation?: (id: string) => void; onOpenSettings?: () => void;
  } = $props();

  let activeTab = $state<"chat" | "notes" | "analysis" | "conflicts">("chat");
  let conflicts = $state<SyncConflict[]>([]);
  // Notes holding merge markers: resolved by editing the note, not by choosing a side.
  let pendingMerges = $state<PendingMergeNote[]>([]);
  let conflictsLoading = $state(false);
  let conflictError = $state("");
  let resolvingConflict = $state<SyncConflict | null>(null);
  // An explicit request for the Conflicts tab wins over the automatic rule, so
  // that a caller can always send the user there (e.g. from a sync report).
  let conflictsRequested = $state(false);
  let toolsRequested = $state(false);
  let askBlockAnchor = $state<CurrentBlockAnchor | null>(null);
  let thread = $state.raw<AssistantThread | null>(null);
  let sourceError = $state("");
  let sourceReady = $state(false);
  let resolvedSource = $state<{ id: string; originalBook: boolean; isAnnotation: boolean; annotation: ReturnType<typeof bookAnnotationTarget> } | null>(null);
  const requestedConversation = $derived(conversationId ? getAssistantConversation(conversationId) : undefined);
  const sourcePageId = $derived(requestedConversation?.sourcePageId ?? (preferFocusedPageForPageScope ? askBlockAnchor?.pageId ?? pageId : pageId));
  const sourceBlockId = $derived(askBlockAnchor?.pageId === sourcePageId ? askBlockAnchor.blockId : null);
  // The Conflicts tab is conditional: it is only worth a permanent slot when a
  // sync is running, conflicts are outstanding, or a sync just finished.
  const conflictsTabVisible = $derived(conflictsRequested || shouldShowConflicts());

  $effect(() => {
    focusTrigger;
    if (!initialTab) return;
    activeTab = initialTab === "notes" ? "notes" : initialTab === "conflicts" ? "conflicts" : initialTab === "analysis" ? "analysis" : "chat";
    if (initialTab === "conflicts") conflictsRequested = true;
    toolsRequested = initialTab === "writing";
  });
  async function loadConflicts() {
    conflictsLoading = true;
    conflictError = "";
    try {
      const attention = await loadSyncAttention();
      conflicts = attention.conflicts;
      pendingMerges = attention.pendingMerges;
      setConflictCount(conflicts.length + pendingMerges.length);
    } catch (error) {
      conflictError = `Could not load sync conflicts: ${String(error)}`;
      console.error("Failed to load sync conflicts:", error);
    } finally {
      conflictsLoading = false;
    }
  }
  async function openSyncedNote(relPath: string, unavailable: string) {
    const target = syncConflictTarget(relPath);
    if (!target) return;
    conflictError = "";
    try {
      const page = await getPage(target);
      onNavigate({ id: page.id });
    } catch (cause) {
      conflictError = `${unavailable} ${String(cause)}`;
    }
  }
  const openConflict = (conflict: SyncConflict) => openSyncedNote(conflict.rel_path,
    "This conflict's source is unavailable. Compare the preserved files in the graph folder.");
  const openPendingMerge = (note: PendingMergeNote) => openSyncedNote(note.rel_path, "This note is unavailable.");
  function selectTab(tab: "chat" | "notes" | "analysis" | "conflicts") {
    activeTab = tab;
    if (tab === "conflicts") void loadConflicts();
    else conflictsRequested = false;
  }
  $effect(() => {
    // Opening the panel re-checks conflicts so the tab can reveal itself
    // without the user having to know it might be there.
    if (visible) void refreshConflictCount();
  });
  $effect(() => {
    // Reload while the tab is showing, and again whenever a sync lands, so the
    // list and its badge stay honest without the user re-clicking the tab.
    syncActivity.lastCompletedAt;
    if (visible && activeTab === "conflicts") void loadConflicts();
  });
  $effect(() => {
    // Conflicts all resolved and the grace period elapsed — don't strand the
    // user on a tab that is no longer offered.
    if (activeTab === "conflicts" && !conflictsTabVisible) activeTab = "chat";
  });
  $effect(() => {
    pageId;
    askBlockAnchor = getLatestCurrentBlockAnchor();
    const changed = () => { askBlockAnchor = getLatestCurrentBlockAnchor(); };
    window.addEventListener("page-content-focus-changed", changed);
    return () => window.removeEventListener("page-content-focus-changed", changed);
  });
  $effect(() => {
    const id = sourcePageId;
    const requested = requestedConversation;
    const title = id === pageId ? pageTitle : "";
    if (!visible) return;
    let disposed = false;
    sourceError = "";
    sourceReady = false;
    resolvedSource = null;
    if (!id && !requested) { thread = null; return; }
    void (async () => {
      try {
        const graph = await getGraphInfo();
        if (disposed) return;
        if (id) {
          const page = await getPage({ id });
          if (disposed) return;
          resolvedSource = { id, originalBook: isOriginalBookPage(page), isAnnotation: isBookAnnotationPage(page), annotation: bookAnnotationTarget(page) };
        }
        if (requested) {
          if (requested.graphPath !== graph.path) throw new Error("Return to the original graph to open this conversation.");
          thread = requested;
          sourceReady = true;
          return;
        }
        if (!id) { thread = null; return; }
        const info = await assistantContextInfo(graph.path, id);
        if (disposed) return;
        const isBookRoot = info.isBook && (!info.book || info.book.pageId === id);
        thread = getSourceConversation(graph.path, id, info.pageTitle || title, isBookRoot);
        sourceReady = true;
      } catch (cause) {
        if (disposed) return;
        sourceError = `Could not read source details: ${String(cause)}`;
      }
    })();
    return () => { disposed = true; };
  });
</script>

{#if visible}
  <aside class="reference-panel" style:width="{width}px" aria-label="Reading panel"
    data-help-context={activeTab === "conflicts" ? "sync" : undefined}>
    <header class="panel-header">
      <div class="panel-tabs" role="tablist" aria-label="Reading panel tabs">
        <button role="tab" aria-selected={activeTab === "chat"} class:active={activeTab === "chat"} onclick={() => selectTab("chat")}>Chat (AI)</button>
        <button role="tab" aria-selected={activeTab === "notes"} class:active={activeTab === "notes"} onclick={() => selectTab("notes")}>Notes</button>
        <button role="tab" aria-selected={activeTab === "analysis"} class:active={activeTab === "analysis"} onclick={() => selectTab("analysis")}>Analysis</button>
        {#if conflictsTabVisible}
          <button role="tab" aria-selected={activeTab === "conflicts"} class:active={activeTab === "conflicts"} onclick={() => selectTab("conflicts")}>
            Conflicts{syncActivity.conflictCount ? ` (${syncActivity.conflictCount})` : ""}
          </button>
        {/if}
      </div>
      <button class="close-btn" onclick={onClose} aria-label="Close reading panel">×</button>
    </header>
    <div class="panel-content">
      {#if activeTab === "notes"}
        {#if resolvedSource?.id === sourcePageId && resolvedSource.annotation}
          <BookNotesPanel pageId={resolvedSource.annotation.bookId} {pageTitle}
            focusNoteId={resolvedSource.annotation.noteId} active={visible} {onNavigate} />
        {:else if resolvedSource?.id === sourcePageId && resolvedSource.isAnnotation}
          <p role="alert">This annotation's book reference is unavailable. No file was changed.</p>
        {:else if (originalBook && sourcePageId === pageId) || (resolvedSource?.id === sourcePageId && resolvedSource.originalBook)}
          <BookNotesPanel pageId={sourcePageId} {pageTitle} active={visible} {onNavigate} />
        {:else if sourcePageId !== pageId && resolvedSource?.id !== sourcePageId}
          <p role={sourceError ? "alert" : "status"}>{sourceError || "Opening reading notes..."}</p>
        {:else}
        <ReadingNotesPanel pageId={sourcePageId} pageTitle={sourcePageId === pageId ? pageTitle : ""}
          active={visible && activeTab === "notes"} {onNavigate}
          initialNoteLabel={noteFocusLabel} initialNotePageId={noteFocusPageId} {noteFocusTrigger} />
        {/if}
      {/if}
      {#if activeTab === "analysis"}
        <AnalysisPanel pageId={sourcePageId} pageTitle={sourcePageId === pageId ? pageTitle : ""} />
      {/if}
      {#if activeTab === "conflicts"}
        <div class="conflicts-panel">
          {#if conflicts.length > 0}
            <p>Compare the files, then choose Resolve to explicitly keep the current local or remote version, including a deletion. Editing a note alone does not resolve its conflict.</p>
          {/if}
          {#if conflictError}<p class="error" role="alert">{conflictError}</p>{/if}
          {#if conflictsLoading}
            <p class="shimmer" role="status">Loading conflicts…</p>
          {:else if conflicts.length === 0 && pendingMerges.length === 0}
            <p role="status">{syncActivity.running > 0 ? "Sync in progress…" : "No unresolved sync conflicts."}</p>
          {:else}
            {#if pendingMerges.length > 0}
              <PendingMergeList notes={pendingMerges} onOpen={openPendingMerge} />
            {/if}
            {#each conflicts as conflict}
              <div class="conflict-entry">
                <button
                  class="conflict-item"
                  disabled={!syncConflictTarget(conflict.rel_path)}
                  onclick={() => openConflict(conflict)}
                >
                  <strong>{conflict.rel_path}</strong>
                  <span>{conflict.target_name}</span>
                  <span>Preserved copy: {conflict.backup_path}</span>
                </button>
                <button onclick={() => (resolvingConflict = conflict)} aria-label={`Resolve ${conflict.rel_path}`}>Resolve</button>
              </div>
            {/each}
          {/if}
        </div>
      {/if}
      {#if thread}
        <!-- Keep source-bound tool previews alive across navigation and Notes. -->
        <div class="conversation-host" hidden={activeTab !== "chat" || !sourceReady} inert={activeTab !== "chat" || !sourceReady}>
          <AssistantConversation {thread} compact active={visible && activeTab === "chat" && sourceReady}
            blockId={sourceReady ? sourceBlockId : null} openTools={toolsRequested}
            {onNavigate} {onFindLinks} {onOpenSettings} onExpand={onExpandConversation} />
        </div>
      {/if}
      {#if activeTab === "chat"}
        {#if !thread && !sourcePageId}
          <p>Open a page, book, or journal day to start a conversation about it. For a general question, open full Chat.</p>
        {:else if !sourceReady && !sourceError}<p role="status">Opening this source’s conversation…</p>{/if}
        {#if sourceError}<p class="error" role="alert">{sourceError}</p>{/if}
      {/if}
    </div>
  </aside>
{/if}

{#if visible && resolvingConflict}
  <SyncConflictResolution conflict={resolvingConflict}
    onClose={() => (resolvingConflict = null)}
    onResolved={() => {
      resolvingConflict = null;
      void loadConflicts();
    }} />
{/if}

<style>
  .reference-panel { position: fixed; top: 0; right: 0; bottom: 0; max-width: calc(100vw - 24px); background: var(--bg-secondary); border-left: 1px solid var(--border); display: flex; flex-direction: column; z-index: 1000; overflow: hidden; }
  .panel-header { display: flex; align-items: center; justify-content: space-between; padding: 8px 12px; border-bottom: 1px solid var(--border); flex-shrink: 0; }
  .panel-tabs { display: flex; flex-wrap: wrap; gap: 4px; }
  button { background: none; border: none; color: var(--text-secondary); padding: 6px 12px; border-radius: 4px; cursor: pointer; font: inherit; font-size: 13px; }
  button:hover { background: var(--bg-hover); color: var(--text-primary); }
  button.active { color: var(--text-primary); background: var(--bg-active, var(--bg-hover)); }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .close-btn { font-size: 20px; padding: 2px 8px; }
  .panel-content { flex: 1; min-height: 0; min-width: 0; overflow: hidden; padding: 12px; display: flex; flex-direction: column; }
  .conversation-host { display: flex; flex: 1; min-height: 0; min-width: 0; }
  .conversation-host[hidden] { display: none; }
  p { font-size: 13px; line-height: 1.5; color: var(--text-secondary); overflow-wrap: anywhere; }
  .error { color: var(--danger, #c0392b); }
  .conflicts-panel { overflow: auto; }
  .conflicts-panel p { margin: 0 0 10px; }
  .conflict-item { display: flex; flex-direction: column; align-items: flex-start; width: 100%; text-align: left; gap: 2px; margin-bottom: 6px; }
  .conflict-item span { color: var(--text-secondary); font-size: 11px; }
  .conflict-entry { padding-bottom: 10px; border-bottom: 1px solid var(--border); margin-bottom: 10px; }
</style>
