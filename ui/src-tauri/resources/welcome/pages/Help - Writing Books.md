# Writing books in Grafium

**Library > My books** is a workspace for writing a book of your own. A book is
ordinary pages in your graph, so it is plain Markdown that syncs, searches and
links like everything else. (The **Reading** shelf is the separate private
reader for books you read.)

Press **F1** on any tab for how-to steps with two worked examples (a scientific paper and a LitRPG novel).

## What each tab means

- **Manuscript** - the book itself, as a table of contents: chapters, with
  scenes inside them. Each chapter or scene is a page you write in the normal
  editor.
- **Codex** - your story bible: one page per character, place, item, piece of
  lore or subplot. Each starts from a short template. Keep facts here so you
  never have to re-read the manuscript to remember an eye colour.
- **Arcs** - how a character or storyline changes from start to end: where
  it begins, each turning point, where it lands. Check it against the chapters.
- **Plot** - the outline and structure: premise, acts (or IMRaD sections for a
  paper), turning points, and what must be set up and paid off.
- **Brainstorm** - an AI chat that has read your book. Pick a section, then
  click a prompt ("Ideas for this section", "How do I finish the plot?",
  "Continuity check") or type your own. Every question carries your style,
  Codex, Arcs, Plot, chapter list and the chosen section.
- **Notes** - everything else: research, ideas, deleted scenes.
- **Export** - join the manuscript in table-of-contents order and save it as
  Markdown, EPUB, or print / save as PDF. "Add EPUB to Library" imports the finished
  book into your Library so you can read it there and have it read aloud.

## Style and field

Choose a **writing style** when you create a book (literary fiction, thriller,
fantasy, memoir, popular non-fiction, scientific paper, review article, white
paper, grant proposal, thesis chapter). For papers, also choose a **field**
(microbiology, geology, medicine...). The style and field shape every AI answer
and the starting outline, and decide which prompts are offered. Change them or
add a one-line **voice** from **Style** under the book title.

## Prompts

Brainstorm groups prompts as Brainstorm, Write, Check and Research. Research
prompts search the web (for example PubMed and NIH papers on a topic) and list
only sources actually found; always open the links to verify. Add your own on the
book's **Prompts** page, one block each, as `Label => prompt`. Use `{{section}}`
and `{{topic}}` where the chosen section or topic should go.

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
`Arcs/`, `Plot/`, `Notes/` and `Prompts/` folders. Names cannot contain `/ \ [ ] # | : * ? " < >`.
