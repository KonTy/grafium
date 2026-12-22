# Help - Editor

Press **F1** while editing for quick editor help.

- **Enter** creates a block; **Shift+Enter** adds a line inside it. At the end
  of a block that shows its children, Enter starts its first child; at the very
  start of a block, it adds an empty block above. The new block is saved where
  you see it, so it stays there after a restart.
- Start a numbered item with `1. ` or `1) ` (or another number).
  **Enter** continues with the next number at the same outline level, keeping
  any text after the caret in the new item. Press **Enter** on an empty
  numbered item to remove its number and continue as ordinary text, without
  adding another blank block. A number alone, including `2.`, `2)`, or
  `2.1. ` with only spaces after it, is empty. **Escape** removes an empty number and leaves
  edit mode; it never discards a nonempty item. **Shift+Enter** adds a line
  without continuing the number. Numbered items show their number, not an
  extra outline dot. Code fences never continue numbered lists.
  Relationship guides stop before the number or text rather than crossing it;
  parent items keep their collapse control.
- On a numbered item, **Tab** moves only that item and its children beneath
  the previous sibling. For example, indent `3. ` beneath `2. Step` to get
  `2.1. `; **Enter** then continues `2.2. `, `2.3. `, and so on.
  Further indentation adds another level, such as `2.2.1. `.
  The `)` style works too: `2.1) `, `2.2) `. The final `.` or `)` distinguishes
  a numbered prefix from ordinary decimal text such as `1.5 metres`.
  **Shift+Tab** moves the item and its children back out and uses the next
  number after its former parent. Existing numbered children of a moved item
  keep their final counts under its new prefix; other siblings are not
  renumbered. Numbered rows reserve the same compact control gutter before
  and after nesting, so the parent does not jump sideways when it gains a child.
  Explicit selections of several blocks still move as a group.
- Inside a fenced code block, **Enter** adds a code line and paste keeps all
  text in that block, including indentation, blank lines, and trailing spaces.
  Type three backticks at the start of a line to insert an opening and closing
  fence, then paste between them. To continue writing below the code, move
  after the closing fence and press **Enter twice**: the first adds an exit
  line and the second creates the next outline block without splitting the
  code. **Escape** renders the code without creating a following block.
  You can also paste a complete fenced snippet;
  matching backtick or tilde fences stay together. Code is literal text, even
  when the clipboard also contains rich formatting. Outside code, normal paste
  still creates outline blocks from paragraphs and lists; **Ctrl/Cmd+Shift+V**
  keeps the pasted content in the current block.
  While a multi-block paste is saving, its remaining text stays visible below
  the editor. A save error keeps that text available to copy; do not close the
  app until saving finishes or you have preserved the unfinished text.
- **Tab** indents; **Shift+Tab** outdents. An outdented block moves below its
  old parent's remaining children, and the guide lines follow it immediately.
- Deleting a block removes only that block: **Backspace** or **Delete** in an
  empty block, or **Delete** on selected blocks. Its children move up into its
  place with their own children, even when they were folded. **Undo** puts the
  block and its children back. **Cut** still moves the whole branch, including
  folded children, because that is what it copies.
- **Backspace** in an empty block also handles a lone bullet or number:
  it removes that row and puts the caret at the **end of the previous visible
  block**. Further Backspace removes previous empty rows or erases text from
  that end. At the start of a nonempty block, Backspace moves to the previous
  block's end without merging or discarding either block's text.
  With no previous block, an empty row moves editing to the next block's start.
  The last empty block stays available for writing.
- **Ctrl/Cmd+Alt+Shift+B** formats selected text as bold Markdown.
  **Ctrl/Cmd+Alt+B** instead toggles Bionic reading without editing the source.
- Click the compact triangle beside a heading to collapse or expand its
  children. The full gutter area remains clickable.
- Blocks already have an outline bullet. A block starting with a Markdown list
  (`- text`, `* text`, or `+ text`) uses that bullet for its first item instead
  of showing two. Further items and nested lists keep their own markers.
  Source text is unchanged; `_ text` is literal text, not a Markdown list.
- Markdown list markers have distinct shapes: `* text` shows a dot,
  `- text` a diamond, and `+ text` a square. This always applies to rendered
  lists, including nested lists and books; ordinary blocks keep their dot.
  Other Markdown editors may display all three as the same bullet.
- Type `/` for commands, such as `/TODO` or `/time`, which inserts the current
  time just like **Alt+T**. Commands open at the start of a word, so a `/`
  inside a link or a web address never brings them up.
- Link pages with `[[Page Title]]`: typing `[[` lists pages only, filtered by
  what you type.
- Type `#` to add a tag: your existing tags come first, then other pages, and
  typing filters by any part of the name (`#sky` finds `deep sky`). A tag with
  spaces is written `#[[deep sky]]` for you. The list opens while you type or
  erase a tag, not when you click into one. Unless a name matches exactly, what
  you typed is offered too, as a *new tag*, so Enter never swaps it for a
  different tag.
- Bold, italic and strikethrough shortcuts can be changed in **Settings >
  Keyboard Shortcuts > Editor**. Undo (`Ctrl+Z`) and redo (`Ctrl+Shift+Z` or
  `Ctrl+Y`) are built in.
- Headings from `#` through `######` use theme-aware red, blue, purple, cyan,
  orange, and pink. Tags and callouts also use the selected theme's palette;
  change it in **Settings > Theme** without modifying your notes.
- Use the right panel for references, search, and questions.
- Pasting from a web page converts supported rich content to Markdown,
  including tables, links, formatting, lists, and images. Copying an image
  directly or pasting a screenshot saves it into the graph's assets, including
  on desktop webviews that do not expose image clipboard files. Page-local
  images remain portable when the graph is copied between desktop and Android.
  A pasted
  HTML table leaves edit mode after saving so the rendered table appears
  immediately.
- On Android, tap **Time** in the editor bar to insert the current local time.
  Hold **Time** to request the current location and insert both. Grafium asks
  for Android location permission only when you use the hold action. In the
  Journal on both desktop and Android, **Go to date** and **Go to link** sit
  in the top toolbar immediately before Search, without a separate row above
  your notes. Zen mode keeps the two buttons above the journal while the
  top toolbar is hidden.

Clicking a block's text opens it for editing. Controls inside a rendered block
act on themselves instead: ticking a task checkbox, sorting a table column, or
following a page link, a tag or an in-page anchor does what you clicked without
also opening the editor. A plain web link still opens the block for editing
after it follows the link. Query result rows that carry a block reference are
reachable with **Tab** and open with **Enter**.

## Right-click menu

Grafium has one right-click menu, and it changes with what is under the
pointer. It opens right at the pointer, at any zoom level, and it replaces the
browser's own menu throughout the app. Its sections always come in the same
order:

1. Spelling suggestions, **Add to dictionary** and **Ignore for now**, on an
   underlined word.
2. What belongs to the thing you clicked. On a block that is **Make link** for
   selected text, **Turn bullet into TODO** or **Turn task into bullet**,
   **Copy block**, then **Rename page** and **Delete page**. A block you are
   typing in offers these same actions, and they use the text as you have
   typed it so far. When blocks are selected, **Clear selection** is added and
   the block actions apply to all of them. On an image it is the size choices
   and image actions, including **Delete Image**: it removes the image from the
   page, and moves its file to the recoverable asset trash when no other page
   uses it. In the sidebar, All Pages, the page tree, the journal
   and the chat list it is that row's actions.
3. **Cut**, **Copy**, **Paste** and **Select all**, wherever you can type or
   have text selected. **Cut** and **Copy** are greyed out with nothing
   selected. A password field offers only **Paste** and **Select all**.

Items that do not apply are left out, so the menu is only as long as it needs
to be, and a right-click on something with nothing to offer shows no menu.

- **Menu** key or **Shift+F10** opens it at the caret instead of the pointer.
- **Up** and **Down** move through it, **Home** and **End** jump to the ends,
  **Enter** chooses and **Escape** closes it and returns you to where you
  were. **Tab** also closes it. Clicking elsewhere or scrolling the page
  closes it too, and the click still reaches what you clicked.
- Inside an open book or an embedded video, the system's own menu still
  appears.

## Write or draw by hand

Press the pen icon (**Write**) in the top toolbar while a page is open, or type `/draw` in a block, to open a full-screen canvas for your stylus.

- Pick **Pen**, **Eraser** or **Scroll**, a color and a thickness. **Undo** and **Redo** (Ctrl/Cmd+Z) step through strokes. **More space** adds room below.
- Once a pen touches the screen, **Pen only** turns on so a resting palm does not mark the page. Switch to **Scroll** to move around with a finger. On Android, opening the writing canvas also hides the system status and navigation bars (immersive mode) so a resting forearm cannot accidentally close or leave Grafium.
- **Pressure** (on by default) makes strokes thicker the harder the pen presses, so you can sketch with varied line weight. Turn it off for a constant line width.
- **Lag stats** shows live pen latency numbers (average/max milliseconds for delivery, painting and gap between events) while you draw. Use it to tell whether lag comes from the app or the device.
- The **guide** drop-down defaults to wide light-blue lines and also offers a math grid, dots, or no guide, with compact **− / +** buttons beside it to adjust guideline contrast. Your pen thickness, guide choice, and guide brightness are remembered from note to note. Guides are only a visual aid and are not saved with the drawing.
- **Insert** saves the drawing as an ordinary PNG image in the graph's assets and places it at the caret (or at the end of the page), with the caret on the line below. Empty space below your last mark is cropped.
- The canvas follows your theme: on a dark theme the page is dark and ink is light so you can see it. Saved drawings are stored with a white page and dark ink.
- **Edit a drawing:** press the pencil button at the top-right or bottom-right of a saved drawing (the **Aa** button next to it converts the handwriting to text), or long-press (right-click) it and choose **Edit Drawing…**, add more strokes, then **Save**. The same menu offers **Convert Handwriting to Text…** and **Delete Image**. Saved drawings display in light ink on dark themes.
- **Add to Studies** now lives in the page's **…** menu.
- Because it is a normal image, **Delete Image** and **Save Image As...** work on it too.
- **Turn to text** (next to Insert) saves the drawing and opens the text conversion right away.
- The handwriting model lives in the same on-machine models folder as your other local models (Settings > AI), in a `handwriting-model` subfolder. Point the folder elsewhere and put the model there to use your own copy.
- **Convert to text:** right-click the drawing (long-press with a stylus or finger) and choose **Convert Handwriting to Text…**, or tap the **Aa** button on the drawing. Recognition runs entirely on this device, with no network. The review box opens **inline right below the drawing** so you can scroll up and down to compare against your handwriting, fix any mistakes, and choose **Insert text** (keeps the drawing) or **Insert & delete drawing** (replaces the drawing with text).
- **Learn from my edits & Train on my writing:** leave **Learn from my edits** checked when fixing recognized text, or open **Train** in the drawing toolbar (or **Train on my writing…** in the review box) to write guided sample sentences. Samples, raw strokes, and word corrections save inside `knowledge/handwriting/` in your graph so USB sync carries them automatically. A word is fixed automatically once you have made the same correction twice; changing it back forgets it. Rewording a sentence is not learned. Sync your graph to Desktop and run `scripts/train-handwriting-lora.py --graph <your-graph>` to fine-tune a personal TrOCR model into `knowledge/handwriting/model/`, then sync back to use it automatically on your tablet.
- The recognizer reads English text lines (not diagrams, plots, or charts — keep math/statistics drawings as images). Draw an empty box (`☐`) at the start of a line to turn it into a `TODO` item, or a checked/crossed box (`☑`) for a `DONE` item. Write on separate lines with a little space between them for the best results.

## Spell check

Misspelled words get a wavy underline while you write. Checking runs on this
device with dictionaries built into Grafium, so it works offline and sends
nothing anywhere. It checks spelling only, not grammar.

- Underlines appear in the block you are editing, the one showing its Markdown
  source; rendered blocks are not marked. The word at the caret is left alone
  until you move away from it, so a half-typed word is never flagged.
- **Right-click** an underlined word to see up to five corrections, or put the
  caret in it and press the **Menu** key or **Shift+F10**. Choosing
  one replaces the word and keeps its capital letters. **Add to dictionary**
  keeps the word in your personal dictionary for every graph. **Ignore for now**
  stops underlining it until Grafium restarts. **Escape** closes the menu and
  changes nothing. The rest of the menu is described under **Right-click menu**
  above.
- Code, links, web addresses, `[[page links]]`, `#tags`, page properties, HTML,
  math and other markup are never checked. Neither are acronyms in capitals,
  names with a capital inside such as `camelCase`, words with digits, or words
  that mix alphabets.
- Each word is checked against the selected languages written in its own
  alphabet, and passes if any of them knows it. With English and Spanish
  selected, either spelling passes. With English and Russian selected, Latin
  words are checked as English and Cyrillic words as Russian. A word in an
  alphabet none of the selected languages uses is not checked.
- Adding a word in lower case accepts it in any capitalisation. Adding a
  capitalised word, such as a name, accepts that capitalisation and ALL CAPS,
  but not the lower-case form.

Choose languages, turn spell check off, or review your dictionary in
**Settings > Spell check**; see [[Help - Settings]].

## Deleted attachments and Undo

Deleting text or blocks moves newly unreferenced attachments into persistent
graph-local trash, rather than destroying them. Shared references are checked
conservatively. AI conversations do not own pages or attachments: their quoted
links, citations, and context do not prevent cleanup, and old chat links may
stop opening. Save an excerpt into a note to retain its attachments.
**Undo** restores the deleted references and their files while
the attachment copies remain in trash.
Switching graphs clears Undo/Redo and the editors' local text history, even
when the graphs contain copied pages with the same IDs. Finish an in-progress
block operation before switching graphs.

Open **Settings > Asset Cleanup > Asset trash** to list, restore, or explicitly
permanently delete selected or all trash copies. Restore never overwrites an
existing original. Trash is not automatically purged and still uses disk space.
**Undo cannot recover permanently deleted attachment bytes**: an Undo that
needs a purged attachment fails rather than silently restoring broken
references. Other restoration errors stop Undo so you can resolve the error
and retry. Automatic cleanup failures show an error notification without
discarding the successful edit or its Undo history. Trash is device-local and
never synced. See [[Help - Settings]] for confirmation, backup, and partial
failure guidance.
If Undo reports several attachment versions at the same path, use Asset trash
to compare their batch paths, sizes, and SHA-256 fingerprints. Restore only the
intended copy, then retry Undo. Your explicit version choice is recorded;
the other copies stay in trash rather than being guessed or deleted.

## Sync conflict markers

If two devices changed the same place in a note, sync writes marker lines such
as `<<<<<<< YOURS` and `>>>>>>> THEIRS` into the note on this device. Each marker
is a coloured block of its own. Keep the text you want, then delete the unwanted
text and the marker lines; the note stays out of sync until they are gone. See
[[Help - Sync]].

## Reading notes and selected passages

Open the right panel's **Notes** tab to annotate a page, converted book, or
journal day. Select words or several blocks before writing a new note:
the blank composer automatically attaches that selection and shows its quote.
Whole-block selections made with the mouse or **Shift+Up/Down** attach those
blocks, not the entire page. Only one page or journal day can be annotated at
once. Unsupported selections show an error instead of silently saving a
page-level note.

Once you start writing, the attachment is kept. **Use selection** explicitly
replaces a new draft's quote; **Make page-level note** deliberately removes it.
Check the quote preview, write your Markdown, then **Save note**. With no
selection, a new note applies to the whole current source. Saved notes are
footnotes inside its Markdown file, not just database records. Original-format
ebooks use adjacent JSON-LD instead; see [[Help - Books]].

**Delete note…** is available on each saved note card and in its editor.
**Delete all notes on this page…** is under **More actions** in the Notes
toolbar. Both open a centered confirmation dialog without scrolling the notes
list. A single-note confirmation previews the note being deleted; bulk deletion
shows the note count and page. **Cancel** is focused first; Cancel or **Escape**
returns to the same place without changing anything. Bulk deletion targets only the current
page or journal day, even when **Notes scope** is **All notes**, and includes
legacy separate-file annotations on that source. It does not delete the page,
source prose, ordinary footnotes, or other pages' notes. Unsaved note edits are
kept as new drafts rather than silently discarded. Save them before closing.
Storage guidance and file paths are available under **About reading notes**,
**Storage details**, or a saved note's **Details**, rather than repeated beside
every action. Attachment warnings remain visible.

Deletion checks the reviewed revisions. If a note changed since confirmation,
refresh and review it before retrying instead of overwriting someone else's
edit. Before deleting, Grafium keeps verified recovery copies beside the affected
source files as `.reading-note-<uuid>.deleted`. These copies are not indexed as
notes. If only some files can be changed, the error reports what was deleted and
what still needs attention; it does not claim that everything succeeded.

See [[Writing]] for more examples.
