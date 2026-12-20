# Release notes

## 0.0.233 - Write by hand

A new **Write** button on every page (and `/draw` in a block) opens a full-screen canvas for a stylus: pen, eraser, four colors, three thicknesses, undo/redo, extra space, and palm rejection once a pen is detected. **Insert** saves the drawing as a normal PNG in the graph's assets and puts it in the page with the caret below it. Converting handwriting to text is not part of this release. The unused SVG stroke writer from early development was removed.

## 0.0.232 - Delete images

Right-click an image and choose **Delete Image**. It is removed from the page, and if no other page, note or database entry mentions the file, it is moved out of the graph's assets into the recoverable asset trash (`.grafium/asset-trash`) so it stops using space. Files still used elsewhere are left alone.

## 0.0.231 - Story map

A new **Story map** tab in every book, built from your own pages (nothing extra is stored).

- **Timeline**: scenes across, characters, places and ideas down, with a dot wherever one appears.
- **Who meets**: which characters share scenes, and which scenes.
- **Universe**: a ring of Codex entries linked to the scenes they appear in; click one to highlight what it touches.
- **Checks**: entries never used, characters who appear once, and characters last seen early. Matching is by name.
- F1 help for the tab.

## 0.0.230 - Guided book writing

Books now walk you through the writing instead of opening on a blank screen.

- **New Premise tab**, first in the row, with guided questions (a research
  question for papers). Existing books get one when opened.
- **Stage strip**: Premise, Outline, Characters, Chapters, Writing, Polish, with
  ticks for what you have written and a **Next** button. A book reopens at its
  next stage.
- **Tabs reordered** (Plot is now Outline) and two new Brainstorm prompts:
  sharpen the premise, and outline from it.
- F1 help for the Premise tab and an updated My books overview.

## 0.0.226 - Write books and papers in Grafium

**Library > My books** is a new workspace for writing a book, novel or scientific
paper, with an AI co-writer that has read your whole project.

- **Books as pages.** A book is plain Markdown in your graph (`Books/<title>/`),
  so it syncs, searches and links like any note. A shelf with categories, status
  filters, search and sorting lists your books.
- **Manuscript, Codex, Arcs, Plot, Notes.** A table of contents of chapters and
  scenes, a story bible (characters, places, lore, subplots), arcs for characters
  and storylines, and an outline.
- **Styles and fields.** 11 writing styles (literary fiction, thriller, fantasy /
  sci-fi, memoir, popular non-fiction, scientific paper, review article, white
  paper, grant proposal, thesis chapter) plus 7 fields (microbiology, geology,
  medicine, computer science, physics, social science, humanities). Style, field
  and a one-line voice shape every AI answer and the starting outline.
- **Brainstorm.** A chat that sends your style, Plot, Arcs, Codex, chapter list
  and a chosen section with every question. Clickable prompts for brainstorming,
  writing, checking (continuity, arcs, character voice) and web research
  (key papers, counter-evidence, fact-checking). Add your own prompts on the
  book's Prompts page.
- **Export.** Markdown, EPUB, print / PDF, or **Add EPUB to Library** to read and
  listen to your finished book.
- **Navigation.** Back and forward now step through books and tabs.
- **F1 help.** Press F1 on any My books tab for how-to steps with worked examples
  (a scientific paper and a LitRPG novel).

Also in this series: LUFS (-16) loudness normalization for audio and video, an AI
analysis tab, network/local search sources, a Whisper crash fix, and a release
pipeline for all platforms.

Not yet: a dedicated Check tab with rolling chapter summaries, docx export, and
editing built-in prompt presets in Settings.
