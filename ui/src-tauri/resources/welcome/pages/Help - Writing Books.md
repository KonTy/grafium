# Writing books in Grafium

**Library > My books** is a workspace for writing a book of your own. A book is
ordinary pages in your graph, so it is plain Markdown that syncs, searches and
links like everything else. (The **Reading** shelf is the separate private
reader for books you read.)

## What each tab means

- **Manuscript** - the book itself, as a table of contents: chapters, with
  scenes inside them. Each chapter or scene is a page you write in the normal
  editor.
- **Codex** - your story bible: one page per character, place, item, piece of
  lore or subplot. Each starts from a short template. Keep facts here so you
  never have to re-read the manuscript to remember an eye colour.
- **Plot** - the outline and structure: premise, acts, turning points, and notes
  on what must be set up and paid off.
- **Notes** - everything else: research, ideas, deleted scenes.

Planned next: **Arcs** (how a character or storyline changes), **Brainstorm**
(AI ideas that use your Codex), **Check** (continuity across chapters) and
**Export**.

## Where the table of contents is stored

In the book's **Manuscript** page. Each top-level block is a link to a chapter
and blocks nested under it are its scenes. Reorder by dragging blocks in that
page (use **Edit table of contents**). Order lives in the blocks, not in page
names, so renaming a chapter never reorders the book.

## Workflow

1. **New book**: give it a title and a category (novel, memoir, paper...).
2. In **Plot**, write the premise and a rough three-act outline.
3. In **Codex**, add the main characters and places as they come to you.
4. In **Manuscript**, add chapters, then scenes inside them. Open a scene and
   write.
5. Whenever you invent a fact, add or update its Codex page and link to it with
   `[[Mara]]`-style links.
6. Mark progress with the status (draft, revising, complete, shelved). Filter and
   sort your shelf by category, status or recent use.

## Files

A book `My Novel` is stored under `Books/My Novel/` as `Manuscript/`, `Codex/`,
`Plot/` and `Notes/` folders. Names cannot contain `/ \ [ ] # | : * ? " < >`.
