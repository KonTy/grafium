//! AI support for a book: the prompt library, the context sent with a request
//! and the manuscript export. Reads only; every write goes through the editor.

use super::book_project::{last_segment, prop, BookSection, FIELD_KEY, STYLE_KEY, VOICE_KEY};
use super::book_style::{self, clip};
use crate::error::Result;
use crate::graph::Graph;
use serde::Serialize;
use std::collections::HashMap;

const CONTEXT_CHARS: usize = 14_000;
const FOCUS_CHARS: usize = 6_000;
const ENTRY_CHARS: usize = 300;
const MAX_ENTRIES: usize = 40;

#[derive(Debug, Clone, Serialize)]
pub struct BookPrompt {
    pub id: String,
    pub label: String,
    pub group: String,
    pub template: String,
    /// The task needs internet research, not only the book.
    pub web: bool,
    /// Built in, or written by the author on the Prompts page.
    pub custom: bool,
}

struct Builtin {
    id: &'static str,
    label: &'static str,
    group: &'static str,
    /// "any", or a style family: "fiction", "nonfiction", "paper".
    family: &'static str,
    web: bool,
    template: &'static str,
}

const BUILTINS: &[Builtin] = &[
    Builtin { id: "sharpen-premise", label: "Sharpen my premise", group: "Brainstorm", family: "any", web: false,
        template: "Read my Premise. Propose three sharper versions, each in one or two sentences, and say what each makes easier or harder to write. If the Premise is still empty, ask me up to five questions about my idea instead." },
    Builtin { id: "outline-from-premise", label: "Outline from my premise", group: "Brainstorm", family: "any", web: false,
        template: "From my Premise and style, propose an outline of the main parts with one line each, and say which part is hardest to get right." },
    Builtin { id: "ideas", label: "Ideas for this section", group: "Brainstorm", family: "any", web: false,
        template: "Give me five distinct ideas for developing \"{{section}}\". Build on what is already written and keep them consistent with the book." },
    Builtin { id: "finish-plot", label: "How do I finish the plot?", group: "Brainstorm", family: "fiction", web: false,
        template: "Using the plot, arcs and characters, propose three ways to bring the story to its ending. For each, say what it resolves and what it costs." },
    Builtin { id: "next-scene", label: "What happens next?", group: "Brainstorm", family: "fiction", web: false,
        template: "After \"{{section}}\", suggest the next three scenes. Each must follow from established events and move at least one arc." },
    Builtin { id: "character-voice", label: "Check a character's voice", group: "Check", family: "fiction", web: false,
        template: "Read \"{{section}}\". Does each character speak and act in line with their Codex entry? List any lines that feel out of character, with a fix." },
    Builtin { id: "continuity", label: "Continuity check", group: "Check", family: "any", web: false,
        template: "Compare \"{{section}}\" with the Codex, Plot and Arcs. List contradictions in facts, timeline, names or motivations. Quote the conflicting passages. If there are none, say so." },
    Builtin { id: "arc-check", label: "Are my arcs progressing?", group: "Check", family: "fiction", web: false,
        template: "For each arc, say where it stands, what the latest chapter did for it, and which arcs have stalled." },
    Builtin { id: "summarise", label: "Summarise this chapter", group: "Write", family: "any", web: false,
        template: "Summarise \"{{section}}\" in five sentences, then list the facts a later chapter must stay consistent with." },
    Builtin { id: "tighten", label: "Tighten the prose", group: "Write", family: "any", web: false,
        template: "Suggest edits to make \"{{section}}\" tighter and clearer. Keep the author's voice. Show before and after for each change." },
    Builtin { id: "argument", label: "Strengthen the argument", group: "Write", family: "nonfiction", web: false,
        template: "Identify the central claim of \"{{section}}\", the weakest step in its reasoning, and what evidence or example would fix it." },
    Builtin { id: "abstract", label: "Draft an abstract", group: "Write", family: "paper", web: false,
        template: "Write a structured abstract from the Introduction, Methods, Results and Discussion written so far. Use only what the text states." },
    Builtin { id: "methods-gaps", label: "Find gaps in the methods", group: "Check", family: "paper", web: false,
        template: "Read the Methods. List details a reader would need to reproduce the work that are missing or ambiguous, and any confounds the Discussion should address." },
    Builtin { id: "literature", label: "Find the key papers on {{topic}}", group: "Research", family: "paper", web: true,
        template: "Search the web, including PubMed and NIH sources, for the most relevant recent papers on {{topic}}. Return a reading list: authors, year, title, journal and a link, with one line on why each matters. List only papers you actually found. Do not invent or complete citations from memory." },
    Builtin { id: "counter-evidence", label: "Find evidence against my claim", group: "Research", family: "paper", web: true,
        template: "Search for published studies that contradict or complicate the main claim of \"{{section}}\". Report only sources you actually found, with links." },
    Builtin { id: "fact-check", label: "Fact-check this section", group: "Research", family: "any", web: true,
        template: "Fact-check the verifiable claims in \"{{section}}\" against reliable sources. For each, say supported, disputed or unverified, with a link." },
    Builtin { id: "background", label: "Research background on {{topic}}", group: "Research", family: "fiction", web: true,
        template: "Research {{topic}} so the story can portray it accurately. Give the details a writer needs, the common mistakes to avoid, and your sources." },
];

/// Built-in prompts for the book's style, then the author's own.
pub fn builtin_prompts(family: &str) -> Vec<BookPrompt> {
    BUILTINS
        .iter()
        .filter(|p| p.family == "any" || p.family == family)
        .map(|p| BookPrompt {
            id: p.id.into(),
            label: p.label.into(),
            group: p.group.into(),
            template: p.template.into(),
            web: p.web,
            custom: false,
        })
        .collect()
}

/// A prompt written on the Prompts page as `Label => template`.
pub fn parse_custom_prompt(index: usize, line: &str) -> Option<BookPrompt> {
    let (label, template) = line.split_once("=>")?;
    let (label, template) = (label.trim(), template.trim());
    if label.is_empty() || template.is_empty() {
        return None;
    }
    let lower = template.to_lowercase();
    Some(BookPrompt {
        id: format!("custom-{index}"),
        label: label.into(),
        group: "Mine".into(),
        web: lower.contains("search the web") || lower.contains("internet"),
        template: template.into(),
        custom: true,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct BookAiContext {
    pub system: String,
    pub context: String,
}

impl Graph {
    pub fn book_prompts(&self, book_id: &str) -> Result<Vec<BookPrompt>> {
        let detail = self.book_project_open(book_id)?;
        let family = book_style::style(&detail.summary.style).map_or("nonfiction", |s| s.family);
        let mut prompts = builtin_prompts(family);
        for (index, block) in self.db.list_blocks_for_page(&detail.prompts_id)?.iter().enumerate() {
            prompts.extend(parse_custom_prompt(index, &block.content));
        }
        Ok(prompts)
    }

    /// Everything the model should know about the book, bounded so a long book
    /// costs the same as a short one: names and excerpts, not the whole text.
    pub fn book_ai_context(&self, book_id: &str, focus_title: Option<&str>) -> Result<BookAiContext> {
        let book = self.book_page(book_id)?;
        let system = book_style::compose_system(
            prop(&book, STYLE_KEY).unwrap_or("general"),
            prop(&book, FIELD_KEY).unwrap_or(""),
            prop(&book, VOICE_KEY).unwrap_or(""),
        );
        let mut out = format!("Book: {}\n", last_segment(&book.title));
        for (section, heading, per_page, limit) in [
            (BookSection::Premise, "Premise", 1_200, 1),
            (BookSection::Plot, "Plot", 1_200, 6),
            (BookSection::Arcs, "Arcs", ENTRY_CHARS, MAX_ENTRIES),
            (BookSection::Codex, "Codex", ENTRY_CHARS, MAX_ENTRIES),
        ] {
            let pages = self.book_section_pages(book_id, section)?;
            if pages.is_empty() {
                continue;
            }
            out.push_str(&format!("\n## {heading}\n"));
            for page in pages.iter().take(limit) {
                let text = self.page_text(&page.id, per_page)?;
                out.push_str(&format!("### {}\n{}\n", page.name, text));
            }
        }
        let detail = self.book_project_open(book_id)?;
        let chapters: Vec<String> = self
            .book_toc(&detail.manuscript_id)?
            .into_iter()
            .map(|(depth, title)| format!("{}- {}", "  ".repeat(depth), last_segment(&title)))
            .collect();
        if !chapters.is_empty() {
            out.push_str(&format!("\n## Chapters in order\n{}\n", chapters.join("\n")));
        }
        if let Some(page) = focus_title.and_then(|t| self.db.find_page_by_title(t).ok().flatten()) {
            out.push_str(&format!(
                "\n## Current section: {}\n{}\n",
                last_segment(&page.title),
                self.page_text(&page.id, FOCUS_CHARS)?
            ));
        }
        Ok(BookAiContext { system, context: clip(&out, CONTEXT_CHARS) })
    }

    /// Manuscript entries as (depth, title) in reading order.
    fn book_toc(&self, manuscript_id: &str) -> Result<Vec<(usize, String)>> {
        let blocks = self.db.list_blocks_for_page(manuscript_id)?;
        let mut children: HashMap<Option<&str>, Vec<&crate::models::Block>> = HashMap::new();
        for block in &blocks {
            children.entry(block.parent_id.as_deref()).or_default().push(block);
        }
        for list in children.values_mut() {
            list.sort_by_key(|b| b.order_index);
        }
        let mut out = Vec::new();
        let mut stack: Vec<(usize, &crate::models::Block)> =
            children.get(&None).into_iter().flatten().rev().map(|b| (0, *b)).collect();
        while let Some((depth, block)) = stack.pop() {
            if let Some(title) = link_target(&block.content) {
                out.push((depth, title));
            }
            if let Some(kids) = children.get(&Some(block.id.as_str())) {
                stack.extend(kids.iter().rev().map(|b| (depth + 1, *b)));
            }
        }
        Ok(out)
    }

    /// The whole manuscript as one Markdown document, in table-of-contents order.
    pub fn book_export_markdown(&self, book_id: &str) -> Result<String> {
        let book = self.book_page(book_id)?;
        let detail = self.book_project_open(book_id)?;
        let mut out = format!("# {}\n", last_segment(&book.title));
        for (depth, title) in self.book_toc(&detail.manuscript_id)? {
            let Ok(page) = self.db.get_page_by_title(&title) else { continue };
            let level = "#".repeat((depth + 2).min(6));
            out.push_str(&format!("\n{level} {}\n\n", last_segment(&title)));
            let text = self.page_text(&page.id, usize::MAX)?;
            out.push_str(text.trim());
            out.push('\n');
        }
        Ok(out)
    }

    /// The manuscript as an EPUB, chapters in table-of-contents order.
    pub fn book_export_epub(&self, book_id: &str) -> Result<Vec<u8>> {
        let book = self.book_page(book_id)?;
        let detail = self.book_project_open(book_id)?;
        let mut chapters = Vec::new();
        for (_, title) in self.book_toc(&detail.manuscript_id)? {
            let Ok(page) = self.db.get_page_by_title(&title) else { continue };
            let markdown = self.page_text(&page.id, usize::MAX)?;
            chapters.push(super::book_epub::EpubChapter { title: last_segment(&title).to_string(), markdown });
        }
        super::book_epub::build_epub(last_segment(&book.title), book_id, &chapters)
    }
}

fn link_target(content: &str) -> Option<String> {
    let inner = content.trim().strip_prefix("[[")?.split("]]").next()?;
    Some(inner.split('|').next()?.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::book_project::BookSection;

    #[test]
    fn prompts_follow_the_style_family_and_include_custom_ones() {
        let paper = builtin_prompts("paper");
        assert!(paper.iter().any(|p| p.id == "literature" && p.web));
        assert!(!paper.iter().any(|p| p.id == "finish-plot"));
        assert!(builtin_prompts("fiction").iter().any(|p| p.id == "finish-plot"));
        let custom = parse_custom_prompt(2, "Villain monologue => Write one for {{section}}").unwrap();
        assert_eq!((custom.group.as_str(), custom.custom), ("Mine", true));
        assert!(parse_custom_prompt(0, "no arrow here").is_none());
    }

    #[test]
    fn context_and_export_follow_the_table_of_contents() {
        let directory = tempfile::tempdir().unwrap();
        let graph = Graph::open(directory.path()).unwrap();
        let book = graph.book_project_create("Saga", None, Some("thriller"), None).unwrap();
        let id = &book.summary.id;
        let one = graph.book_entry_create(id, BookSection::Manuscript, None, "Ch 1", None).unwrap();
        graph.book_entry_create(id, BookSection::Manuscript, None, "Ch 2", None).unwrap();
        graph
            .book_entry_create(id, BookSection::Codex, Some(crate::knowledge::book_project::CodexKind::Character), "Mara", None)
            .unwrap();
        let block = graph.db.list_blocks_for_page(&one.id).unwrap().remove(0);
        graph.update_block(&block.id, "Mara opens the door.", None).unwrap();

        let context = graph.book_ai_context(id, Some(&one.title)).unwrap();
        assert!(context.system.contains("thriller"));
        assert!(context.context.contains("Mara"));
        assert!(context.context.contains("Mara opens the door."));
        assert!(context.context.contains("- Ch 1"));

        let markdown = graph.book_export_markdown(id).unwrap();
        assert!(markdown.starts_with("# Saga"));
        assert!(markdown.find("## Ch 1").unwrap() < markdown.find("## Ch 2").unwrap());
        assert!(markdown.contains("Mara opens the door."));
    }
}
