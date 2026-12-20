import { invoke } from "@tauri-apps/api/core";

export interface BookProgress {
  premise: boolean;
  outline: boolean;
  characters: number;
  arcs: number;
  chapters: number;
  words: number;
}

export const bookProgress = (bookId: string) => invoke<BookProgress>("book_progress", { bookId });

export type Family = "fiction" | "nonfiction" | "paper";
export type StageTab = "premise" | "plot" | "codex" | "manuscript" | "brainstorm";

export interface Stage {
  id: string;
  label: string;
  tab: StageTab;
  done: boolean;
}

/** Words that count a book as "being written" rather than just planned. */
export const WRITING_WORDS = 300;

/** The path a writer follows, in order. Tabs stay free to open; this only says what comes next. */
export function stagesFor(p: BookProgress, family: Family): Stage[] {
  return [
    { id: "premise", label: family === "paper" ? "Question" : "Premise", tab: "premise", done: p.premise },
    { id: "outline", label: "Outline", tab: "plot", done: p.outline },
    { id: "characters", label: family === "fiction" ? "Characters" : "Terms & sources", tab: "codex", done: p.characters > 0 },
    { id: "chapters", label: "Chapters", tab: "manuscript", done: p.chapters > 0 },
    { id: "writing", label: "Writing", tab: "manuscript", done: p.words >= WRITING_WORDS },
    { id: "polish", label: "Polish", tab: "brainstorm", done: false },
  ];
}

/** First stage not yet done; the last stage once everything else is. */
export function nextStage(stages: readonly Stage[]): Stage {
  return stages.find((s) => !s.done) ?? stages[stages.length - 1];
}

const HINTS: Record<string, { all: string; paper?: string }> = {
  premise: {
    all: "Start here. Answer the questions on the Premise page in a few sentences each. A rough answer is enough; you can change it later.",
    paper: "Start here. State your research question, why it matters, and your hypothesis. A rough answer is enough.",
  },
  plot: {
    all: "Turn the premise into an outline. Fill in what happens in each part, one line each. Stuck? Ask Brainstorm to outline from your premise.",
    paper: "Fill in what each section must show. One line each is enough. Stuck? Ask Brainstorm to outline from your question.",
  },
  codex: {
    all: "Add your main characters, places and rules. Start with the two or three people the story cannot do without.",
    paper: "Add the key terms, methods and sources you will rely on, so the AI and you stay consistent.",
  },
  arcs: { all: "Note how each character changes from the first chapter to the last. One line per turning point." },
  manuscript: {
    all: "Add a chapter, then a scene inside it, and open it to write. Write the scene that excites you first; order can come later.",
    paper: "Add a section, then write. Methods and Results are often easiest to start with; leave the Abstract for last.",
  },
  brainstorm: { all: "Ask for ideas, a continuity check, or a read-through at any stage. The AI knows your premise, outline and Codex." },
  map: { all: "See where each character, place or idea appears, who meets whom, and what is missing. Matching is by name, so use each name consistently." },
  notes: { all: "Keep research, links and loose ideas here. Nothing in Notes is part of the book." },
  export: { all: "Check the order in Manuscript, then save as Markdown, PDF or EPUB." },
};

export function tabHint(tab: string, family: Family): string {
  const hint = HINTS[tab];
  return hint ? (family === "paper" && hint.paper) || hint.all : "";
}
