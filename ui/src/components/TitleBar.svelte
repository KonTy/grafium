<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import AppMenu from "./AppMenu.svelte";
  import JobActivity from "./JobActivity.svelte";
  const isAndroidClient = typeof navigator !== "undefined" && /Android/i.test(navigator.userAgent);
  import { shortcutTitle, shortcutAria } from "../lib/shortcuts";

  interface Props {
    sidebarVisible?: boolean;
    sidebarWidth?: number;
    uiZoom?: number;
    canGoBack?: boolean;
    canGoForward?: boolean;
    onGoBack?: () => void;
    onGoForward?: () => void;
    onToggleReferencePanel?: () => void;
    showJournalActions?: boolean;
    onGoToDate?: () => void;
    onGoToLink?: () => void;
    onOpenSearch?: () => void;
    onOpenJobs?: () => void;
    onOpenSettings?: () => void;
    onPrint?: () => void;
    onZoomIn?: () => void;
    onZoomOut?: () => void;
    onZoomReset?: () => void;
    onStartInk?: (() => void) | null;
  }

  let {
    sidebarVisible = true,
    sidebarWidth = 260,
    uiZoom = 1,
    canGoBack = false,
    canGoForward = false,
    onGoBack = () => {},
    onGoForward = () => {},
    onToggleReferencePanel = () => {},
    showJournalActions = false,
    onGoToDate = () => {},
    onGoToLink = () => {},
    onOpenSearch = () => {},
    onOpenJobs = () => {},
    onOpenSettings = () => {},
    onPrint = () => {},
    onZoomIn = () => {},
    onZoomOut = () => {},
    onZoomReset = () => {},
    onStartInk = null,
  }: Props = $props();

  const appWindow = getCurrentWindow();

  let isMaximized = $state(false);

  $effect(() => {
    appWindow.isMaximized().then((v) => (isMaximized = v));
  });

  async function minimize() {
    await appWindow.minimize();
  }

  async function toggleMaximize() {
    await appWindow.toggleMaximize();
    isMaximized = await appWindow.isMaximized();
  }

  async function close() {
    await appWindow.close();
  }
</script>

<div class="titlebar" data-tauri-drag-region>
  <div
    class="titlebar-left"
    class:collapsed={!sidebarVisible}
    style={`width: ${sidebarVisible ? sidebarWidth : 52}px;`}
    data-tauri-drag-region
  ></div>

  <div class="titlebar-right" data-tauri-drag-region>
    <AppMenu {uiZoom} onZoomIn={onZoomIn} onZoomOut={onZoomOut} onZoomReset={onZoomReset} onOpenSettings={onOpenSettings} onPrint={onPrint} />
    <div class="nav-controls" data-tauri-drag-region="false">
      <button class="titlebar-btn nav-btn" data-tauri-drag-region="false" onclick={onGoBack} title={shortcutTitle("Back", "go-backward")} aria-label="Back" aria-keyshortcuts={shortcutAria("go-backward")} disabled={!canGoBack}>
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
          <path d="M7.5 2.5L4 6l3.5 3.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
      <button class="titlebar-btn nav-btn" data-tauri-drag-region="false" onclick={onGoForward} title={shortcutTitle("Forward", "go-forward")} aria-label="Forward" aria-keyshortcuts={shortcutAria("go-forward")} disabled={!canGoForward}>
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
          <path d="M4.5 2.5L8 6 4.5 9.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
    </div>
    {#if showJournalActions}
      <button
        class="titlebar-btn"
        data-journal-date-action
        data-tauri-drag-region="false"
        onclick={onGoToDate}
        title={shortcutTitle("Go to date", "go-journal-date")}
        aria-keyshortcuts={shortcutAria("go-journal-date")}
        aria-label="Go to date"
        aria-haspopup="dialog"
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="5" width="18" height="16" rx="2" />
          <path d="M16 3v4M8 3v4M3 11h18" />
        </svg>
      </button>
      <button
        class="titlebar-btn"
        data-tauri-drag-region="false"
        onclick={onGoToLink}
        title={shortcutTitle("Go to link", "go-link")}
        aria-keyshortcuts={shortcutAria("go-link")}
        aria-label="Go to link"
        aria-haspopup="dialog"
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M10 13a5 5 0 0 0 7 .2l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7-.2l-3 3a5 5 0 0 0 7 7l1.7-1.7" />
        </svg>
      </button>
    {/if}
    <button class="titlebar-btn" data-tauri-drag-region="false" onclick={onOpenSearch} title={shortcutTitle("Search", "search-global")} aria-label="Search" aria-keyshortcuts={shortcutAria("search-global")}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <circle cx="11" cy="11" r="8"></circle>
        <path d="m21 21-4.35-4.35"></path>
      </svg>
    </button>
    {#if onStartInk}
      <button class="titlebar-btn" data-tauri-drag-region="false" onclick={onStartInk} title="Write or draw by hand with a stylus" aria-label="Write or draw by hand">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9" /><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" /></svg>
      </button>
    {/if}
    <JobActivity toolbar onOpen={onOpenJobs} />
    <button class="titlebar-btn" data-tauri-drag-region="false" onclick={onToggleReferencePanel} title={shortcutTitle("Knowledge Panel", "toggle-right-sidebar")} aria-label="Knowledge Panel" aria-keyshortcuts={shortcutAria("toggle-right-sidebar")}>
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z"></path>
        <path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z"></path>
      </svg>
    </button>
    {#if !isAndroidClient}
    <button class="titlebar-btn window-ctl" data-tauri-drag-region="false" onclick={minimize} title="Minimize">
      <svg width="12" height="12" viewBox="0 0 12 12">
        <rect x="2" y="5.5" width="8" height="1" fill="currentColor" />
      </svg>
    </button>
    <button class="titlebar-btn window-ctl" data-tauri-drag-region="false" onclick={toggleMaximize} title={isMaximized ? "Restore" : "Maximize"}>
      {#if isMaximized}
        <svg width="12" height="12" viewBox="0 0 12 12">
          <rect x="3" y="1" width="7" height="7" fill="none" stroke="currentColor" stroke-width="1" />
          <rect x="1" y="3" width="7" height="7" fill="var(--bg-secondary)" stroke="currentColor" stroke-width="1" />
        </svg>
      {:else}
        <svg width="12" height="12" viewBox="0 0 12 12">
          <rect x="2" y="2" width="8" height="8" fill="none" stroke="currentColor" stroke-width="1.2" />
        </svg>
      {/if}
    </button>
    <button class="titlebar-btn titlebar-close window-ctl" data-tauri-drag-region="false" onclick={close} title="Close">
      <svg width="12" height="12" viewBox="0 0 12 12">
        <path d="M2 2 L10 10 M10 2 L2 10" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
      </svg>
    </button>
    {/if}
  </div>
</div>

<style>
  .titlebar {
    height: calc(36px + env(safe-area-inset-top, 0px));
    padding-top: env(safe-area-inset-top, 0px);
    display: flex;
    align-items: center;
    user-select: none;
    -webkit-user-select: none;
    flex-shrink: 0;
  }

  .titlebar-left {
    height: 100%;
    background: var(--window-bg-sidebar, var(--bg-sidebar));
    border-right: 1px solid var(--border);
    flex-shrink: 0;
  }

  .titlebar-left.collapsed {
    background: var(--window-bg-sidebar, var(--bg-sidebar));
  }

  .titlebar-right {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
    padding-right: 4px;
    background: var(--window-bg-primary, var(--bg-primary));
  }

  .nav-controls {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-right: auto;
    padding-left: 8px;
  }

  .titlebar-btn {
    width: 36px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    border-radius: 0;
    transition: background 0.1s;
  }

  .titlebar-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .titlebar-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .titlebar-btn:disabled:hover {
    background: none;
    color: var(--text-secondary);
  }

  .titlebar-close:hover {
    background: #e81123;
    color: #fff;
  }

  @media (max-width: 640px) {
    .titlebar-left,
    .window-ctl {
      display: none;
    }
  }
</style>
