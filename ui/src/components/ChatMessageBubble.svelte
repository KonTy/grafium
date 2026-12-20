<script lang="ts">
  import { open as openExternal } from "@tauri-apps/plugin-shell";
  import { renderAssistantMarkdown } from "../lib/markdown";
  import {
    formatSourceLabel,
    formatWebSourceLabel,
    type ChatSource,
    type WebSource,
  } from "../lib/knowledge";
  import type { ChatMessageModel, ChatThinkingTone } from "../lib/chatMessage";
  import { formatLibrarySourcePosition, type LibrarySource } from "../lib/libraryIndex";

  interface Props {
    message: ChatMessageModel;
    index?: number;
    streaming?: boolean;
    animateCursor?: boolean;
    thinkingLabel?: string;
    thinkingTone?: ChatThinkingTone;
    /** Set when a step trail above this bubble already reports the phase, so
     *  the placeholder doesn't say "Thinking…" directly under "Thinking". */
    trailed?: boolean;
    onOpenSource?: (source: ChatSource) => void;
    onOpenWebSource?: (source: WebSource) => void;
    onOpenLibrarySource?: (source: LibrarySource) => void;
  }

  let {
    message,
    index = 0,
    streaming = false,
    animateCursor = false,
    thinkingLabel = "Thinking…",
    thinkingTone = "thinking",
    trailed = false,
    onOpenSource = () => {},
    onOpenWebSource = (source: WebSource) => {
      if (/^https?:\/\//i.test(source.url)) {
        openExternal(source.url).catch(() => {});
      }
    },
    onOpenLibrarySource = () => {},
  }: Props = $props();

  let copied = $state(false);
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;

  let showThinking = $derived(
    message.role === "assistant" && streaming && !message.content.trim() && !message.reasoning && !trailed,
  );
  // With a step trail above it, an empty bubble adds a second "Grafium AI"
  // heading and a placeholder that says the same thing the trail already says.
  // It appears the moment real text arrives.
  let hideBubble = $derived(
    message.role === "assistant" && streaming && !message.content.trim() && !message.reasoning && trailed,
  );
  let isCompletedAssistant = $derived(
    message.role === "assistant" && !streaming && message.content.trim().length > 0,
  );

  async function copyMessage() {
    let out = message.content.trim();

    const graphRefs = (message.sources ?? []).map((s) => `- ${formatSourceLabel(s)}`);
    const libraryRefs = (message.librarySources ?? []).map((s) => `- [${s.index}] ${s.title} · ${formatLibrarySourcePosition(s)}`);
    const webRefs = (message.webSources ?? []).map(
      (s) => `- ${formatWebSourceLabel(s)} (${s.url})`,
    );
    if (graphRefs.length || libraryRefs.length || webRefs.length) {
      out += "\n\n**Sources**\n" + [...graphRefs, ...libraryRefs, ...webRefs].join("\n");
    }

    try {
      await navigator.clipboard.writeText(out);
    } catch {
      const scratch = document.createElement("textarea");
      scratch.value = out;
      scratch.style.position = "fixed";
      scratch.style.opacity = "0";
      document.body.appendChild(scratch);
      scratch.select();
      document.execCommand("copy");
      scratch.remove();
    }

    copied = true;
    if (copiedTimer) clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied = false), 1500);
  }

  // Delegated handler for links inside rendered assistant markdown. This keeps
  // Chat and Ask on the same navigation rules for [[page]], #tag, and web links.
  /**
   * Rendered assistant markdown is delegated rather than bound per-anchor,
   * because the anchors come from `{@html}` and are replaced on every stream
   * tick. The listener is attached imperatively: the only things it acts on
   * are real `<a>` elements, which are already keyboard-activatable, and
   * pressing Enter on a focused anchor dispatches a click that bubbles here.
   * A `role`/`onkeydown` pair on the container would therefore be describing
   * an interaction the container does not actually own.
   */
  let renderedEl = $state<HTMLDivElement>();

  $effect(() => {
    const el = renderedEl;
    if (!el) return;
    el.addEventListener("click", handleRenderedClick);
    return () => el.removeEventListener("click", handleRenderedClick);
  });

  function handleRenderedClick(e: MouseEvent) {
    const target = e.target instanceof Element ? e.target : null;
    const anchor = target?.closest("a");
    if (!anchor) return;

    if (anchor.classList.contains("page-link")) {
      e.preventDefault();
      const pageName = (anchor as HTMLElement).dataset.page;
      if (pageName) {
        window.dispatchEvent(
          new CustomEvent("navigate-page", { detail: { pageName } }),
        );
      }
      return;
    }

    if (anchor.classList.contains("tag")) {
      e.preventDefault();
      const tag = (anchor as HTMLElement).dataset.tag;
      if (tag) {
        window.dispatchEvent(
          new CustomEvent("navigate-page", { detail: { pageName: tag } }),
        );
      }
      return;
    }

    e.preventDefault();
    const href = anchor.getAttribute("href") ?? "";
    if (/^https?:\/\//i.test(href)) {
      openExternal(href).catch(() => {});
    }
  }
</script>

{#if !hideBubble}
<div
  class="msg"
  class:user={message.role === "user"}
  class:thinking={showThinking}
  class:tone-web={showThinking && thinkingTone === "web"}
  class:tone-stalled={showThinking && thinkingTone === "stalled"}
  class:tone-working={showThinking && thinkingTone === "working"}
  data-message-index={index}
>
  <div class="msg-role">
    <span class="msg-sender">
      <svg class="sender-icon" width="12" height="12" viewBox="0 0 16 16"
        fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
        stroke-linejoin="round" aria-hidden="true" focusable="false">
        {#if message.role === "user"}
          <circle cx="8" cy="5" r="2.5" />
          <path d="M3 14v-1a5 5 0 0 1 10 0v1" />
        {:else}
          <rect x="2.5" y="4.5" width="11" height="9" rx="2" />
          <path d="M8 2v2.5M1 8v2m14-2v2M6 8v1m4-1v1M6 11h4" />
        {/if}
      </svg>
      <span>{message.role === "user" ? "You" : "Grafium AI"}</span>
    </span>
    {#if message.role === "assistant" && message.webResearch}
      <span class="research-badge" title="This answer includes live web research">
        <span class="research-badge-dot" aria-hidden="true"></span>Web research
      </span>
    {/if}
    {#if isCompletedAssistant}
      <button
        class="copy-btn"
        onclick={copyMessage}
        title="Copy this answer as Markdown, with its sources"
      >
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none"
          stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
          stroke-linejoin="round" aria-hidden="true" focusable="false">
          <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
          <path d="M10.5 3.5V3A1.5 1.5 0 0 0 9 1.5H3A1.5 1.5 0 0 0 1.5 3v6A1.5 1.5 0 0 0 3 10.5h.5" />
        </svg>
        {copied ? "Copied" : "Copy"}
      </button>
    {/if}
  </div>

  {#if message.role === "assistant" && message.reasoning}
    <details class="model-reasoning">
      <summary>
        <span class:shimmer={streaming && message.reasoningActive && animateCursor}
          class:shimmer-endless={streaming && message.reasoningActive && animateCursor}>
          {streaming && message.reasoningActive ? "Thinking…" : "Model thinking"}
        </span>
      </summary>
      <div class="reasoning-text">{message.reasoning}</div>
      <div class="reasoning-note">
        Model-provided text, not verified facts. Temporary; not saved or sent with future questions.
        {#if message.reasoningTruncated}Display limited to the first 65,536 characters.{/if}
      </div>
    </details>
  {/if}

  {#if showThinking}
    <div class="msg-content thinking-content" role="status" aria-live="polite">
      <span class="thinking-dot" class:animate={animateCursor} aria-hidden="true"></span>
      <span class:shimmer={animateCursor} class:shimmer-endless={animateCursor}>{thinkingLabel}</span>
    </div>
  {:else if message.role === "assistant" && message.content}
    <div class="msg-content markdown" bind:this={renderedEl}>
      {@html renderAssistantMarkdown(message.content)}
      {#if streaming}<span
        class="type-cursor"
        class:animate={animateCursor}
        aria-hidden="true"
      ></span>{/if}
    </div>
  {:else if message.role === "user"}
    <div class="msg-content">
      {message.content}{#if streaming}<span
          class="type-cursor"
          class:animate={animateCursor}
          aria-hidden="true"
        ></span>{/if}
    </div>
  {/if}

  {#if message.role === "assistant" && message.sources && message.sources.length > 0}
    <div class="msg-sources">
      {#each message.sources as source}
        <button
          class="source-chip"
          onclick={() => onOpenSource(source)}
          title={`Open ${formatSourceLabel(source)}`}
        >
          <span class="source-index">[{source.index}]</span>
          <span class="source-title">{source.page_title}</span>
          {#if source.date}<span class="source-date">{source.date}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}


  {#if message.role === "assistant" && message.librarySources && message.librarySources.length > 0}
    <div class="msg-sources library">
      {#each message.librarySources as source}
        <button
          class="source-chip library-source-chip"
          onclick={() => onOpenLibrarySource(source)}
          title={`Open ${source.title} in Library`}
        >
          <span class="source-index">[{source.index}]</span>
          <span class="source-title">{source.title}</span>
          <span class="source-date">{formatLibrarySourcePosition(source)}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if message.role === "assistant" && message.webSources && message.webSources.length > 0}
    <div class="msg-sources web">
      {#each message.webSources as source}
        <button
          class="source-chip web-source-chip"
          onclick={() => onOpenWebSource(source)}
          title={`Open ${source.url}`}
        >
          <span class="source-index">[{source.number}]</span>
          <span class="source-title">{formatWebSourceLabel(source).replace(/^\[\d+\]\s*/, "")}</span>
          <span class="source-ext" aria-hidden="true">↗</span>
        </button>
      {/each}
    </div>
  {/if}
</div>
{/if}

<style>
  .model-reasoning {
    margin: 4px 0 8px;
    color: var(--text-secondary);
    font-size: 13px;
  }
  .model-reasoning summary {
    cursor: pointer;
    width: fit-content;
    color: var(--text-primary);
  }
  .reasoning-text {
    max-height: 240px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    margin-top: 8px;
    line-height: 1.45;
  }
  .reasoning-note {
    margin-top: 8px;
    font-size: 11px;
  }
  .msg {
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 10px;
    background: var(--bg-primary);
  }

  .msg.user {
    border-color: var(--accent);
  }

  .msg.thinking {
    border-color: color-mix(in srgb, var(--accent-purple) 45%, var(--border));
    background: color-mix(in srgb, var(--accent-purple) 9%, var(--bg-primary));
  }

  .msg.thinking.tone-web {
    border-color: color-mix(in srgb, var(--accent-cyan) 45%, var(--border));
    background: color-mix(in srgb, var(--accent-cyan) 9%, var(--bg-primary));
  }

  .msg.thinking.tone-stalled {
    border-color: color-mix(in srgb, var(--accent-yellow) 55%, var(--border));
    background: color-mix(in srgb, var(--accent-yellow) 10%, var(--bg-primary));
  }

  .msg.thinking.tone-working {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    background: color-mix(in srgb, var(--accent) 8%, var(--bg-primary));
  }

  .msg-role {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  .msg-sender {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }

  .msg-role svg {
    flex: none;
  }

  .msg-content {
    white-space: pre-wrap;
    word-break: break-word;
    line-height: 1.45;
  }

  .thinking-content {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--accent-purple);
    font-size: 13px;
    font-weight: 600;
  }

  .tone-web .thinking-content {
    color: var(--accent-cyan);
  }

  .tone-stalled .thinking-content {
    color: var(--accent-yellow);
  }

  .tone-working .thinking-content {
    color: var(--accent);
  }

  .thinking-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.9;
    flex-shrink: 0;
  }

  .thinking-dot.animate {
    animation: chat-pulse 1.2s ease-in-out infinite;
  }

  /* Rendered assistant markdown: block layout instead of pre-wrap, plus the
     same link/code/list styling page content uses (scoped via :global since
     the HTML is injected with {@html}). */
  .msg-content.markdown {
    white-space: normal;
  }

  .msg-content.markdown :global(p) {
    margin: 0 0 8px;
  }

  .msg-content.markdown :global(p:last-child) {
    margin-bottom: 0;
  }

  .msg-content.markdown :global(ul),
  .msg-content.markdown :global(ol) {
    margin: 4px 0 8px;
    padding-left: 22px;
  }

  .msg-content.markdown :global(li) {
    margin: 2px 0;
  }

  .msg-content.markdown :global(h1),
  .msg-content.markdown :global(h2),
  .msg-content.markdown :global(h3),
  .msg-content.markdown :global(h4) {
    margin: 12px 0 6px;
    line-height: 1.3;
  }

  .msg-content.markdown :global(blockquote) {
    margin: 6px 0;
    padding-left: 12px;
    border-left: 3px solid var(--border);
    color: var(--text-secondary);
  }

  .msg-content.markdown :global(code) {
    background: var(--bg-code);
    padding: 1px 4px;
    border-radius: 4px;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 0.9em;
  }

  .msg-content.markdown :global(.code-block-wrapper) {
    position: relative;
    background: var(--bg-code);
    border-radius: 6px;
    margin: 6px 0;
    overflow: hidden;
  }

  .msg-content.markdown :global(.code-lang) {
    position: absolute;
    top: 4px;
    right: 8px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .msg-content.markdown :global(.code-block-pre) {
    margin: 0;
    padding: 10px 12px;
    background: none;
    overflow-x: auto;
    counter-reset: codeline;
  }

  .msg-content.markdown :global(.code-block-pre code) {
    background: none;
    padding: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .msg-content.markdown :global(.code-line) {
    display: block;
    counter-increment: codeline;
  }

  .msg-content.markdown :global(.code-line)::before {
    content: counter(codeline);
    display: inline-block;
    width: 2em;
    margin-right: 1em;
    text-align: right;
    color: var(--text-muted);
    user-select: none;
  }

  .msg-content.markdown :global(.page-link),
  .msg-content.markdown :global(a) {
    color: var(--text-link);
    cursor: pointer;
    text-decoration: none;
    border-bottom: 1px solid transparent;
  }

  .msg-content.markdown :global(.page-link:hover),
  .msg-content.markdown :global(a:hover) {
    color: var(--text-link-hover);
    border-bottom-color: var(--text-link-hover);
  }

  .msg-content.markdown :global(.tag) {
    color: var(--accent-secondary);
    cursor: pointer;
    text-decoration: none;
  }

  .msg-content.markdown :global(img) {
    max-width: 100%;
    height: auto;
    border-radius: 6px;
  }

  .msg-sources {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .source-chip {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 3px 8px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg-secondary);
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 11px;
    max-width: 100%;
  }

  .source-chip:hover {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .source-index {
    color: var(--text-muted);
    font-weight: 600;
  }

  .source-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 220px;
  }

  .source-date {
    color: var(--text-muted);
  }

  .copy-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    padding: 1px 8px;
    font-size: 10px;
    border: 1px solid var(--border-color, #333);
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted, #888);
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.12s ease;
  }

  .msg:hover .copy-btn,
  .copy-btn:focus-visible {
    opacity: 1;
  }

  .copy-btn:hover {
    color: var(--text-primary, #eee);
    border-color: var(--text-muted, #777);
  }

  .research-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 8px;
    padding: 1px 7px;
    border: 1px solid color-mix(in srgb, var(--accent-cyan) 45%, transparent);
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent-cyan) 12%, transparent);
    color: var(--accent-cyan);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.02em;
    vertical-align: middle;
  }

  .research-badge-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--accent-cyan);
  }

  .web-source-chip {
    border-color: color-mix(in srgb, var(--accent-cyan) 40%, var(--border));
    color: var(--accent-cyan);
  }

  .web-source-chip:hover {
    border-color: var(--accent-cyan);
    color: var(--accent-cyan);
    background: color-mix(in srgb, var(--accent-cyan) 10%, var(--bg-secondary));
  }

  .web-source-chip .source-index {
    color: color-mix(in srgb, var(--accent-cyan) 70%, var(--text-muted));
  }

  .source-ext {
    color: var(--accent-cyan);
    font-size: 10px;
  }

  .type-cursor {
    display: inline-block;
    width: 2px;
    height: 1em;
    margin-left: 1px;
    vertical-align: text-bottom;
    background: var(--text-secondary);
    opacity: 0.5;
  }

  .type-cursor.animate {
    animation: chat-cursor-blink 1s steps(2, start) infinite;
  }

  @keyframes chat-pulse {
    0%,
    100% {
      opacity: 0.3;
    }
    50% {
      opacity: 0.9;
    }
  }

  @keyframes chat-cursor-blink {
    0%,
    100% {
      opacity: 0.15;
    }
    50% {
      opacity: 0.85;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .thinking-dot.animate,
    .type-cursor.animate {
      animation: none;
    }
  }
</style>
