//! Book projects: an authored book as a folder of ordinary pages.
//!
//! A book is not a new storage type. It is a page marked `collection:: book`
//! whose sections live under it as normal pages, so everything already built
//! for pages (markdown files, sync, search, links, the block editor, AI
//! context) applies without a migration:
//!
//! ```text
//! Books/My Novel                      collection:: book  (+ category, status)
//! Books/My Novel/Manuscript           collection:: manuscript   ← the table of contents
//! Books/My Novel/Manuscript/Ch 1      a chapter page
//! Books/My Novel/Codex                collection:: codex
//! Books/My Novel/Codex/Characters/Mara   codex:: character
//! Books/My Novel/Plot                 collection:: plot
//! Books/My Novel/Notes                collection:: notes
//! ```
//!
//! The table of contents is the Manuscript page's own blocks: a top-level block
//! linking a chapter, with scenes nested under it. Reordering, renaming and
//! restructuring therefore use the block editor the user already knows, and
//! chapter order survives a rename because it lives in blocks, not in titles.
//!
//! All property values are flat strings (see `collections.rs`): nested values
//! are erased by the next reindex.

use crate::error::{CoreError, Result};
use crate::graph::Graph;
use crate::models::{BlockType, Page};
use serde::{Deserialize, Serialize};

pub const BOOK_KIND: &str = "book";
pub const BOOKS_ROOT: &str = "Books";
pub const CATEGORY_KEY: &str = "book-category";
pub const STATUS_KEY: &str = "collection-status";
pub const CODEX_KEY: &str = "codex";
pub const STYLE_KEY: &str = "book-style";
pub const FIELD_KEY: &str = "book-field";
pub const VOICE_KEY: &str = "book-voice";
const MAX_NAME_CHARS: usize = 120;
const DEFAULT_CATEGORY: &str = "novel";
const STATUSES: [&str; 4] = ["draft", "revising", "complete", "shelved"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BookSection {
    Premise,
    Manuscript,
    Codex,
    Arcs,
    Plot,
    Notes,
    Prompts,
}

impl BookSection {
    pub const ALL: [BookSection; 7] = [
        Self::Premise,
        Self::Manuscript,
        Self::Codex,
        Self::Arcs,
        Self::Plot,
        Self::Notes,
        Self::Prompts,
    ];

    pub fn folder(self) -> &'static str {
        match self {
            Self::Premise => "Premise",
            Self::Manuscript => "Manuscript",
            Self::Codex => "Codex",
            Self::Arcs => "Arcs",
            Self::Plot => "Plot",
            Self::Notes => "Notes",
            Self::Prompts => "Prompts",
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::Premise => "premise",
            Self::Manuscript => "manuscript",
            Self::Codex => "codex",
            Self::Arcs => "arcs",
            Self::Plot => "plot",
            Self::Notes => "notes",
            Self::Prompts => "prompts",
        }
    }
}

/// What a Codex entry describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodexKind {
    Character,
    Place,
    Item,
    Lore,
    Subplot,
}

impl CodexKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::Place => "place",
            Self::Item => "item",
            Self::Lore => "lore",
            Self::Subplot => "subplot",
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Self::Character => "Characters",
            Self::Place => "Places",
            Self::Item => "Items",
            Self::Lore => "Lore",
            Self::Subplot => "Subplots",
        }
    }

    fn template(self) -> &'static str {
        match self {
            Self::Character => "- Role\n- Appearance\n- Goal\n- Flaw\n- Secrets\n- Arc\n",
            Self::Place => "- Description\n- Who lives or meets here\n- Role in the story\n",
            Self::Item => "- Description\n- Who holds it\n- Why it matters\n",
            Self::Lore => "- The rule or fact\n- Where it is shown\n",
            Self::Subplot => "- Premise\n- Characters involved\n- Setup\n- Payoff\n",
        }
    }
}

/// A page to create, produced by [`scaffold`] so the layout is testable
/// without a graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaffoldPage {
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BookSummary {
    pub id: String,
    pub title: String,
    pub name: String,
    pub category: String,
    pub status: String,
    pub style: String,
    pub field: String,
    pub voice: String,
    pub updated_at: i64,
    /// Linked chapters and scenes in the manuscript's table of contents.
    pub entries: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BookDetail {
    #[serde(flatten)]
    pub summary: BookSummary,
    pub premise_id: String,
    pub manuscript_id: String,
    pub codex_id: String,
    pub arcs_id: String,
    pub plot_id: String,
    pub notes_id: String,
    pub prompts_id: String,
}

/// Fields of the book root that the user can change; `None` leaves a field as is.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BookPatch {
    pub category: Option<String>,
    pub status: Option<String>,
    pub style: Option<String>,
    pub field: Option<String>,
    pub voice: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BookEntry {
    pub id: String,
    pub title: String,
    pub name: String,
    pub kind: Option<String>,
    pub updated_at: i64,
}

/// Validate a user-typed book, chapter or entry name. The name becomes a page
/// title and a file name, so characters that break either, or that markdown
/// would read as syntax, are rejected instead of silently altered.
pub fn clean_name(raw: &str) -> Result<String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(CoreError::Other("Enter a name.".into()));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(CoreError::Other(format!("Use at most {MAX_NAME_CHARS} characters.")));
    }
    if name.starts_with('.') {
        return Err(CoreError::Other("A name cannot start with a dot.".into()));
    }
    let bad = |c: char| {
        c.is_control()
            || matches!(c, '/' | '\\' | '[' | ']' | '#' | '|' | ':' | '*' | '?' | '"' | '<' | '>')
    };
    if let Some(c) = name.chars().find(|c| bad(*c)) {
        return Err(CoreError::Other(format!("The name cannot contain '{c}'.")));
    }
    Ok(name)
}

pub fn clean_category(raw: Option<&str>) -> String {
    let category: String = raw
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let category: String = category.chars().take(40).collect();
    if category.is_empty() {
        DEFAULT_CATEGORY.into()
    } else {
        category
    }
}

pub fn book_title(name: &str) -> String {
    format!("{BOOKS_ROOT}/{name}")
}

pub fn section_title(book: &str, section: BookSection) -> String {
    format!("{book}/{}", section.folder())
}

pub fn entry_title(book: &str, section: BookSection, kind: Option<CodexKind>, name: &str) -> String {
    match (section, kind) {
        (BookSection::Codex, Some(kind)) => {
            format!("{}/{}/{name}", section_title(book, section), kind.folder())
        }
        _ => format!("{}/{name}", section_title(book, section)),
    }
}

const PREMISE_FICTION: &str = "- Logline: who wants what, and what stands in the way?\n- Genre and tone:\n- The hook: why would a reader keep turning pages?\n- The ending: how is the main character changed?\n- Why you: what only you can bring to this story?\n";
const PREMISE_PAPER: &str = "- Research question:\n- Why it matters (the gap in what is known):\n- Hypothesis or claim:\n- Audience and venue:\n- The evidence you will use:\n";
const PREMISE_NONFICTION: &str = "- Reader: who is this for?\n- Promise: what will they understand or be able to do?\n- Core argument in one sentence:\n- Why you:\n- Why now:\n";

/// The guided questions a Premise page starts with, by writing family.
pub fn premise_template(family: &str) -> &'static str {
    match family {
        "fiction" => PREMISE_FICTION,
        "paper" => PREMISE_PAPER,
        _ => PREMISE_NONFICTION,
    }
}

fn family_of(style: &str) -> &'static str {
    super::book_style::style(style).map(|s| s.family).unwrap_or("nonfiction")
}

fn section_content(section: BookSection, style: &str) -> String {
    let head = format!("collection:: {}\n", section.kind());
    match section {
        BookSection::Premise => format!("{head}\n{}", premise_template(family_of(style))),
        _ => head,
    }
}

/// Characters the author added to a page that started as `template`: lines
/// that are new count in full, and a template line that was continued counts
/// only for what follows it.
pub fn authored_chars(text: &str, template: &str) -> usize {
    let lines: Vec<&str> = template.lines().map(|l| l.trim_start_matches("- ").trim()).collect();
    text.lines()
        .map(|l| l.trim_start_matches("- ").trim())
        .filter(|l| !l.is_empty() && !l.starts_with("collection::") && !lines.contains(l))
        .map(|l| {
            let base = lines.iter().filter(|t| l.starts_with(**t)).map(|t| t.len()).max().unwrap_or(0);
            l.len() - base
        })
        .sum()
}

/// How far a book has come, for the guided stages. Counts only; the screen
/// decides what each stage needs.
#[derive(Debug, Clone, Serialize)]
pub struct BookProgress {
    pub premise: bool,
    pub outline: bool,
    pub characters: usize,
    pub arcs: usize,
    pub chapters: usize,
    pub words: usize,
}

const AUTHORED_MIN: usize = 40;

/// The pages a new book starts with, root last so its links resolve.
/// `outline` is the style's starting outline (acts for fiction, IMRaD for a paper).
pub fn scaffold(title: &str, category: &str, style: &str, field: &str, outline: &str) -> Vec<ScaffoldPage> {
    let mut pages: Vec<ScaffoldPage> = BookSection::ALL
        .iter()
        .map(|section| ScaffoldPage {
            title: section_title(title, *section),
            content: section_content(*section, style),
        })
        .collect();
    pages.push(ScaffoldPage {
        title: format!("{}/Outline", section_title(title, BookSection::Plot)),
        content: outline.into(),
    });
    let links: String = BookSection::ALL
        .iter()
        .map(|section| format!("- [[{}]]\n", section_title(title, *section)))
        .collect();
    let field_line = if field.is_empty() { String::new() } else { format!("{FIELD_KEY}:: {field}\n") };
    pages.push(ScaffoldPage {
        title: title.into(),
        content: format!(
            "collection:: {BOOK_KIND}\n{STATUS_KEY}:: draft\n{CATEGORY_KEY}:: {category}\n{STYLE_KEY}:: {style}\n{field_line}\n{links}"
        ),
    });
    pages
}

pub(super) fn prop<'a>(page: &'a Page, key: &str) -> Option<&'a str> {
    page.properties
        .get(key)
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn is_book(page: &Page) -> bool {
    prop(page, "collection") == Some(BOOK_KIND)
}

fn display_name(title: &str) -> &str {
    title.strip_prefix("Books/").unwrap_or(title)
}

pub(super) fn summarize(page: &Page, entries: i64) -> BookSummary {
    BookSummary {
        id: page.id.clone(),
        title: page.title.clone(),
        name: display_name(&page.title).into(),
        category: clean_category(prop(page, CATEGORY_KEY)),
        status: prop(page, STATUS_KEY).unwrap_or("draft").into(),
        style: prop(page, STYLE_KEY).unwrap_or("general").into(),
        field: prop(page, FIELD_KEY).unwrap_or("").into(),
        voice: prop(page, VOICE_KEY).unwrap_or("").into(),
        updated_at: page.updated_at,
        entries,
    }
}

pub(super) fn last_segment(title: &str) -> &str {
    title.rsplit('/').next().unwrap_or(title)
}

impl Graph {
    pub(super) fn book_page(&self, book_id: &str) -> Result<Page> {
        let page = self.db.get_page_by_id(book_id)?;
        if !is_book(&page) {
            return Err(CoreError::Other("That page is not a book.".into()));
        }
        Ok(page)
    }

    /// One query for the whole shelf: collections already carry member counts,
    /// so each book's manuscript size comes from the same result set.
    pub fn book_projects_list(&self) -> Result<Vec<BookSummary>> {
        let collections = self.db.list_collections()?;
        let counts: std::collections::HashMap<String, i64> = collections
            .iter()
            .map(|(page, count)| (page.title.to_lowercase(), *count))
            .collect();
        let mut books: Vec<BookSummary> = collections
            .iter()
            .filter(|(page, _)| is_book(page))
            .map(|(page, _)| {
                let manuscript = section_title(&page.title, BookSection::Manuscript).to_lowercase();
                summarize(page, counts.get(&manuscript).copied().unwrap_or(0))
            })
            .collect();
        books.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.name.cmp(&b.name)));
        Ok(books)
    }

    pub fn book_project_create(
        &self,
        name: &str,
        category: Option<&str>,
        style: Option<&str>,
        field: Option<&str>,
    ) -> Result<BookDetail> {
        let name = clean_name(name)?;
        let title = book_title(&name);
        let style = super::book_style::style(style.unwrap_or("general"))
            .ok_or_else(|| CoreError::Other("Unknown writing style.".into()))?;
        let field = match field.map(str::trim).filter(|f| !f.is_empty()) {
            Some(id) => super::book_style::field(id)
                .ok_or_else(|| CoreError::Other("Unknown field of study.".into()))?
                .id,
            None => "",
        };
        let pages = scaffold(&title, &clean_category(category), style.id, field, style.outline);
        for page in &pages {
            if self.db.find_page_by_title(&page.title)?.is_some() {
                return Err(CoreError::Other(format!("\"{}\" already exists.", page.title)));
            }
        }
        for page in &pages {
            self.create_page_with_content(&page.title, false, &page.content)?;
        }
        let root = self.db.get_page_by_title(&title)?;
        self.book_detail(&root)
    }

    /// Open a book, creating any section page that is missing. A page marked
    /// `collection:: book` by hand has no scaffold, and the user may have
    /// deleted one, so opening repairs the layout instead of failing.
    pub fn book_project_open(&self, book_id: &str) -> Result<BookDetail> {
        let page = self.book_page(book_id)?;
        for section in BookSection::ALL {
            let title = section_title(&page.title, section);
            if self.db.find_page_by_title(&title)?.is_none() {
                self.create_page_with_content(&title, false, &section_content(section, prop(&page, STYLE_KEY).unwrap_or("general")))?;
            }
        }
        self.book_detail(&page)
    }

    fn book_detail(&self, page: &Page) -> Result<BookDetail> {
        let section_id = |section| -> Result<String> {
            Ok(self.db.get_page_by_title(&section_title(&page.title, section))?.id)
        };
        let manuscript_id = section_id(BookSection::Manuscript)?;
        let entries = self.db.count_collection_members(&manuscript_id)?;
        Ok(BookDetail {
            summary: summarize(page, entries),
            premise_id: section_id(BookSection::Premise)?,
            manuscript_id,
            codex_id: section_id(BookSection::Codex)?,
            arcs_id: section_id(BookSection::Arcs)?,
            plot_id: section_id(BookSection::Plot)?,
            notes_id: section_id(BookSection::Notes)?,
            prompts_id: section_id(BookSection::Prompts)?,
        })
    }

    pub fn book_project_update(&self, book_id: &str, patch: &BookPatch) -> Result<()> {
        let page = self.book_page(book_id)?;
        let mut properties = match page.properties.clone() {
            serde_json::Value::Object(map) => map,
            _ => serde_json::Map::new(),
        };
        if let Some(category) = &patch.category {
            properties.insert(CATEGORY_KEY.into(), clean_category(Some(category)).into());
        }
        if let Some(status) = &patch.status {
            let status = status.trim().to_lowercase();
            if !STATUSES.contains(&status.as_str()) {
                return Err(CoreError::Other(format!("Status must be one of: {}.", STATUSES.join(", "))));
            }
            properties.insert(STATUS_KEY.into(), status.into());
        }
        if let Some(id) = &patch.style {
            let style = super::book_style::style(id.trim())
                .ok_or_else(|| CoreError::Other("Unknown writing style.".into()))?;
            properties.insert(STYLE_KEY.into(), style.id.into());
        }
        if let Some(id) = &patch.field {
            let id = id.trim();
            let value = if id.is_empty() {
                ""
            } else {
                super::book_style::field(id)
                    .ok_or_else(|| CoreError::Other("Unknown field of study.".into()))?
                    .id
            };
            properties.insert(FIELD_KEY.into(), value.into());
        }
        if let Some(voice) = &patch.voice {
            let voice: String = voice.split_whitespace().collect::<Vec<_>>().join(" ");
            properties.insert(VOICE_KEY.into(), voice.chars().take(400).collect::<String>().into());
        }
        self.update_page_properties(book_id, serde_json::Value::Object(properties))
    }

    /// Add a chapter or scene (Manuscript), a Codex entry, or a Plot/Notes page.
    ///
    /// Manuscript entries are also appended as a linked block, nested under
    /// `parent_block_id` for a scene, so the table of contents stays in order.
    pub fn book_entry_create(
        &self,
        book_id: &str,
        section: BookSection,
        kind: Option<CodexKind>,
        name: &str,
        parent_block_id: Option<&str>,
    ) -> Result<BookEntry> {
        let book = self.book_page(book_id)?;
        let name = clean_name(name)?;
        let detail = self.book_project_open(&book.id)?;
        if section == BookSection::Codex && kind.is_none() {
            return Err(CoreError::Other("Choose what the Codex entry describes.".into()));
        }
        let title = entry_title(&book.title, section, kind, &name);
        if self.db.find_page_by_title(&title)?.is_some() {
            return Err(CoreError::Other(format!("\"{name}\" already exists here.")));
        }
        let content = match (section, kind) {
            (BookSection::Codex, Some(kind)) => {
                format!("{CODEX_KEY}:: {}\n\n{}", kind.label(), kind.template())
            }
            _ => "- \n".into(),
        };
        let page = self.create_page_with_content(&title, false, &content)?;
        if section == BookSection::Manuscript {
            let blocks = self.db.list_blocks_for_page(&detail.manuscript_id)?;
            if let Some(parent) = parent_block_id {
                if !blocks.iter().any(|block| block.id == parent) {
                    return Err(CoreError::Other("That chapter is not in this book.".into()));
                }
            }
            let next = blocks
                .iter()
                .filter(|block| block.parent_id.as_deref() == parent_block_id)
                .map(|block| block.order_index + 1)
                .max()
                .unwrap_or(0);
            self.create_block(
                &detail.manuscript_id,
                parent_block_id,
                next,
                &format!("[[{title}]]"),
                BlockType::Text,
                serde_json::json!({}),
            )?;
        }
        Ok(BookEntry {
            id: page.id,
            name: last_segment(&title).into(),
            title,
            kind: kind.map(|kind| kind.label().into()),
            updated_at: page.updated_at,
        })
    }

    /// A page's text, blocks in reading order, cut to `max` characters.
    pub(super) fn page_text(&self, page_id: &str, max: usize) -> Result<String> {
        let blocks = self.db.list_blocks_for_page(page_id)?;
        let text: Vec<&str> = blocks
            .iter()
            .map(|block| block.content.trim())
            .filter(|content| !content.is_empty())
            .collect();
        Ok(super::book_style::clip(&text.join("\n"), max))
    }

    /// Pages under a section (Codex, Plot, Notes), by title prefix: one indexed
    /// range scan, no per-page queries.
    pub fn book_progress(&self, book_id: &str) -> Result<BookProgress> {
        let book = self.book_page(book_id)?;
        let detail = self.book_project_open(book_id)?;
        let style = super::book_style::style(&detail.summary.style);
        let premise = authored_chars(
            &self.page_text(&detail.premise_id, 20_000)?,
            premise_template(family_of(&detail.summary.style)),
        ) >= AUTHORED_MIN;
        let plot = self.book_section_pages(book_id, BookSection::Plot)?;
        let outline_title = format!("{}/Outline", section_title(&book.title, BookSection::Plot));
        let mut outline = plot.iter().any(|page| page.title != outline_title);
        if let Some(page) = plot.iter().find(|page| page.title == outline_title) {
            let template = style.map(|s| s.outline).unwrap_or("");
            outline |= authored_chars(&self.page_text(&page.id, 20_000)?, template) >= AUTHORED_MIN;
        }
        let codex = self.book_section_pages(book_id, BookSection::Codex)?;
        let characters = codex.iter().filter(|e| e.kind.as_deref() == Some("character")).count();
        let arcs = self.book_section_pages(book_id, BookSection::Arcs)?.len();
        let chapters = self.book_section_pages(book_id, BookSection::Manuscript)?;
        let mut words = 0;
        for chapter in &chapters {
            words += self.page_text(&chapter.id, 2_000_000)?.split_whitespace().count();
        }
        Ok(BookProgress { premise, outline, characters, arcs, chapters: chapters.len(), words })
    }

    pub fn book_section_pages(&self, book_id: &str, section: BookSection) -> Result<Vec<BookEntry>> {
        let book = self.book_page(book_id)?;
        let pages = self.db.get_child_pages(&section_title(&book.title, section))?;
        Ok(pages
            .into_iter()
            .filter(|page| section != BookSection::Codex || prop(page, CODEX_KEY).is_some())
            .map(|page| BookEntry {
                name: last_segment(&page.title).into(),
                kind: prop(&page, CODEX_KEY).map(str::to_string),
                id: page.id,
                title: page.title,
                updated_at: page.updated_at,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> (tempfile::TempDir, Graph) {
        let directory = tempfile::tempdir().unwrap();
        let graph = Graph::open(directory.path()).unwrap();
        (directory, graph)
    }

    #[test]
    fn names_that_break_titles_or_markdown_are_rejected() {
        assert_eq!(clean_name("  The   Long  Night ").unwrap(), "The Long Night");
        for bad in ["", "   ", "a/b", "a\\b", "[x]", "#tag", "a:b", ".hidden", "q?"] {
            assert!(clean_name(bad).is_err(), "{bad:?} should be rejected");
        }
        assert!(clean_name(&"x".repeat(MAX_NAME_CHARS + 1)).is_err());
    }

    #[test]
    fn scaffold_lists_sections_then_the_root_last() {
        let pages = scaffold("Books/Novel", "novel", "thriller", "", "- Premise\n");
        let titles: Vec<_> = pages.iter().map(|page| page.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Books/Novel/Premise",
                "Books/Novel/Manuscript",
                "Books/Novel/Codex",
                "Books/Novel/Arcs",
                "Books/Novel/Plot",
                "Books/Novel/Notes",
                "Books/Novel/Prompts",
                "Books/Novel/Plot/Outline",
                "Books/Novel"
            ]
        );
        let root = pages.last().unwrap();
        assert!(root.content.starts_with("collection:: book\n"));
        assert!(root.content.contains("book-category:: novel"));
        assert!(root.content.contains("book-style:: thriller"));
    }

    #[test]
    fn create_list_and_open_round_trip_through_markdown() {
        let (_dir, graph) = graph();
        let book = graph.book_project_create("My Novel", Some(" Sci-Fi "), Some("scientific-paper"), Some("geology")).unwrap();
        assert_eq!(book.summary.title, "Books/My Novel");
        assert_eq!(book.summary.category, "sci-fi");
        assert_eq!((book.summary.style.as_str(), book.summary.field.as_str()), ("scientific-paper", "geology"));
        let plot = graph.book_section_pages(&book.summary.id, BookSection::Plot).unwrap();
        assert!(graph.page_text(&plot[0].id, 500).unwrap().contains("Methods"));
        assert!(graph.book_project_create("Bad", None, Some("nope"), None).is_err());
        assert!(graph.book_project_create("my novel", None, None, None).is_err());

        let shelf = graph.book_projects_list().unwrap();
        assert_eq!(shelf.len(), 1);
        assert_eq!(shelf[0].name, "My Novel");
        assert_eq!(shelf[0].entries, 0);
        assert_eq!(graph.book_project_open(&book.summary.id).unwrap().manuscript_id, book.manuscript_id);
    }

    #[test]
    fn progress_tracks_only_what_the_author_wrote() {
        let (_dir, graph) = graph();
        let book = graph.book_project_create("Saga", None, Some("fantasy"), None).unwrap();
        let id = &book.summary.id;
        let fresh = graph.book_progress(id).unwrap();
        assert!(!fresh.premise && !fresh.outline);
        assert_eq!((fresh.characters, fresh.chapters, fresh.words), (0, 0, 0));

        let blocks = graph.db.list_blocks_for_page(&book.premise_id).unwrap();
        let logline = blocks.iter().find(|b| b.content.starts_with("Logline")).unwrap();
        graph
            .update_block(&logline.id, &format!("{} A smuggler must steal back the sun before winter ends the city.", logline.content), None)
            .unwrap();
        assert!(graph.book_progress(id).unwrap().premise);

        graph.book_entry_create(id, BookSection::Codex, Some(CodexKind::Character), "Mara", None).unwrap();
        graph.book_entry_create(id, BookSection::Manuscript, None, "Chapter 1", None).unwrap();
        let progress = graph.book_progress(id).unwrap();
        assert_eq!((progress.characters, progress.chapters), (1, 1));
    }

    #[test]
    fn authored_chars_ignores_the_template_and_counts_continued_lines() {
        let template = "- Reader:\n- Promise:\n";
        assert_eq!(authored_chars("collection:: premise\n\n- Reader:\n- Promise:\n", template), 0);
        assert_eq!(authored_chars("- Reader: busy nurses\n- Promise:\n", template), "busy nurses".len() + 1);
        assert_eq!(authored_chars("- Reader:\n- Promise:\n- A new idea\n", template), "A new idea".len());
    }

    #[test]
    fn chapters_nest_scenes_in_order_and_count_in_the_shelf() {
        let (_dir, graph) = graph();
        let book = graph.book_project_create("Saga", None, None, None).unwrap();
        let id = &book.summary.id;
        graph.book_entry_create(id, BookSection::Manuscript, None, "Chapter 1", None).unwrap();
        graph.book_entry_create(id, BookSection::Manuscript, None, "Chapter 2", None).unwrap();
        let blocks = graph.db.list_blocks_for_page(&book.manuscript_id).unwrap();
        let first = blocks.iter().find(|b| b.content == "[[Books/Saga/Manuscript/Chapter 1]]").unwrap();
        graph
            .book_entry_create(id, BookSection::Manuscript, None, "Scene A", Some(&first.id))
            .unwrap();

        let blocks = graph.db.list_blocks_for_page(&book.manuscript_id).unwrap();
        let top: Vec<_> = blocks.iter().filter(|b| b.parent_id.is_none()).map(|b| b.order_index).collect();
        assert_eq!(top, [0, 1]);
        assert_eq!(graph.book_projects_list().unwrap()[0].entries, 3);
        assert!(graph
            .book_entry_create(id, BookSection::Manuscript, None, "Chapter 1", None)
            .is_err());
        assert!(graph
            .book_entry_create(id, BookSection::Manuscript, None, "Bad", Some("not-a-block"))
            .is_err());
    }

    #[test]
    fn codex_entries_are_typed_and_listed_by_section() {
        let (_dir, graph) = graph();
        let book = graph.book_project_create("Saga", None, None, None).unwrap();
        let id = &book.summary.id;
        assert!(graph.book_entry_create(id, BookSection::Codex, None, "Mara", None).is_err());
        graph
            .book_entry_create(id, BookSection::Codex, Some(CodexKind::Character), "Mara", None)
            .unwrap();
        graph
            .book_entry_create(id, BookSection::Codex, Some(CodexKind::Place), "Harbor", None)
            .unwrap();
        let codex = graph.book_section_pages(id, BookSection::Codex).unwrap();
        let kinds: Vec<_> = codex.iter().map(|e| (e.name.as_str(), e.kind.as_deref())).collect();
        assert!(kinds.contains(&("Mara", Some("character"))));
        assert!(kinds.contains(&("Harbor", Some("place"))));
        assert_eq!(graph.book_section_pages(id, BookSection::Plot).unwrap().len(), 1);
    }

    #[test]
    fn opening_repairs_a_hand_marked_book_and_update_validates_status() {
        let (_dir, graph) = graph();
        let page = graph.create_page("Memoir", false).unwrap();
        graph
            .update_page_properties(&page.id, serde_json::json!({ "collection": "book" }))
            .unwrap();
        let detail = graph.book_project_open(&page.id).unwrap();
        assert!(!detail.manuscript_id.is_empty());
        graph
            .book_project_update(&page.id, &BookPatch { category: Some("Memoir".into()), status: Some("revising".into()), ..Default::default() })
            .unwrap();
        let shelf = graph.book_projects_list().unwrap();
        assert_eq!((shelf[0].category.as_str(), shelf[0].status.as_str()), ("memoir", "revising"));
        assert!(graph
            .book_project_update(&page.id, &BookPatch { status: Some("nonsense".into()), ..Default::default() })
            .is_err());
    }
}
