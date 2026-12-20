# Screenshots to add before (or after) F-Droid inclusion

F-Droid reads screenshots from `phoneScreenshots/` next to this file
(PNG or JPEG, any count; listed in file-name order). Take them from the
Android app using the bundled Welcome graph only, never personal notes:

1. `phoneScreenshots/1-journal.png` - Journal with today's entry and the bottom bar
2. `phoneScreenshots/2-page.png` - A Welcome page with links, a task and a table
3. `phoneScreenshots/3-graph.png` - 2D graph view
4. `phoneScreenshots/4-flashcards.png` - A flashcard review
5. `phoneScreenshots/5-library.png` - Library or the book reader

`icon.png` is exported from `ui/src-tauri/icons/grafium-logo.svg`
(`rsvg-convert -w 512 -h 512`). Optionally add `featureGraphic.png` (1024x500).
Delete this file once the screenshots exist.
