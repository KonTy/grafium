<div align="center">

<img src="ui/src-tauri/icons/grafium-logo.svg" width="80" alt="Grafium logo">

# Grafium

**Write like an editor. Think like an outliner.**

A local-first notebook for ideas that deserve more than a place to sit.
Write, connect, plan, study, and explore your knowledge without giving up your files.

[Download](https://github.com/KonTy/grafium/releases/latest) ·
[What's new](#whats-new-in-v00254) ·
[Get started](#start-with-one-idea) ·
[Feature reference](#feature-reference) ·
[Build from source](#build-from-source)

</div>

![Grafium's Welcome graph: an editable, linked introduction to the notebook](docs/images/grafium-welcome.png)

*The screenshots in this README use only the included Welcome graph, never personal notes.*

## What's new in v0.0.254

- **Stylus ink canvas & offline handwriting-to-text:** Write or draw on any page or journal entry with pressure sensitivity, ruled/grid/dot guides with `−` / `+` guide contrast controls, palm rejection, dark-theme ink adaptation, and opt-in pen latency stats. Convert handwritten drawings to text 100% offline with a bundled, swappable TrOCR model (`handwriting-model` in your local models folder).
- **Personal handwriting training & inline review:** Turn-to-text now opens inline directly below your drawing so you can scroll and compare before choosing **Insert text** or **Insert & delete drawing**. **Learn from my edits** and **Train on my writing** save line crops, raw `(x, y, t, pressure)` strokes, and instant word corrections under `knowledge/handwriting/` (carried automatically by USB/WebDAV sync), plus `scripts/train-handwriting-lora.py` to fine-tune a personal TrOCR model on Desktop and sync it back to your tablet.
- **Offline Games & memory practice:** New modular offline **Games** view with Arithmetic, Block/Spatial, N-Back, Pattern, and Span practice modes, complete with contextual F1 help.
- **My Books writing workspace:** Dedicated shelf, manuscript, codex, plot, premise, story map (timeline, who meets, universe, checks), Brainstorm AI tab, prompt library, writing styles, and EPUB export straight into your Library.
- **Cleaner AI & model settings:** Unified **Enable AI features** toggle, role-based Chat / Search / Transcription / Scanned PDFs tabs, shared local models folder, network embedding endpoints, in-app Whisper model download, and a fix for a Whisper abort-callback segfault.
- **Image cleanup & Android improvements:** Delete images from pages with automatic unused-asset trash cleanup, restored geolocation plugin for long-press location insert, reproducible APK audit tooling, and Android Private Reader & location hardening.

## Start with one idea

Capture a thought in today's journal. Turn a phrase into a `[[page link]]`.
Make the next step a `TODO`, or a useful fact a `Question :: Answer` flashcard.
The same writing becomes something you can find, follow, act on, and remember.

Grafium keeps each block an **addressable piece of knowledge**. Nest an outline,
select groups of blocks, and edit Markdown in place: click into a block to work
with its source, then move away to read the rendered result. Block identities
remain preserved in SQLite. A page is not flattened into one giant database
record.

1. **Open Grafium.** A self-contained Welcome graph gives you real notes, links,
   tasks, tables, queries, and flashcards to explore. No AI setup is needed for the tour.
2. **Try something small.** Edit a sample block, follow a link, sort a table,
   or open the graph and take a flight.
3. **Make your own space.** Choose **New Graph** from the graph menu and select a
   folder. You can switch between graphs; the Welcome graph stays separate.

## See the connections, not just the dots

The **2D graph** makes densely connected groups easier to read, with well-connected
pages at their centers and longer bridges between communities. Search for a page,
inspect its neighborhood, or zoom out to the wider graph.

![The Welcome graph in 2D, with linked communities and readable page labels](docs/images/grafium-graph-2d.png)

The **3D graph** shows the same pages and accepted connections in depth. Each
linked group forms a ball around its hub, and groups spread in all three
directions rather than lying on one plane. Solid
spheres, a field of varied stars, and distant galaxy images give your knowledge a
different sense of scale. Unlinked pages sit on an imaginary sphere rather than a
flat ring. Dates and journal connections remain visible by default.

**Space flight** is a guided flyover through the visible graph: follow links,
approach a named topic, orbit it, and continue. Namespace children become
satellites around their parent topics. Search first to choose a starting point;
**Stop flight** or **Escape** returns you to the original layout.

![A Space flight through the Welcome graph, with topic planets and an offline universe backdrop](docs/images/grafium-space-flight.png)

These are views of your knowledge, not changes to it. Decorative stars, galaxies,
planet rings, satellites, and flight-only hierarchy routes do not create notes or
rewrite saved links.

<details>
<summary>How the graph layout works</summary>

Both views share deterministic, weighted
[Louvain-style community detection](https://arxiv.org/abs/0803.0476), followed by a
custom community-level layout, hub-centered placement, and anchored refinement.
The separation of tight groups and longer bridges follows graph-readability
principles discussed in [ForceAtlas2](https://doi.org/10.1371/journal.pone.0098679);
Grafium does not implement the full ForceAtlas2 or Leiden algorithms.

Community colors represent link structure in the loaded graph, not AI-assigned
subjects. The result can change with local/global scope or the node limit.
Suggested links are separate from structural clustering and spring attraction.
The 2D view manages label collisions and prioritizes hubs; both views preserve
manual navigation and dragging.

Stars vary in size and brightness. Galaxy images are bundled for offline use and
credited in [the space asset attribution](ui/public/space/ATTRIBUTION.txt).
The backdrop appears in normal 3D viewing and flight, with a quieter treatment
behind the normal graph. It is decorative, not an astronomical map.

</details>

## Feature reference

Settings keeps explanations behind compact **?** help buttons. Click a button
for its topic, or use **F1** for the full contextual guide. Settings search
includes hidden guidance without expanding it; errors, current results, and
destructive-action confirmation warnings remain visible.

### Writing and reading

| Feature | What you can do |
| --- | --- |
| Block selection | Shift+Up/Down selects text first, then whole blocks at the edge, including across journal days. Reverse direction to shrink the selection; copy, cut, delete, and undo work on the group without merging its stored blocks. Deleting keeps the caret at the gap: start of the next block, end of the previous block if no next block remains, or an editable blank on an emptied page. |
| In-place Markdown | Edit a focused block as source and read it as rendered Markdown when you leave it. |
| Nested outlines | Indent, outdent, reorder, fold, and expand blocks and their children. |
| Numbered lists | Start with `1. ` or `1) ` and press Enter to continue at the same outline level. Tab nests just the current item beneath its previous sibling, using `2.1. `, `2.2. ` (or `2.1) `, `2.2) `); Shift+Tab moves it back out. Enter on an empty numbered item stops numbering; Escape clears an empty marker and exits editing. Numbers display without an extra outline dot. |
| Backspace | An empty row, lone bullet, or number-only item is removed and editing continues at the previous visible block's end. Repeated Backspace removes preceding empty rows or text normally. Children are preserved; the final empty row remains writable. |
| Bullet threading | Follow the active outline branch with connected guides and elbows. |
| Editing tools | Split and merge blocks, insert a newline within a block, undo/redo edits, and copy or paste outlines. |
| Formatting | Headings, emphasis, strikethrough, quotes, lists, inline code, and fenced code blocks. |
| Offline spell check | Misspelled words get a wavy underline; right-click one (or press the Menu key) for up to five suggestions, **Add to dictionary**, or **Ignore for now**. English (US and UK), Spanish, French, Russian, Hindi, and Arabic are bundled, so nothing is downloaded or sent anywhere. Choose languages and manage your word list in **Settings > Spell check**. Links, tags, code, URLs, and acronyms are skipped. It checks spelling only, not grammar. |
| One right-click menu | Every right-click opens the same menu, right at the pointer at any zoom level, and its sections change with what you clicked: spelling suggestions, block and page actions (**Turn bullet into TODO**, **Copy block**, **Rename page**, **Delete page**), image sizes and actions, sidebar, All Pages, journal and chat-list actions, then **Cut**, **Copy**, **Paste** and **Select all**. A block you are typing in offers the same block and page actions, acting on the text as you have typed it so far. It replaces the browser's own menu, opens at the caret from the Menu key or Shift+F10, and is driven with the arrow keys, **Enter** and **Escape**. |
| Math | Write inline and display mathematics with KaTeX. |
| Sortable Markdown tables | Click a rendered column heading to sort ascending or descending, with numeric-aware ordering. The new order is saved back to Markdown. |
| Rich paste | Convert pasted HTML to Markdown and preserve supported structure and media. Inside a code fence, paste literal text with indentation, blank lines, and trailing spaces intact; complete fenced snippets stay together. |
| Images, audio, and video | Keep graph assets alongside notes and render supported media inline, including on flashcards. |
| Commands and templates | Use the editor's command menus rather than memorizing every Markdown pattern. |
| Emoji and icon picker | Type `/emoji` for emoji, `/icon` for built-in symbolic icons, or `/em` for both; add search words and choose from the completions in either editor. |
| Portable icons | Emoji are stored as literal characters. Icon shortcodes such as `:icon-star:` remain readable in source and render as icons outside code. |
| Bionic reading | Press **Ctrl/Cmd+Alt+B** or use **B** in book controls to emphasize word beginnings in rendered notes and reflowable ebooks. It changes presentation, not source text or saved passage anchors, and leaves code and math alone. |
| Book navigation | Arrow icons, Left/Right, Page Up/Down, swipes, and the mouse wheel navigate books. Reflowable EPUB/FB2/MOBI/AZW3 offer remembered layouts and text size, responsive text, and real font scaling; PDFs retain their page layout. |
| Callouts | Insert styled notes, warnings, tips, and other supported callout templates. |
| Selection actions | Turn selected bullets into TODOs or tasks back into bullets, and make links from selected text. |
| Reading notes | Open the right panel's **Notes** tab, select a passage and choose **Use selection**, then write and **Save note**. Notes can also apply to the whole current page, book, or journal day. No AI is required. |
| Markdown-source annotations | Notes on Markdown pages are footnotes inside the source file, with hidden quote-anchor metadata. Copying the book's `.md` carries its annotations too; SQLite is only a rebuildable index. Click a footnote marker to open its note in the pane. Original-format books instead keep one adjacent JSON-LD annotation file. Ambiguous or missing passages remain flagged instead of being guessed. |

New blank Markdown-note drafts automatically attach selected words or whole
blocks; check the quote preview before saving. **Use selection** changes the
attachment explicitly after writing begins; **Make page-level note** removes it.
**Delete note…** opens a focused confirmation with a preview, without scrolling
the notes list. **More actions > Delete all notes on this page…** removes only the current source's annotations,
even in the All notes view. Source prose is preserved and unsaved note edits are
kept as new drafts.

Reading-note drafts survive navigation during the app session, but **Save note**
is required before closing the app. For Markdown sources, saving adds reference
markers and footnote definitions without rewriting the book's words. Original
book files are never rewritten by annotation saves. Conflicting external edits leave
your draft intact. Earlier standalone Markdown note files remain supported and
are not automatically moved or deleted. Your annotations are kept separate from
the book evidence used by AI research. A misplaced inline note can be reattached
within its source file; moving it to a different file is not yet supported.
Passage selection requires saved block IDs; imported files without them are not
guessed into a different block.

### Journals, calendars, and tasks

| Feature | What you can do |
| --- | --- |
| Daily journals | Start with today's page and scroll through older entries in one journal view. Arrow Down/Up continues into the adjacent day when the caret reaches the last/first line. |
| **Go to date calendar** | Open with **Ctrl/Cmd+G**, navigate with the keyboard, and jump to a past or future journal. Circled days contain notes; the selected day's page is opened or created for you. |
| Fast month/year navigation | Click the calendar's month or year heading to choose directly, page through years, or return with **Today**. |
| Journal shortcuts | Move to today's, tomorrow's, previous, or next journal without hunting through the page tree. |
| Task blocks | Keep `TODO`, `DOING`, `DONE`, and `CANCELED` items inside the notes that give them context. |
| Task dates | Set **SCHEDULED** and **DEADLINE** dates with a calendar picker. |
| Priorities and recurrence | Read task priorities and Org-style timestamp repeaters such as `.+1d`, `++1w`, and `+1m`; completing a repeating task advances its next occurrence. |
| Task-format compatibility | Read Logseq/Org tasks, Markdown checkboxes, and supported Obsidian Tasks date/priority metadata; write a consistent task representation. |
| Tasks workspace | Group and sort open work by date, page, or priority and jump back to its source note. |
| Completion history | Record completion timestamps in Markdown and browse completed tasks by day. |
| Activity and flow | Explore task-completion and note-edit heatmaps, completion pace, cycle/lead time, and on-time completion metrics. |
| Live task views | Gather work from across the graph into query-driven lists and dashboards. |
| Progressive journal loading | Older editors load near the viewport and stay mounted once opened, preserving ongoing edits and selection. |

### Connecting and finding

| Feature | What you can do |
| --- | --- |
| Page links | Connect ideas with `[[page names]]` and autocomplete existing titles. |
| Block references | Refer to an individual block with `((block-id))`, not just its containing page. |
| Tags | Add `#tags` and hierarchical tags to make ideas easier to gather. |
| Backlinks | See the notes that refer to the current page, with block-level context. |
| Reviewable link suggestions | Scan exact mentions or ask AI to find concept edges; **Link**, **Link all**, **Fix + link**, or dismiss with **Not an edge**, with undo available. |
| Consistent concept links | Generated summaries and accepted suggestions display concepts as `#multi_word_name`, stored as `[[Canonical page title|#multi_word_name]]`. The label does not rename the destination. Existing titles and approved aliases are reused; ambiguous candidates require a choice. Discovering or dismissing suggestions does not create pages. |
| Namespaces | Organize slash-separated titles such as `Projects/Observatory/Checklist` into a navigable tree. |
| Collections | Mark a page as a book or paper collection from its page menu; navigate its ordered linked members, or convert it back to a regular page. |
| All Pages | Browse the namespace hierarchy and find pages without remembering their exact location. |
| Files or placeholders | Filter All Pages, in list and tree view, to every page, only pages with a source file on disk (Markdown or an original book), or only the placeholders a `[[link]]` or `#tag` created but nobody has written. Remembered per graph. |
| Favorites and recent pages | Keep frequently used material close at hand and return to recent work. |
| Full-text search | Search indexed note content with SQLite FTS5 and ranked results. |
| Go to link | Press **Ctrl/Cmd+L**, or use the link icon beside the calendar in Journal's top toolbar, to browse all pages with an immediately focused fuzzy search. Desktop and Android keep both icons beside Search rather than in an extra row above the notes. Arrows browse; Enter opens; Escape cancels. |
| Global search | Search pages and note content in one **Ctrl/Cmd+K** dialog, also opened by the title-bar Search button. The left panel stays focused on navigation, favorites, and recent pages. Exact search works without AI; semantic search uses the configured embedding index. |
| View filters and history | Focus an available All Pages, Graph, or Settings filter with **Ctrl/Cmd+F**, and move backward or forward through navigation history. |
| 2D and 3D graphs | Explore global or local connections, search, pan, zoom, inspect, and drag nodes. |
| Community layouts | Distinguish dense groups from the bridges between them, using shared clustering in both views. |
| 3D flyovers | Take a **Space flight** through topics, or use manual camera navigation. |

### Learning and working with sources

| Feature | What you can do |
| --- | --- |
| Flashcards in your notes | Write `Question :: Answer` to make a reviewable card without maintaining a second copy. |
| Offline Games | Number Rush arithmetic, Block Bloom placement puzzle, Dual N-back (position + synthesized tones), Memory Trail (forward/reverse paths and digits), original Pattern Lab puzzles, and Tbilisi Porter, a tribute to Kurtan (TbiliSoft, 1990) with 2,479 rated Sokoban maps by David W. Skinner and DeepMind. Its rooms have permanent names to search, replay and share, a fixed Adventure course, and an adaptive Random mode. Checkmate has 3,000 mate-in-1 to mate-in-5 chess puzzles from Lichess (CC0) in numbered books. Singing Grasshopper trains pitch with your voice through the microphone (measured live, never recorded), and by ear in Pitch Master. The other games, and Checkmate, have an endless Adventure mode that adapts to your performance. Personal records, touch/keyboard controls, lightweight generated effects, and independently removable lazy-loaded modules. Practice scores are not IQ estimates. See [Games help and research](ui/src-tauri/resources/welcome/pages/Help%20-%20Games.md). |
| Spaced repetition | Reveal answers and grade recall with **Again**, **Hard**, **Good**, or **Easy**; SM-2 schedules subsequent reviews. |
| Study topics | Use tags to study one topic or mix cards from across your notes. |
| Studies workspace | Curate books, graph pages, flashcard topics, audio/video, YouTube videos, and websites in one list. Search all local source types or paste a link in one picker; titles and types fill automatically, with one Add confirmation. Reuse saved topics or add a new one. Filter rows and time cards, and resume saved reading/playback positions. Reading and flashcards pause their clock after 90 seconds of inactivity; media follows active playback while Grafium is focused. Websites open externally with manual checkpoints and no automatic time tracking. |
| Library | A top-level private media shelf for local EPUBs, audiobooks, downloaded podcasts, videos, and supported YouTube/direct media links. Resume from a recent pile, favorite items, revisit bookmarks, and search inside indexed books and local transcripts. Add locations on the Library page: folders, external drives, SD cards, and (on desktop) mounted file-server shares, several at once. Common video formats such as MP4, MKV, AVI, FLV, and MPEG-TS are listed and reopen where you stopped watching. Items on a drive that is not plugged in stay listed as Disconnected, with their history and search index, and need no relinking when it returns. Media, automatic history, and the Library index stay outside graph search, sync, and graph AI context; Chat uses Library excerpts only when the Library context is selected. Studies plans link by stable ID without duplicating playback state. Journal notes are explicit graph content. See [Library help](ui/src-tauri/resources/welcome/pages/Help%20-%20Library.md) and [private reader guidance](ui/src-tauri/resources/welcome/pages/Help%20-%20Private%20Reader.md) for backup, folder, and device limitations. |
| Rich flashcards | Include Markdown, mathematics, images, audio, and video in cards. |
| Anki import | Bring `.apkg` decks and supported media into Grafium's note-and-card workflow. |
| IQ-marked assessment packs | Import explicit answer-key JSON packs or `.apkg` archives containing `grafium-iq.json`. Submit answers without changing spaced repetition, then see a reasoning score. Eligible, unpractised attempts with matching documented population norms can also show approximate deviation IQ (`100 + 15z`); pack-supplied norms are unverified, not a clinical assessment. See [assessment help](ui/src-tauri/resources/welcome/pages/Help%20-%20IQ%20Assessments.md). |
| Original-book library | Copy EPUB, PDF, FB2, MOBI, or AZW3 into the graph, read the original under Books, and keep notes with Markdown bodies in one adjacent JSON-LD file (`1.epub` → `1.jsonld`). Source files remain unchanged. Extracted text feeds graph search and configured AI indexing; extraction warnings are shown explicitly. |
| Optional book conversion | Check **Convert to editable Markdown** to retain the existing folder/file conversion workflow for EPUB, PDF, HTML, Markdown, text, FB2, and additional formats through optional Calibre tools. Unchecked imports preserve originals. Existing converted books are not migrated. |
| Reading structure | Keep paragraphs nested under detected chapter and section headings, with referenced media where extraction is supported. |
| Distraction-free reading | Read with hidden controls; tap, press F8, or use the corner button to reveal them. F11 enters fullscreen, Escape exits, and horizontal swipes turn pages. Reflowable text follows Grafium's theme with real font scaling; image and fixed-layout artwork retain their colors. |
| Scanned PDF OCR | Extract text locally with Poppler and Tesseract; optional ImageMagick helps extract figure regions. |
| Audio/video processing | Turn supported media sources into notes with transcripts; local transcription needs its model and supporting tools. |
| Background jobs | Follow longer-running imports, Library indexing/transcription, and processing on the Jobs page, grouped as running, failed, completed, and cancelled. The title-bar bell opens it and counts running jobs, or results you have not seen yet. Cancel supported running jobs and clear finished entries without blocking the editor. |

Original-format books, metadata, and adjacent `.jsonld` notes live under `books/`.
Legacy standalone Markdown notes under `pages/Reading Notes/Books/` remain
supported without automatic migration. Back up all of them. New annotation media
paths are relative to the book folder; legacy Markdown paths keep their meaning.
Copy a book with its matching Grafium sidecar (`1.epub` and `1.jsonld`) and import
the book to carry annotations into another graph. Import validates the pair
before writing; reimport combines histories while preserving local edits,
deletions, and unresolved conflicts. Managed graph copies use
`books/<book-id>/original.<extension>` and `original.jsonld`.
Referenced note media must also be preserved separately at its relative paths.
Sync combines independent notes, but competing edits or deletion-versus-edit
candidates are shown distinctly for manual review in **Notes**. Choose a
candidate attachment (or a current selection/whole-book note), edit the merged
Markdown, and explicitly **Resolve with merged note**, or confirm deletion.
Stale resolution reloads candidates without discarding your session draft.
The JSON-LD uses Web Annotation concepts plus Grafium revision data; universal
cross-reader compatibility is not promised. The reader remembers your
place and saved notes can return to a passage. DRM-protected ebooks and
fixed-layout annotation parity are not supported. MOBI/AZW3 text indexing may
require Calibre; scanned PDF text search requires OCR. Reading an original does
not require an AI model, and does not guarantee complete text extraction.

The private library is a different workflow from original-book import: it does
not make graph copies or automatically index external books for AI. Its
application-private state and external sources need their own backups.
Android physical volume-key bookmarking is opt-in and **unverified on actual
locked/screen-off Samsung, Pixel, and Vivo devices**; an Accessibility permission
grant alone does not establish key delivery. Do not equate headphone play/pause
support with phone-volume-key compatibility. Local speech requires a compatible
installed runtime and licensed voice; missing prerequisites must not trigger a
cloud or system-default voice fallback.
In **Settings > Library**, **Get offline voices > ?** provides verified provider
links, platform-specific steps, and a copyable local manifest-preparation command.
Linux Piper and Android Sherpa use different model packages. Downloads open in
your browser; neither an engine nor a model is silently installed. See the
[voice setup guide](ui/src-tauri/resources/welcome/pages/Help%20-%20Private%20Reader.md)
for licensing, import, and offline-synthesis boundaries.

### Live queries

Ask questions of the actual SQLite index from inside a note. `{{query ...}}`
blocks render results inline as tables, so a dashboard can live beside the work
it describes. Queries are read-only; query blocks exclude themselves and other
query blocks from content results. Use SQL `ORDER BY` for query-table sorting;
click-to-sort applies to ordinary Markdown tables.

**Open tasks, with their source pages:**

```text
{{query SELECT p.title AS page, b.content AS task FROM tasks t JOIN blocks b ON b.id = t.block_id JOIN pages p ON p.id = b.page_id WHERE t.state IN ('TODO', 'DOING') ORDER BY p.title, b.order_index}}
```

**Recently changed pages:**

```text
{{query SELECT title, datetime(updated_at, 'unixepoch') AS modified FROM pages WHERE is_journal = 0 ORDER BY updated_at DESC LIMIT 10}}
```

**Upcoming scheduled work:**

```text
{{query SELECT p.title AS page, b.content AS task, t.scheduled_date AS scheduled FROM tasks t JOIN blocks b ON b.id = t.block_id JOIN pages p ON p.id = b.page_id WHERE t.state IN ('TODO', 'DOING') AND t.scheduled_date BETWEEN date('now') AND date('now', '+7 days') ORDER BY t.scheduled_date}}
```

The Welcome graph includes working examples against its own sample notes.

### Optional AI and research

AI is an addition to the notebook, not a requirement for writing, linking,
searching, querying, graph exploration, or flashcard review.

Chat can expand model-provided thinking from compatible streams and embedded
reasoning models. Its label shimmers while reasoning arrives. Thinking is
temporary, not saved or resent as conversation history, and never fabricated
for models that do not expose it.

| Feature | What you can do |
| --- | --- |
| One Chat, two placements | Use the same conversation interface in the main Chat view or beside your notes. The right panel has **Chat** and **Notes** tabs. Expanding a conversation keeps its identity, messages, draft, and active request rather than starting another chat. |
| Explicit context | Sidebar Chat starts with the current page, recognized book, or focused journal day. Choose a selected passage, a block and its children, an available heading-defined section, the whole book, or **Graph**. Main Chat starts with **Graph**, which sends bounded relevant excerpts from the current graph to the configured model. **No notes** skips note retrieval and excludes earlier note-backed turns from the model's conversation history. Answers stream as they are generated, including from the built-in local model. |
| Answer -- no web | Answer from the selected context and the configured model's knowledge without searching the internet. This is the default; asking to "verify" or "research" something does not silently enable browsing. |
| Web search | Grafium searches the web and supplies retrieved evidence to the configured model for an answer. Context and web permission are separate choices. |
| Deep web research | Grafium plans searches, reads sources, assesses gaps, refines queries, and synthesizes a cited answer over multiple rounds. This is an explicit mode, not a second checkbox or a promise to read an entire book. |
| Research controls | Configure search engines, source/round limits, and workflow prompts. |
| Source-specific conversations | Each source has its own thread and draft. Answers continue while the panel is hidden or another page is open. Requests retain their initiating context and mode. Returning restores that source's conversation; **New conversation** clears it and restores the default context and no-web mode. Switching graphs stops active requests. |
| Several conversations at once | Chat keeps a list of conversations rather than one box, with a switcher to move between them. Each is named from its opening question; configured-default chats can then get a model-written title. Server-model chats keep the question title without a hidden request to another provider. A name you type yourself is never overwritten. Right-click to rename or delete. |
| Per-conversation models | **Find all models** discovers OpenAI-compatible catalogs in both AI provider and Chat connection settings. Choose server models or local GGUFs beside each prompt; browse another drive without copying weights or changing global AI configuration. Spark can resolve and pin its currently loaded model for each new chat, with an explicit error when none is ready or enabled. Existing conversations stay unchanged. Questions, research, and Chat edit planning use the selected model with no provider fallback. Local requests share the native worker and queue visibly. Server cold starts allow up to 20 minutes; Spark reservation release is conversation-scoped. Private Library context remains on-device only. |
| Clearing chats out | One trash button covers both jobs: with nothing selected it deletes every chat, and with chats ticked it deletes only those. Hover a chat for its checkbox, shift-click for a range, **Escape** to clear. The confirmation names the exact scope and warns when a conversation being deleted is still mid-answer. |
| Conversations are stored, and stay on this machine | The 50 most recent conversations are saved in the graph's `.grafium` folder and reloaded on restart. Sync never collects them, so they do not travel to a phone, a USB stick, or a file server -- a conversation can quote notes the other end has no business receiving. |
| Conversation memory is recency-based | A conversation that still fits is sent in full. Once it does not, the last four turns are kept and everything older is cut to its first 220 characters and gathered into a recap, capped at about 4,000 characters and shrunk further when the prompt still does not fit. The recap is truncation, not a model-written summary, and old turns are not searchable by meaning -- unlike notes, there is no semantic recall over conversation history. The full transcript stays readable on screen; the limit is on what the model is sent. |
| Long-source research | Retrieve bounded excerpts instead of putting an entire book into the question. Prompt fitting accounts for history, model tokens, and answer space while preserving citation labels. Answers disclose partial coverage; targeted questions are supported, not a guaranteed exhaustive review of every chapter. |
| Provider choice | Configure local models, a self-hosted endpoint, or a supported cloud provider. The model connection is shown separately from context and web mode. |
| Model settings | Manage generation and embedding configuration separately; local models require suitable weights and hardware. |
| Embedded or server-based models | On desktop, use embedded llama.cpp with local GGUF files, Ollama, or an OpenAI-compatible endpoint; cloud options include OpenAI and Anthropic. |
| Page and selection analysis | Run knowledge analysis for the current page or selected blocks instead of processing everything. |
| Explicit writing tools | Summarize, find links, and open writing assistance from Chat's tools rather than separate competing conversation tabs. Asking a question never silently rewrites your notes; insertions and rewrites require their explicit actions. |
| Reviewable ASK actions | Ask to group open TODOs by similarity, create a related-topic reference page, or clean up rough notes. Inspect and edit the proposal before Apply. Task groups reference original blocks without duplicating or moving tasks; cleaned-up drafts are appended below the original. Graph/source checks reject stale proposals, and insertions are undoable. |
| Safe summary insertion | Generated summaries remain associated with their source page. **Insert into page** adds a linked block tree after the captured reading position, leaves original text unchanged, and records one undo action. It reuses existing concept pages, creates new concepts only on insertion, and reports ambiguous concepts left unlinked. Code, math, URLs, and existing links are protected. |
| Ask about long videos and notes | Block context searches the block and its children; page context searches only the selected page or journal day. Chat selects bounded, relevant excerpts from current text rather than pasting the whole transcript into the question. Keyword retrieval works immediately without an embedding index; available, current vector matches improve ranking. Full prompts, history, and answer reserves are fitted to the model context, using the native tokenizer for embedded models. Long sources may be only partially covered. |
| AI writing assessment | The right panel's **Analysis** tab offers local procedural scoring or **Procedural + AI**, with independent procedural and LLM AI-likeness percentages—not a blended score or calibrated authorship probability. The selected local/server LLM reads the original text and returns quoted observations, counterevidence, uncertainty and coverage; failures leave its score unavailable. Its separate rubric is editable in **Settings > AI > AI writing assessment prompt** and also serves **Writing assistance**. Text-artifact scanning reports actual character/citation matches, never verified statistical watermarks. These fallible assessments alone must not justify grading penalties or discipline. See [analysis help](ui/src-tauri/resources/welcome/pages/Help%20-%20AI%20Analysis.md). |
| Natural rewriting | **Rewrite naturally** makes small wording edits in the selected block or page, including scientific and technical text. Grafium retains protected numbers, citations, and formatting instead of asking the model to reproduce them; this limits sentence rearrangement. Invalid proposals leave the affected wording unchanged and are reported by block and line; validated edits apply together. Block identities and unsupported blocks stay unchanged. Review meaning and scientific details before keeping changes. In journals, Page scope uses only the selected day. Rewrites are guarded against concurrent edits and recorded as one Ctrl+Z undo action; Ctrl+Y redoes them. No guarantee of lower scores from external detectors. |

**Grafium owns web access, not the model provider.** Web search and Deep web
research run Grafium's search and page-reading tools, then pass evidence through
the configured model's normal API. An OpenAI-compatible DGX Spark or another
self-hosted model server does not need internet access or provider-native
browsing. Grafium itself needs network access for web modes; it does not switch
models to obtain it.

**No web is not a privacy switch for the model connection.** An API-connected
model still receives your question and selected note evidence, even in Answer
mode. A configuration called "cloud" can point to a private server; it does not
mean that server can browse. Web modes send derived queries to external search
engines and contact websites. Model and media downloads also require network
access.

### Your workspace, your files

| Feature | What you can do |
| --- | --- |
| Multiple graphs | Create and switch between separate graph folders. |
| Portable Markdown | Keep page and journal content as ordinary `.md` files, with graph-relative assets. |
| Live file watching | Edit files externally and let Grafium reconcile the changes with its index. |
| Media import inbox | Media imported by URL is filed under `ImportedMedia/` so untriaged material collects in one place instead of scattering. Importing into today's journal is unaffected. |
| Filesystem and WebDAV sync | Configure USB drives, mounted network folders, or a WebDAV server such as Nextcloud; run **Sync Now** from Settings. |
| Target availability | Configured auto-sync targets synchronize when the native monitor detects that they have become available. |
| Sync reporting | See pushed/pulled files, deletions, conflicts, and errors. File sync is not simultaneous collaborative editing; review conflicts and keep backups. |
| Note conflict markers | A page or journal edited on two devices is merged block by block. Edits in different places combine; a clash in the same place becomes `YOURS` / `THEIRS` marker lines in this device's copy for you to resolve by hand. The note is not uploaded until the markers are gone, and both originals stay in `.grafium/sync-recovery/`, trimmed after 30 days or past 256 MB and never while the note is unresolved. |
| Theme choice | Use built-in light, dark, and OLED themes, including GitHub Light and GitHub Dark, with vivid, contrast-tuned reds, blues, and complementary accents for headings, tags, and callouts. Matrix keeps its green-on-black character with more colorful highlights. |
| Background transparency | Auto follows recognized smplOS themes and their background opacity on supported Linux desktops, without fading text/icons or changing opacity on focus. Explicit Grafium palettes and unsupported desktops stay opaque; menus, paper/media, and the 3D space scene retain readability backgrounds. |
| Reading width | Adjust narrow-view padding as a percentage on each side; the default is **15% per side**. |
| Wide mode | Switch between full-width and narrow reading layouts; the selected mode is remembered across app launches. Graph and All Pages always use the full width. |
| Zen mode and panels | Hide distractions or toggle the left and right sidebars independently. The left menu starts open on desktop and remembers your open/closed choice across launches. |
| Findable settings | Filter labels and help text with literal search terms, and open categorized keyboard-shortcut help. |
| Maintenance tools | Manually re-index Markdown and every original book copied into the graph, retrying extraction while preserving identities, annotations, favorites, review progress, and handwriting recognition. Rebuild search data and queue vector refresh; inspect asset-cleanup candidates or preview task-completion backfills separately. |
| Recoverable asset cleanup | Deleted text/blocks move newly unreferenced attachments to persistent graph-local trash; Undo restores references and files. Settings offers manual cleanup plus selected/all restore or explicitly confirmed permanent deletion. Shared references are kept conservatively. |
| Responsive workspace | Use the desktop layout or Android's adapted editor controls. |
| Theme-aware startup | Apply the saved theme before showing the desktop window; defer optional screens and local embedding-model loading. |

Your notes are portable, but Markdown is not a complete backup of every piece of
application state. Preserve graph folders, assets, and application data when
backing up or moving installations, including review scheduling and other database
history. Keep credentials and private data out of public repositories.
Sync sends graph files to the destinations you configure; use destinations you trust.

**Asset Cleanup:** Save pending edits before scanning or confirming a move.
Deleting text or blocks automatically moves newly unreferenced attachments into
persistent graph-local trash; Undo restores references and files while the
attachments remain in trash. Whole-page asset cleanup uses the same trash,
without making page deletion itself undoable.
Automatic cleanup errors appear as graph-bound notifications without
discarding a successful text edit or its Undo history. Restoration errors
instead stop Undo so it can be retried after resolving the error.
AI chat messages, citations, and conversation context are not checked for page
or attachment ownership. Old chat links may stop opening after cleanup; save
an excerpt as a note if its attachments should be kept.
The scan checks indexed data references and saved graph text, including
Markdown, JSON-LD notes, and configuration; unsaved drafts are not covered. Conservative
filename matching can retain duplicates. The preview is bound to its graph, and
references and file contents are checked again before moving. Only confirmed
moves leave the preview; errors remain visible.
References inside binary archives or books are not inspected, so this is not an
exhaustive check of every possible reference.

Moved attachments retain their relative paths under a unique
`.grafium/asset-trash/` directory. Results show the absolute recovery directory.
In **Settings > Asset Cleanup > Asset trash**, choose **List trash** or
**Refresh trash** to see original paths, trash paths, and sizes. **Open containing
folder** opens that trash copy's folder in the default system file manager
(Linux uses the directory MIME handler), without restoring or deleting it.
Refresh after external file changes. Restore selected
or all copies to their original graph-relative paths. **Never overwrite an
existing original**: restoration refuses conflicts and keeps the trash copy.
Restoring files does not recreate deleted notes. Only confirmed changes leave
the graph-bound preview; failures remain visible.
When versions share an original path, automatic Undo refuses to guess.
Compare their batch paths, sizes, and SHA-256 fingerprints, restore the intended
copy, then retry Undo. The explicit version choice is recorded persistently;
other copies remain in trash, and purge records prevent silent substitution.
There is no automatic purge, expiration, or disk-pressure deletion, and **no disk
space is freed** until you explicitly choose **Permanently delete** for selected
or all trash copies and confirm. **Undo cannot recover permanently deleted
attachment bytes**: Undo that needs a purged attachment fails explicitly rather
than silently restoring broken references. Tiny deletion records remain after
purge, not the attachment bytes. Keep an independent backup if needed. Trash is
device-local and never synced; removal of the original attachments will sync,
but other devices do not receive these recovery copies.

On smplOS, Auto reads `app_background_opacity` from
`current/theme/colors.toml` (decimal `0.0` through `1.0`). Older themes fall back
to `popup_opacity`, then `1.0`; invalid explicit values log an error and use opaque.
Palette edits and replacements update live. Unknown system names use the default
opaque palette, not a custom palette import. Native alpha needs a rebuilt Grafium
and one normal quit/reopen; the compositor must keep whole-window opacity at
`1.0`. Linux needs an RGBA visual and, on X11, an active compositor. On WebKitGTK
2.44 or newer, Grafium defaults to shared-memory rendering: this preserves native
background alpha without the GPU-DMABUF transport that can trigger Wayland
protocol errors. Older engines keep the safe opaque renderer. Explicit
`WEBKIT_DISABLE_DMABUF_RENDERER` or `WEBKIT_DISABLE_COMPOSITING_MODE` environment
overrides are respected; Settings explains when they prevent transparency.
Remove such an override and quit/reopen to use the default shared-memory path.

Supporting text (including flashcard hints and settings descriptions) keeps
readable contrast on solid UI surfaces; on glass it uses body-strength colors
rather than faint grey. Foreground images and text remain opaque. Since wallpaper
is outside Grafium's control, use an explicit opaque palette for predictable
reading contrast.

Auto consumes the current smplOS semantic palette, not only its name. This includes
the OLED-black Grafium theme and valid custom palettes; same-name color edits and
the Settings preview update together. Missing or invalid palettes are diagnosed
with an opaque built-in fallback. Explicit Grafium palette selections are not
overwritten by system changes.

### Useful shortcuts

| Action | Shortcut |
| --- | --- |
| Global search | `Ctrl/Cmd+K` |
| Focus the current view's filter (where available) | `Ctrl/Cmd+F` |
| Command palette | `Ctrl/Cmd+Shift+P` |
| Today's journal, ready to edit | `Ctrl/Cmd+Shift+J` |
| Go to date calendar | `Ctrl/Cmd+G` |
| Go to link (fuzzy page picker) | `Ctrl/Cmd+L` |
| Chat | `Alt+C` |
| Left / right sidebar | `Ctrl/Cmd+B` / `Ctrl/Cmd+Shift+B` |
| Bionic reading | `Ctrl/Cmd+Alt+B` |
| Library bookmark | `Ctrl/Cmd+Alt+M` |
| Bold selection in the block editor | `Ctrl/Cmd+Alt+Shift+B` |
| Scroll the main page, book, journal, or task pane (even while editing) | `Page Up` / `Page Down` |
| Graph / Flashcards / Tasks | `Ctrl/Cmd+Shift+G` / `F` / `T` |
| Previous / next journal | `Ctrl/Cmd+Shift+,` / `Ctrl/Cmd+Shift+.` |
| Wide / Zen mode | `Alt+W` / `Alt+Z` |
| Import media / books | `Alt+M` / `Alt+B` |
| Insert current time | `Alt+T` |
| Insert the `[[personal/diary]]` link | `Alt+D` |

Navigation mode also supports sequences such as `g j` (journal), `g g` (graph),
`g f` (flashcards), and `t w` (wide mode). They do not run as navigation commands
while you are typing in the editor.

Page Up/Down do not move the note cursor or require a click in the reading pane.
Modified keys, including Shift+Page Up/Down selection, retain their editor behavior;
menus and dialogs keep their own keyboard navigation. Graph controls are unchanged.

## Download

[Get a release build](https://github.com/KonTy/grafium/releases/latest) or
[browse all releases](https://github.com/KonTy/grafium/releases).

| Platform | Packages |
| --- | --- |
| Linux x86-64 | AppImage, Debian package (`.deb`), and Fedora RPM (`.x86_64.rpm`) |
| Linux ARM64 (for example NVIDIA DGX Spark) | AppImage, Debian package (`_arm64.deb`), and Fedora RPM (`.aarch64.rpm`) |
| Windows | Installer (`.exe`) and MSI |
| Android | APK (arm64), signed with Grafium's release key; F-Droid submission pending |

Grafium is in active development. This README describes the current source;
packaged releases may not include the newest additions. Android's embedded desktop
AI/transcription engines are not included in its build. An APK explicitly named
`unsigned` needs signing before it can be installed. macOS packages are not
currently produced by the release workflow.

The Linux pipeline builds unsigned RPMs and checks installation, packaged native
libraries, and `grafium --version` using DNF in clean Fedora 44 and 45 containers.
This is package/runtime-loader coverage, not a graphical or GPU test.
Install a downloaded RPM with `pkexec dnf install ./Grafium-<version>-1.x86_64.rpm`
(use the `aarch64` package on ARM64). No DNF repository is configured.
Checksums accompany the packages; a checksum is not a publisher signature.
RPMs stay in workflow artifacts for local signing and manual release upload;
CI has no RPM signing key and does not publish unsigned RPM release assets.
After locally signing an RPM, regenerate its checksum and make a detached
signature locally before uploading it with the package.

Run **Release > Run workflow** on `master` with **release_tag** empty to build
Linux artifacts without publishing a release or running Windows/Android jobs.
Download RPMs from that run's `linux-artifacts` or `linux-arm64-artifacts`.
Version-tag builds also stage RPM artifacts while preserving the existing
all-platform release gates. Older releases are not retroactively changed.

## Build from source

Use a stable Rust toolchain, Node.js 20 or newer, npm, and the
[Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/).
Desktop builds also compile the embedded llama.cpp, Whisper and Cohere Transcribe engines: install a
C/C++ toolchain, CMake, Clang/libclang, and the Vulkan development tools, including
`glslc`. A working Vulkan driver enables GPU acceleration.

On Ubuntu/Debian, the development packages include:

```bash
sudo apt install build-essential pkg-config cmake clang libclang-dev libssl-dev \
  libwebkit2gtk-4.1-dev libsoup-3.0-dev libgtk-3-dev librsvg2-dev \
  libappindicator3-dev patchelf libvulkan-dev glslc
```

On ARM64 Linux (for example DGX OS on NVIDIA DGX Spark), use the same packages,
replacing `libappindicator3-dev` with `libayatana-appindicator3-dev` and adding
`spirv-headers`. The **Linux ARM64** GitHub workflow builds the ARM64 packages on
a native ARM runner; run it by hand or let **Release** run it for a version tag.

On other Linux distributions, install the equivalent GTK 3, WebKitGTK 4.1,
libsoup 3, librsvg, and Vulkan development packages. Windows builds need the MSVC
C++ build tools, WebView2, and a Vulkan SDK.

Run these commands **from the repository root**:

```bash
# Install the frontend dependencies.
npm --prefix ui ci

# Run the native app in development.
npm --prefix ui run tauri -- dev

# Build the Linux packages (needs cargo-tauri).
./scripts/build-release.sh linux

# Or build the native executable without installers.
npm --prefix ui run build
./scripts/cargo-isolated.sh cargo build --release -p grafium
```

Use `scripts/build-release.sh` for packages: a plain `tauri build` does not add the
private llama/GGML libraries. On Windows, set `CARGO_TARGET_DIR` on the checkout's
drive, run `python scripts/tauri-bundle-config.py override.json`, and pass
`--config` with that file, as the release workflow does.

Build output stays outside the checkout. `scripts/cargo-target-dir.sh` prints the
directory: a per-checkout folder under `~/.cache/grafium/builds`, or
`/mnt/development/builds/grafium` on the maintainer's machine. `GRAFIUM_BUILD_ROOT`
or `CARGO_TARGET_DIR` overrides it. The executable is in `release/` there and the
installers are in `release/bundle/`. Desktop builds also require a verified private native dependency closure:
generated llama/GGML libraries and ABI-sensitive non-platform SONAMEs resolved by
the linker, especially the JXL libraries when the build uses that ABI. Distribution
platform libraries such as glibc, GTK/WebKit, Vulkan and Mesa remain system-owned.
JXL required by Grafium or its private libraries is bundled; JXL used only by the
distribution's WebKit stays system-owned.
Distribute the package, not just a bare executable copied elsewhere.
Keep `custom-protocol` as a crate feature rather than enabling it directly on the
`tauri` dependency, so development loads Vite and releases embed the built frontend.

### Keeping build caches small

Cargo never deletes anything from its target directory: every version bump, dependency
update, or toolchain upgrade leaves the previous copies behind, and a busy
checkout can grow past 80 GB. Prune it with:

```bash
scripts/prune-build-cache.py                  # this checkout
scripts/prune-build-cache.py --all-worktrees  # every worktree of the repository
scripts/prune-build-cache.py --dry-run -v     # list what would be removed
```

It keeps the newest build of every target, test harness, and feature set you
have built, plus everything those builds reuse, so the next build stays
incremental. Superseded copies and their incremental caches go at once, other
variants of a target after two days unused, dependency builds that nothing uses
after a day, and everything untouched for a week. A checkout with a build in
progress is skipped.

Once a build is deployed, `scripts/deploy-local.sh` goes further and empties the
checkout's build cache with `scripts/clear-build-cache.sh`. We can always
rebuild, and leftover build outputs are what kept filling the disk. The next
build starts from scratch. Set `GRAFIUM_KEEP_BUILD_CACHE=1` to keep the cache,
pruned as above, when you are about to build again.

Development builds keep only line tables for Grafium's own crates and no debug
info for dependencies. Test binaries are about three times smaller, and
backtraces still show files and line numbers.

### Knowing which build you are running

The release number in `Cargo.toml` is hand-bumped, so it stays the same across
many commits and cannot tell you whether a binary is current. Every build
therefore also records the commit it was compiled from:

```bash
grafium --version
# Grafium 0.0.123 (commit f8cb86e, built 2026-09-19T05:19:07Z)
```

The same string appears in the app under **Settings → About**, so you can check
a running instance without going back to a terminal. A `dirty` marker means the
build included uncommitted changes and therefore corresponds to no commit at
all.

`scripts/deploy-local.sh` installs a local build into `~/.local` and enforces
this. It **refuses** to install when:

- the frontend in `ui/dist` is newer than the binary, which would ship the
  previous interface embedded in an otherwise-new executable, or
- the binary's recorded commit differs from the current checkout, which happens
  whenever a rebuild is skipped or fails after an earlier one succeeded.

It also warns when the working tree is dirty, and when `HEAD` is behind its
upstream branch — that last one compares against the most recently fetched
state, so run `git fetch` first for it to mean anything. Each run ends by
printing the build it installed.

These checks exist because every one of these failures is invisible: the build
succeeds, the app starts, and it simply is not the code you expected, which
reads as "my change did nothing" and sends you hunting a bug that is not there.

`scripts/linux-private-libs.py` is the packaging gate. It copies only exact private
SONAMEs, rejects unresolved dependencies and platform-runtime copies, and verifies
that every bundled dependency resolves from `$ORIGIN` rather than an ambient
`LD_LIBRARY_PATH`. Staged private libraries receive their own `$ORIGIN` RUNPATH
so CMake build-cache paths cannot override the installed bundle. The synthetic
ELF regression runs with `python3 scripts/test-linux-private-libs.py`.

The AppImage check explicitly supplies its extracted AppDir with
`--appimage-root`. Linuxdeploy puts platform libraries and relocated copies of
private libraries in `usr/lib`; app-owned SONAMEs must still belong to Grafium's
private inventory and resolve inside that AppDir. Build-tree escapes remain errors.

Local deployment now stages the executable and its minimal private dependency
closure in one immutable build directory. It verifies staged loader dependencies
and build identity, records only SHA-256 receipts for displaced entry points, and
then switches the launcher atomically. After that it keeps only the build it
installed (set
`GRAFIUM_KEEP_BUILDS` to keep more) and any build a running Grafium still
uses. Older builds go, together with the entry-point backups that could only
restore them, and then the checkout's build cache is cleared. It does not
overwrite libraries mapped by a running app, stop Grafium, or change
graphs/settings. Restart Grafium after deployment to use the new build.

Grafium installs exactly one copy, for your user, at `~/.local/bin/grafium`.
There is deliberately no second system-wide install: two copies on one machine
means two entries in the application menu and no way to tell which build you
just launched. `scripts/install-system.py` is retained only for building
distribution packages — do not use it to install a local build.

The deployment also refreshes the Linux desktop entry and all installed icon
sizes. One desktop entry is installed, and the executable, its `grafium`
window class and that entry all share the same name, so Wayland panels resolve
the application icon and the menu lists Grafium once. Local launcher entries
use a distinct raster icon name to avoid stale system icons in custom menus
that search system directories first. When smplOS's `rebuild-app-cache` is
available, deployment refreshes its application index too.

<details>
<summary>Optional import tools and other interfaces</summary>

For scanned PDF imports, install Poppler (`pdfinfo`, `pdftoppm`) and Tesseract.
ImageMagick's `magick` command enables additional scanned-figure extraction.
Audio/video processing needs its configured transcription model and supporting
download/conversion tools; those are separate from ordinary note editing.

The repository also contains a source-built terminal interface:

```bash
cargo run -p grafium-tui -- /path/to/your/graph
```

Pass a graph path explicitly: without one, the terminal interface uses the current
directory. It is a separate interface, not a claim of desktop feature parity.

Android builds use Tauri's Android tooling and require JDK 21, the Android SDK,
NDK 27.0.12077973, Rust 1.100.0 with the `aarch64-linux-android` target, and
`tauri-cli` 2.11.1 (`cargo install tauri-cli --version 2.11.1 --locked`).
The canonical, reproducible release APK is built from a clean checkout with:

```bash
./scripts/build-android-release.sh
./scripts/sign-android-release.sh "$(./scripts/cargo-target-dir.sh)"/android-release/grafium-<version>-arm64-v8a-unsigned.apk
```

The build pins every toolchain, takes timestamps from the commit
(`SOURCE_DATE_EPOCH`), remaps build paths and drops build IDs, so two clean
checkouts of the same commit produce byte-identical unsigned APKs. F-Droid
rebuilds it from source and ships the developer-signed APK only when they match;
its draft recipe is in [`fdroid/`](fdroid/) and the store text in
[`fastlane/`](fastlane/metadata/android/en-US). The signing key never enters the
repository. The sign script defaults to `/mnt/development/keys/grafium/`
(`grafium-release.p12`, its `.password` file, alias `grafium`); override it with
`GRAFIUM_KEYSTORE`, `GRAFIUM_KEYSTORE_PASS` and `GRAFIUM_KEY_ALIAS`. The Android build uses no Google
Play Services: geolocation comes from a vendored, patched
`tauri-plugin-geolocation` (see its `GRAFIUM-PATCH.md`).
The old standalone `android/` companion is deprecated; it is not the current app.

For an Android package that will be signed by an OS or another distributor, build
and audit the maintained Tauri target without installing it:

```bash
ANDROID_HOME="$HOME/Android/Sdk" \
NDK_HOME="$HOME/Android/Sdk/ndk/27.0.12077973" \
scripts/build-release.sh android

ANDROID_HOME="$HOME/Android/Sdk" \
NDK_HOME="$HOME/Android/Sdk/ndk/27.0.12077973" \
python3 scripts/audit-android-apk.py \
  ui/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk \
  --output ui/src-tauri/gen/android/app/build/outputs/apk/universal/release/android-package-report.json \
  --expect-package com.grafium.app \
  --expect-abi arm64-v8a
```

The audit records package/version, SDK levels, ABI/native libraries, every
ELF's PT_LOAD alignment, permissions, manifest security flags, ZIP integrity,
16 KiB `.so` ZIP placement, the complete component export inventory,
signing status, certificate SHA-256 digests, and file hashes. The package
policy enforces an exact allowlist for exported components and their manifest
permissions. The APK carries the canonical Grafium AGPL text, bundled native
runtime provenance, reader frontend dependency licenses, PDF font/CMap/WASM
notices, and a hash manifest under `assets/licenses/`; the audit verifies each
against the repository source. The default policy requires
every PT_LOAD segment and packaged native library to be aligned for 16 KiB
pages. It never signs, installs, or launches the app. The
machine-readable policy beside the tracked Android sources is
[`ui/src-tauri/android/package-policy.json`](ui/src-tauri/android/package-policy.json).
An unsigned candidate is expected before platform signing; production distribution
must use one persistent authorized certificate and preserve it for updates. Do
not substitute a debug or test key. `scripts/build-release.sh` stamps builds
with the Git commit's `SOURCE_DATE_EPOCH`; direct audits must set the same
environment value so provenance matches the compiled revision:

```bash
export SOURCE_DATE_EPOCH="$(git show -s --format=%ct HEAD)"
```

For Android builds with a pinned epoch, `build.rs` also packages
`assets/build-receipt.json`. The audit compares its commit, dirty flag, epoch,
and UTC timestamp with the source/toolchain provenance instead of relying only
on the audit process environment.

`scripts/build-release.sh android` runs this audit automatically. The GitHub
release workflow only builds the unsigned APK; audit and sign it locally. Run
`:app:lintUniversalRelease` from `ui/src-tauri/gen/android` after local Android
generation. The local Android build uses the repository's lockfile-pinned Tauri CLI from
`ui/node_modules/.bin/tauri`, and the audit rejects a mismatched executable.

The SilentPulse receiver requires Grafium and SilentPulse to have identical APK
signing-certificate sets. Independently signed packages leave that bridge
disabled; Grafium's package and update identity are never changed merely to
enable an OS integration.

Android location insertion uses the platform `LocationManager`; the APK does not
require or bundle Google Play Services. Location is still requested only for the
explicit long-press editor action.

Implicit Android app backup and device-transfer copying are disabled for the
Grafium package. Keep graphs and private Library state in explicit, verified
backups; the package audit requires `android:allowBackup="false"` and explicit
Android 12+ data-extraction rules that exclude every app-owned storage domain
from cloud backup and device transfer.

</details>

### Development checks

```bash
cargo test -p grafium-core
cargo test -p grafium --lib welcome
npm --prefix ui test

# Browser setup, once; then run the integration suite.
cd ui
npx playwright install chromium
npm run test:ui
```

Browser tests start their own dev server and use Tauri IPC fixtures rather than a
personal graph. They exercise interactions that unit tests alone cannot cover,
including startup, journals, selection, tables, and graph rendering.

After building the frontend, Linux desktop users can run the isolated live Chat
endpoint check with `GRAFIUM_CHAT_TEST_ENDPOINT` set to an OpenAI-compatible base
URL and `GRAFIUM_CHAT_TEST_MODEL` set to a discovered model ID:
`cargo test -p grafium --lib native_chat_model_endpoint -- --ignored --nocapture --test-threads=1`.
It sends one synthetic question through the real Chat UI, checks persistence,
and explicitly releases its own Spark reservation. Spark checks use its loaded-model
default. To also qualify embedded Chat, set `GRAFIUM_CHAT_TEST_GGUF` to an existing
GGUF and `GRAFIUM_CHAT_TEST_WORKER` to the built Grafium executable. It exposes
the model through an isolated catalog, submits a real local request with CPU-only
admission and two inference threads, checks persistence, and shuts down its worker.
It uses temporary settings and a throwaway graph, never personal notes.

Background-transparency coverage is included in `test:ui`. On Linux,
`python3 ui/tests/transparency.webkit.py` additionally checks native WebKitGTK
backing-store alpha using synthetic content and an isolated Xvfb display
(requires PyGObject, Cairo, GTK3 and WebKitGTK 4.1). It verifies opaque text/icon
interiors at clear, translucent and opaque background values with Grafium's
legacy renderer safeguards enabled. Snapshots alone do not prove on-screen alpha:
WebKit's legacy software renderer can return transparent snapshots while painting
an opaque native widget. After `npm --prefix ui run build`, run
`cargo test --release -p grafium --lib native_window_appearance -- --ignored --nocapture --test-threads=1`
alone on a composited Linux display, with each of `GTK_THEME=Adwaita` and
`GTK_THEME=Adwaita:dark`. The test isolates HOME/config/data, uses the compiled Tauri
configuration and real Svelte Settings, and measures the complete GTK toplevel
drawing at 0, 0.5, 0.9 and 1 with opaque glyph interiors, resizing and remapping.
It also compares native frames before and after repeated scrolling in a long
synthetic document, both while reading and editing. Explicit renderer overrides
must be unset for this default-path test; set `GRAFIUM_TEST_LEGACY_RENDERER=1`
alongside an override to check its opaque fallback and Settings explanation.
It never opens personal graphs. This is native drawing coverage, not a desktop
screenshot; the compositor must still preserve the application's alpha.

The isolated book reader has synthetic EPUB, FB2, MOBI, and PDF fixtures:
`npm --prefix ui run test:books:ui` runs them in Chromium. On Linux,
`npm --prefix ui run test:books:webkit` exercises the installed WebKitGTK 4.1
engine using Python 3/PyGObject and Xvfb, without opening a personal graph.
The reader runtime and dependency notices are generated by `predev`/`prebuild`.

Private-reader persistence and transport checks run with
`cargo test -p grafium --lib private_reader:: --no-default-features`.
The Chromium and native WebKit book suites also check bounded full-spine
narration extraction and canonical EPUB passage navigation without external
resource requests. The shared wire-contract fixture is
`ui/tests/fixtures/private-reader-position.json`.

On Linux, run
`cargo test -p grafium --lib actual_webkit_seeks_and_resumes_two_hour_external_audio --no-default-features -- --ignored`
to exercise the real private media server through WebKitGTK/GStreamer. This
requires FFmpeg, Python GI, WebKitGTK 4.1 and Xvfb; it creates a temporary silent
two-hour MP3, seeks to one hour, and resumes after a pause longer than the stream
timeout. It does not open personal media or graphs. These desktop checks do not
verify Android headphone controls or locked/screen-off physical volume keys.

### Under the hood

| Layer | Technology |
| --- | --- |
| Core | Rust: graph storage, parsing, indexing, tasks, cards, imports, and optional AI |
| Database | SQLite with WAL, FTS5, JSON1, and pooled connections |
| Interface | Svelte 5 and CodeMirror 6 |
| Native shell | Tauri 2 and the platform webview |
| Rendering | Markdown, KaTeX, 2D canvas, and Three.js-powered 3D graphs |
| Local inference | Optional llama.cpp, Whisper and Cohere Transcribe integrations |

Model settings/schema, managed model files, native backends, conservative resource admission, and worker supervision
live in the internal [`model-runtime`](crates/model-runtime) Rust workspace crate.
Grafium supplies graph access, credential/settings storage adapters, and UI.
The crate has no graph/database or Tauri dependency and is
not independently released. See [AI setup and runtime safety](ui/src-tauri/resources/welcome/pages/AI%20Setup%20And%20Privacy.md)
for CPU fallback and the limits of process isolation. Native GPU recovery gets
one automatic attempt on the next model request, without an approval prompt.
If recovery fails, Grafium remembers slower mode across restarts. Chat's status
menu offers **Try faster mode**, **Keep slower mode**, and a direct **Change model**
link to AI Settings; long diagnostics stay under **Technical details**.

## Contributing and license

Bug reports, focused improvements, and documentation contributions are welcome.
[Open an issue](https://github.com/KonTy/grafium/issues) with clear reproduction
steps; use a small sample graph instead of sharing personal notes or credentials.

Grafium is licensed under the
[GNU Affero General Public License v3.0](LICENSE). Modified versions offered
over a network must make their corresponding source available to their users.
Bundled galaxy photography has its own [credits and usage information](ui/public/space/ATTRIBUTION.txt).
The bundled spell-check dictionaries are unmodified upstream Hunspell files; their
sources and licences are listed in [core/dictionaries/README.md](core/dictionaries/README.md).
