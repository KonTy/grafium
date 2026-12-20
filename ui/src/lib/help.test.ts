import { describe, expect, it } from "vitest";
import { helpPageTitle, isHelpContext, loadHelpPage, type HelpContext } from "./help";
import { vi } from "vitest";
import chatHelp from "../../src-tauri/resources/welcome/pages/Help - Chat.md?raw";
import tasksHelp from "../../src-tauri/resources/welcome/pages/Help - Tasks.md?raw";
import workflowCard from "../components/AssistantWorkflowCard.svelte?raw";
import aiHelp from "../../src-tauri/resources/welcome/pages/AI Setup And Privacy.md?raw";
import searchHelp from "../../src-tauri/resources/welcome/pages/Help - Search.md?raw";
import booksHelp from "../../src-tauri/resources/welcome/pages/Help - Books.md?raw";
import readerHelp from "../../src-tauri/resources/welcome/pages/Help - Private Reader.md?raw";
import studiesHelp from "../../src-tauri/resources/welcome/pages/Help - Studies.md?raw";
import libraryHelp from "../../src-tauri/resources/welcome/pages/Help - Library.md?raw";
import sidebarSource from "../components/Sidebar.svelte?raw";
import editorHelp from "../../src-tauri/resources/welcome/pages/Help - Editor.md?raw";
import readingNotesPanel from "../components/ReadingNotesPanel.svelte?raw";
import settingsHelp from "../../src-tauri/resources/welcome/pages/Help - Settings.md?raw";
import syncHelp from "../../src-tauri/resources/welcome/pages/Help - Sync.md?raw";
import syncPrivacyHelp from "../../src-tauri/resources/welcome/pages/Sync And Privacy.md?raw";
import syncResolution from "../components/SyncConflictResolution.svelte?raw";
import helpIndex from "../../src-tauri/resources/welcome/pages/Grafium Help.md?raw";
import analysisPanelSource from "../components/AnalysisPanel.svelte?raw";
import analysisHelp from "../../src-tauri/resources/welcome/pages/Help - AI Analysis.md?raw";
import printingHelp from "../../src-tauri/resources/welcome/pages/Help - Printing.md?raw";
import printDialogSource from "../components/PrintDialog.svelte?raw";
import importDialog from "../components/BookImportDialog.svelte?raw";
import appSource from "../App.svelte?raw";
import workspaceSource from "../components/BookWorkspace.svelte?raw";
import recoverySource from "../components/RuntimeRecovery.svelte?raw";
import searchSource from "../components/GlobalSearchDialog.svelte?raw";
import journalGuideHelp from "../../src-tauri/resources/welcome/pages/Help - Journal Guide.md?raw";
import journalHelp from "../../src-tauri/resources/welcome/pages/Help - Journal.md?raw";
import settingsSource from "../components/Settings.svelte?raw";
import spellMenuSource from "./spellcheckMenu.ts?raw";
import blockMenuSource from "./blockMenu.ts?raw";
import editActionsSource from "./editActions.ts?raw";
import contextMenuViewSource from "../components/ContextMenuView.svelte?raw";
import journalMenuSource from "../components/JournalView.svelte?raw";
import guideHelp from "../../src-tauri/resources/welcome/pages/Help - Grafium Guide.md?raw";
import spellSettingsSource from "../components/SpellcheckSettings.svelte?raw";
import { SUGGESTION_LIMIT } from "./spellcheck";
import iqHelp from "../../src-tauri/resources/welcome/pages/Help - IQ Assessments.md?raw";
import gamesHelp from "../../src-tauri/resources/welcome/pages/Help - Games.md?raw";

const api = vi.hoisted(() => ({ invoke: vi.fn().mockResolvedValue("AI help") }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: api.invoke }));

/** Prose is hard-wrapped in the help pages; compare it as one line. */
const flatText = (text: string) => text.replace(/\s+/g, " ");

function rightClickMenuSection(): string {
  return flatText(editorHelp.split("\n## Right-click menu")[1]?.split("\n## ")[0] ?? "");
}

describe("contextual help", () => {
  it("routes Games, history and saved views to its bundled rules and research", async () => {
    expect(helpPageTitle("games")).toBe("Help - Games");
    expect(isHelpContext("games")).toBe(true);
    for (const phrase of ['target === "__games__"', 'saved.kind === "games"', 'entry.kind === "games"', 'games: "games"']) {
      expect(appSource).toContain(phrase);
    }
    expect(helpIndex).toContain("[[Help - Games]]");
    for (const phrase of ["Number Rush", "Block Bloom", "Dual N-back", "Memory Trail", "Pattern Lab", "balanced accuracy", "games.json", "gameRegistry.ts", "not IQ", "PMC4968033"]) {
      expect(gamesHelp).toContain(phrase);
    }
    await loadHelpPage("games");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "games" });
  });
  it("routes IQ assessments to the norm conditions and scoring limitations", async () => {
    expect(helpPageTitle("iq")).toBe("Help - IQ Assessments");
    expect(isHelpContext("iq")).toBe(true);
    expect(helpIndex).toContain("[[Help - IQ Assessments]]");
    expect(appSource).toContain('document.querySelector(\'[data-help-context="iq"]\')');
    for (const phrase of ["IQ = 100 + 15z", "Pack-supplied norms are unverified",
      "grafium-iq.json", "Prior practice", "spaced-repetition", "zScores"]) {
      expect(iqHelp).toContain(phrase);
    }
    await loadHelpPage("iq");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "iq" });
  });
  it("routes empty-number exit and previous-end Backspace guidance through editor F1", async () => {
    for (const phrase of ["A number alone", "`2)`", "`2.1. `", "end of the previous visible",
      "previous empty rows", "without merging or discarding", "last empty block"]) {
      expect(editorHelp).toContain(phrase);
    }
    expect(helpPageTitle("editor")).toBe("Help - Editor");
    expect(helpIndex).toContain("[[Help - Editor]]");
    await loadHelpPage("editor");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "editor" });
  });
  it("routes nested numbering and its exit rules through editor F1", async () => {
    expect(helpPageTitle("editor")).toBe("Help - Editor");
    for (const phrase of ["**Tab** moves only that item", "`2.1. `", "`2.2. `", "`2.2.1. `",
      "**Shift+Tab**", "ordinary decimal text", "Explicit selections", "empty\n  numbered item"]) {
      expect(editorHelp).toContain(phrase);
    }
    await loadHelpPage("editor");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "editor" });
  });
  it("documents literal fenced paste in the existing editor F1 context", async () => {
    expect(helpPageTitle("editor")).toBe("Help - Editor");
    expect(helpIndex).toContain("[[Help - Editor]]");
    for (const phrase of ["fenced code block", "blank lines", "trailing spaces", "complete fenced snippet", "Outside code"]) {
      expect(editorHelp).toContain(phrase);
    }
    await loadHelpPage("editor");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "editor" });
  });
  it("explains the compact composer, status menu and cancellable send control", () => {
    for (const phrase of ["Up arrow / Send", "Stop", "Notes context", "Actions", "Model & index status icon", "Try faster mode", "Saving an already approved change"]) {
      expect(chatHelp).toContain(phrase);
    }
  });
  it("documents streamed answers and the Graph default context", () => {
    for (const phrase of ["Answers appear as they are written", "built-in local", "Main Chat starts with\n  **Graph**", "**No notes**"]) {
      expect(chatHelp).toContain(phrase);
    }
    expect(chatHelp).not.toContain("My graph");
  });
  it("documents docked, resizable conversation history in Chat help", () => {
    expect(helpPageTitle("chat")).toBe("Help - Chat");
    for (const phrase of ["docked immediately", "Resize conversations", "Double-click", "Alt+W", "overlay drawer"]) {
      expect(chatHelp).toContain(phrase);
    }
  });
  it("explains reviewed ASK actions in the existing Chat and Tasks contexts", () => {
    expect(workflowCard).toContain('data-help-context="chat"');
    expect(helpPageTitle("chat")).toBe("Help - Chat");
    for (const phrase of ["Group open tasks", "Find related topics", "Clean up draft", "Stop analysis", "Apply", "Private Library"]) {
      expect(chatHelp).toContain(phrase);
    }
    expect(tasksHelp).toContain("does not duplicate TODOs");
    expect(tasksHelp).toContain("[[Help - Chat]]");
    expect(chatHelp).toContain("not copied");
  });
  it("names the two activity heatmaps by title and colour in the Tasks context", () => {
    expect(helpPageTitle("tasks")).toBe("Help - Tasks");
    for (const phrase of ["**Task completions** (green)", "**Note edits** (blue)", "title and key stay in view"]) {
      expect(tasksHelp).toContain(phrase);
    }
  });
  it("documents the quiet reader's controls, fullscreen, theme and real text sizing", () => {
    for (const page of [readerHelp, booksHelp]) {
      expect(page).toContain("F8");
      expect(page).toContain("F11");
      expect(page).toContain("Escape");
      expect(page).toContain("Swipe");
      expect(page).toContain("Page Up / Page Down");
      expect(page).toContain("Continuous scroll");
      expect(page).toContain("Alt+W");
      expect(page).toContain("Bionic");
    }
    expect(readerHelp).toContain("actual letters");
    expect(readerHelp).toMatch(/original\s+colors/);
    expect(booksHelp).toContain("DjVu is not an original-reader");
    expect(readerHelp).toContain("offset within a spoken passage");
  });
  it("routes the My books workspace to its own help page", () => {
    expect(helpPageTitle("writing")).toBe("Help - Writing Books");
    expect(isHelpContext("writing")).toBe(true);
    expect(appSource).toContain('data-help-context="writing"');
    expect(helpIndex).toContain("[[Help - Writing Books]]");
    expect(helpPageTitle("writing-brainstorm")).toBe("Writing books: Brainstorm");
    expect(isHelpContext("writing-codex")).toBe(true);
    expect(helpPageTitle("writing-map")).toBe("Writing books: Story map");
    expect(helpPageTitle("writing-premise")).toBe("Writing books: Premise");
    expect(workspaceSource).toContain("data-help-context={`writing-${tab}`}");
  });
  it("routes Library independently and explains reference-only study plans", async () => {
    expect(helpPageTitle("library")).toBe("Help - Library");
    expect(isHelpContext("library")).toBe(true);
    expect(appSource).toContain('target === "__library__"');
    expect(appSource).toContain('saved.kind === "library"');
    expect(appSource).toContain('library: "library"');
    expect(sidebarSource).toContain('onNavigate("__library__")');
    expect(helpIndex).toContain("[[Help - Library]]");
    expect(libraryHelp).toContain("stable Library item and bookmark IDs");
    expect(libraryHelp).toContain("not another copy");
    await loadHelpPage("library");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "library" });
  });
  it("routes private reading to its privacy and hardware guidance", async () => {
    expect(helpPageTitle("reader")).toBe("Help - Private Reader");
    expect(isHelpContext("reader")).toBe(true);
    expect(helpIndex).toContain("[[Help - Private Reader]]");
    expect(readerHelp).toContain("not copied into your graph");
    expect(readerHelp).toContain("[[Book title]]");
    expect(readerHelp).toContain("unverified");
    expect(readerHelp).toContain("screen-content");
    expect(studiesHelp).toContain("[[Help - Private Reader]]");
    expect(booksHelp).toContain("[[Help - Private Reader]]");
    await loadHelpPage("reader");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "reader" });
  });
  it("routes Studies navigation and F1 to current resume and timing guidance", async () => {
    expect(helpPageTitle("studies")).toBe("Help - Studies");
    expect(isHelpContext("studies")).toBe(true);
    expect(appSource).toContain('studies: "studies"');
    expect(appSource).toContain('target === "__studies__"');
    expect(appSource).toContain('saved.kind === "studies"');
    expect(sidebarSource).toContain('onNavigate("__studies__")');
    expect(helpIndex).toContain("[[Help - Studies]]");
    expect(studiesHelp).toContain("90 seconds");
    expect(studiesHelp).toContain("manual checkpoint");
    expect(studiesHelp).toContain("embedding restrictions");
    expect(studiesHelp).toContain("**Search or paste a link**");
    expect(studiesHelp).toContain("Selecting a result does not save anything");
    expect(studiesHelp).toContain("**Edit details**");
    expect(studiesHelp).toContain("current topic filter");
    expect(studiesHelp).toContain("never replace a title");
    expect(studiesHelp).toContain("**+ Add a new topic...**");
    expect(studiesHelp).toContain("Pasting a link contacts YouTube");
    expect(studiesHelp).toContain("private/local network addresses");
    await loadHelpPage("studies");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "studies" });
  });
  it("routes reading-note controls to current selection and deletion guidance", async () => {
    expect(readingNotesPanel).toContain('data-help-context="editor"');
    expect(appSource).toContain('closest("[data-help-context]")');
    expect(editorHelp).toContain("blank composer automatically attaches");
    expect(editorHelp).toContain("**Delete note…**");
    expect(editorHelp).toContain("**Delete all notes on this page…**");
    expect(editorHelp).toContain("**More actions**");
    expect(editorHelp).toContain("centered confirmation dialog");
    expect(editorHelp).toContain("**Cancel** is focused first");
    expect(editorHelp).toContain("even when **Notes scope** is **All notes**");
    await loadHelpPage("editor");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "editor" });
  });
  it("explains that explicit reindex rebuilds copied books without wiping user state", () => {
    expect(booksHelp).toContain("extracts book text again");
    expect(booksHelp).toContain("external file you originally imported is no longer required");
    expect(booksHelp).toContain("flashcard review progress");
    expect(settingsHelp).toContain("all imported originals");
    expect(settingsHelp).toContain("Removed sources are cleaned from the index, not recreated.");
  });

  it("documents private Library indexing and Chat context", () => {
    expect(libraryHelp).toContain("Inside your Library");
    expect(libraryHelp).toContain("app data, not in");
    expect(libraryHelp).toContain("Whisper when **Transcribe audio and video** is enabled");
    expect(chatHelp).toContain("**Library** searches your private Library index");
    expect(aiHelp).toContain("Library excerpts are sent only to a chat model running on this computer");
    expect(chatHelp).toContain("available only with a chat model running on this computer");
    expect(settingsHelp).toContain("Library search index");
  });
  it("explains explicit revision-checked sync choices, including deletion and binary files", () => {
    expect(syncResolution).toContain('data-help-context="sync"');
    expect(syncHelp).toContain("**Confirm choice**");
    expect(syncHelp).toContain("**deleted**");
    expect(syncHelp).toContain("sync-recovery/");
    expect(syncHelp).toContain("strong server ETag");
    expect(syncHelp).not.toContain("into the version you want, and save.");
  });
  it("explains the marker lines sync writes into a note edited on two devices", () => {
    expect(syncHelp).toContain("## Notes edited on two devices");
    expect(syncHelp).toContain("<<<<<<< YOURS (merge ········)");
    expect(syncHelp).toContain(">>>>>>> THEIRS (merge ········)");
    expect(syncHelp).toContain("**notes need merging; open Conflicts**");
    expect(syncHelp).toContain("Markers never travel.");
    expect(syncHelp).toContain("again to upload the finished note.");
    expect(editorHelp).toContain("## Sync conflict markers");
    expect(editorHelp).toContain("[[Help - Sync]]");
    expect(syncPrivacyHelp).toContain("marker lines into the note on this device only");
  });
  it("explains how long sync recovery copies are kept and what protects them", () => {
    const flat = (text: string) => text.replace(/\s+/g, " ");
    const help = flat(syncHelp);
    expect(syncHelp).toContain("## Recovery copies are cleaned up");
    expect(help).toContain("A copy is kept for **30 days**");
    expect(help).toContain("about **256 MB**");
    expect(help).toContain("**never removed while its note still has an open conflict or marker lines**");
    expect(help).toContain("Resolving a note starts a new 30 days");
    expect(help).toContain("Removing a sync target forgets its sync records right away.");
    expect(help).toContain("Your notes, assets and books are never touched.");
    expect(flat(syncPrivacyHelp)).toContain("removed after 30 days");
    expect(flat(syncPrivacyHelp)).toContain("never while their note is unresolved");
  });
  it("routes original books and the import chooser to source-preservation guidance", async () => {
    expect(isHelpContext("books")).toBe(true);
    expect(helpPageTitle("books")).toBe("Help - Books");
    expect(appSource).toContain('isOriginalBookPage(currentPage) || isBookAnnotationPage(currentPage)');
    expect(appSource).toContain('name="book annotation editor"');
    expect(importDialog).toContain('data-help-context="books"');
    expect(helpIndex).toContain("[[Help - Books]]");
    expect(booksHelp).toContain("Unchecked (default)");
    expect(booksHelp).toContain("Convert to editable Markdown");
    expect(booksHelp).toContain("`1.jsonld`");
    expect(booksHelp).toContain("Resolve with merged note");
    expect(booksHelp).toContain("deletion versus an");
    expect(booksHelp).toContain("source stays unchanged");
    expect(booksHelp).toContain("rebuildable index");
    expect(booksHelp).toContain("Reimporting a valid pair combines revision");
    expect(booksHelp).toContain("Malformed or mismatched companions reject the import");
    await loadHelpPage("books");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "books" });
  });
  it("routes the single graph-search dialog to its current F1 guidance", () => {
    expect(searchSource).toContain('data-help-context="search"');
    expect(helpPageTitle("search")).toBe("Help - Search");
    expect(searchHelp).toContain("**Search your graph**");
    expect(searchHelp).toContain("same dialog");
    expect(searchHelp).not.toContain("Use sidebar search");
  });

  it("routes F1 in recovery controls to current bundled AI guidance", async () => {
    expect(helpPageTitle("ai")).toBe("AI Setup And Privacy");
    expect(isHelpContext("ai")).toBe(true);
    expect(isHelpContext("constructor")).toBe(false);
    expect(recoverySource).toContain('data-help-context="ai"');
    expect(appSource).toContain('closest("[data-help-context]")');
    await loadHelpPage("ai");
    expect(api.invoke).toHaveBeenCalledWith("help_get_page", { context: "ai" });
  });
  it("links Chat's runtime warnings to GPU fallback and shutdown guidance", () => {
    expect(helpPageTitle("chat")).toBe("Help - Chat");
    expect(chatHelp).toContain("[[AI Setup And Privacy]]");
    expect(chatHelp).toContain("GPU");
    expect(aiHelp).toContain("queued and active");
    expect(aiHelp).toContain("not GPU driver or");
    expect(aiHelp).toContain("uses CPU");
    expect(aiHelp).toContain("No approval is needed");
    expect(aiHelp).toContain("across restarts");
    expect(chatHelp).toContain("Change model");
    expect(chatHelp).not.toContain("GPU safety or approval");
  });
  it("documents the analysis tab, its limits and watermark honesty", () => {
    for (const phrase of ["Ctrl+Shift+B", "Selected text", "Procedural", "Procedural + AI", "cannot be detected", "not proof"]) {
      expect(analysisHelp).toContain(phrase);
    }
    expect(helpIndex).toContain("[[Help - AI Analysis]]");
    expect(analysisPanelSource).toContain('data-help-context="analysis"');
  });
  it("documents printing, including what is printed and the white-paper rule", () => {
    for (const phrase of [
      "Ctrl+P",
      "One chapter",
      "selected blocks",
      "Save as PDF",
      "Black and white",
      "white with dark text",
      "Folded sections",
    ]) {
      expect(printingHelp).toContain(phrase);
    }
  });
  it("reaches the printing help page from the index and from F1 in the print dialog", () => {
    expect(helpIndex).toContain("[[Help - Printing]]");
    expect(helpIndex).toContain("| Print | `Ctrl+P` / `Cmd+P` |");
    expect(printDialogSource).toContain('data-help-context="printing"');
  });
  it("explains the spelling menu with the labels the menu really shows", () => {
    const labels = ["Add to dictionary", "Ignore for now"];
    for (const label of labels) {
      expect(spellMenuSource).toContain(label);
      expect(editorHelp).toContain(`**${label}**`);
    }
    // The help says "up to five corrections".
    expect(SUGGESTION_LIMIT).toBe(5);
    for (const phrase of ["## Spell check", "works offline", "up to five corrections", "not grammar",
      "**Settings > Spell check**", "`[[page links]]`", "ALL CAPS", "alphabet"]) {
      expect(editorHelp).toContain(phrase);
    }
    expect(helpIndex).toContain("[[Help - Editor]] - blocks, links, tags, and offline spell check");
  });
  it("describes the Spell check section with the labels Settings really shows", () => {
    for (const label of ["Underline misspelled words while writing", "Languages", "My dictionary", "Try again"]) {
      expect(spellSettingsSource).toContain(label);
      expect(settingsHelp).toContain(`**${label}**`);
    }
    for (const phrase of ["## Spell check", "English (US)", "English (UK)", "Spanish", "French", "Russian",
      "Hindi", "Arabic", "community-made", "personal-dictionary.txt", "not synced between", "about 3 MB",
      "about 45 MB"]) {
      expect(settingsHelp).toContain(phrase);
    }
    expect(helpIndex).toContain("spell check languages and dictionary");
  });
  it("opens the Settings help from F1 inside the Spell check section", () => {
    const section = settingsSource.match(
      /<details[^>]*data-settings-section="spellcheck"[^>]*>[\s\S]*?<\/details>/,
    )?.[0];
    expect(section).toBeDefined();
    expect(section).toContain('data-help-context="settings"');
    expect(section).toContain("<SpellcheckSettings />");
    expect(section).toContain(">Spell check</span>");
    expect(isHelpContext("settings")).toBe(true);
    expect(helpPageTitle("settings")).toBe("Help - Settings");
  });
  it("points Journal F1 at the spelling help", () => {
    for (const page of [journalGuideHelp, journalHelp]) {
      expect(page).toContain("Misspelled words are underlined");
      expect(page).toContain("[[Help - Editor]]");
      expect(page).toContain("Settings > Spell");
    }
  });
  it("explains the one right-click menu with the labels it really shows", () => {
    const section = rightClickMenuSection();
    expect(section).not.toBe("");
    for (const label of ["Turn bullet into TODO", "Turn task into bullet", "Copy block", "Clear selection",
      "Make link", "Rename page", "Delete page"]) {
      expect(blockMenuSource).toContain(`"${label}"`);
      expect(section).toContain(`**${label}**`);
    }
    for (const label of ["Cut", "Copy", "Paste", "Select all"]) {
      expect(editActionsSource).toContain(`label: "${label}"`);
      expect(section).toContain(`**${label}**`);
    }
    for (const label of ["Add to dictionary", "Ignore for now"]) {
      expect(spellMenuSource).toContain(label);
      expect(section).toContain(`**${label}**`);
    }
    expect(section).toContain("one right-click menu");
    expect(section).toContain("A block you are typing in offers these same actions");
    expect(section).toContain("**Menu** key or **Shift+F10**");
    expect(helpIndex).toContain("[[Help - Editor]] - blocks, links, tags, and offline spell check");
  });
  it("documents the keys the right-click menu really handles", () => {
    // The menu closes on Tab itself and hands the arrow, Home, End and Escape keys to menuKeyboard.
    expect(contextMenuViewSource).toContain('event.key === "Tab"');
    expect(contextMenuViewSource).toContain("handleMenuKeydown");
    const section = rightClickMenuSection();
    for (const phrase of ["**Up** and **Down**", "**Home** and **End**", "**Enter** chooses", "**Escape** closes",
      "**Tab** also closes"]) {
      expect(section).toContain(phrase);
    }
    const guide = flatText(guideHelp);
    expect(guide).toContain("the right-click menu");
    expect(guide).toContain("`Menu` key or `Shift+F10`");
    // The menu used to listen only for Escape; the guide must not say so any more.
    expect(guide).not.toContain("only listens for");
  });
  it("lists Import from Media in the journal help only because the journal menu has it", () => {
    expect(journalMenuSource).toContain('label: "Import from Media..."');
    expect(flatText(journalHelp)).toContain("**Import from Media...**");
    expect(journalMenuSource).toContain('label: "Delete page"');
    expect(flatText(journalHelp)).toContain("**Delete page**");
  });
  it("maps every supported context to a seeded help page", () => {
    const contexts: HelpContext[] = [
      "general",
      "editor",
      "journal",
      "graph",
      "flashcards",
      "tasks",
      "studies",
      "chat",
      "settings",
      "ai",
      "sync",
      "search",
      "books",
      "reader",
      "library",
      "printing",
      "analysis",
    ];

    for (const context of contexts) {
      expect(helpPageTitle(context)).toMatch(/^Grafium Help$|^Help - |^AI Setup And Privacy$/);
    }
  });
});
