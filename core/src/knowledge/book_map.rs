//! The book's story map: which Codex entries (characters, places, ...) appear
//! in which scenes, plus cheap structural checks. Derived on demand from the
//! plain Markdown pages; nothing extra is stored.

use super::book_project::{last_segment, section_title, BookSection};
use crate::error::Result;
use crate::graph::Graph;
use regex::Regex;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MapScene {
    pub id: String,
    pub title: String,
    pub name: String,
    pub words: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MapEntity {
    pub id: String,
    pub title: String,
    pub name: String,
    pub kind: String,
    /// Indices into `BookMap::scenes`, ascending.
    pub scenes: Vec<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BookMap {
    pub scenes: Vec<MapScene>,
    pub entities: Vec<MapEntity>,
}

/// Whole-word, case-insensitive match; names are escaped so "Dr. Vale" is literal.
fn mention(name: &str) -> Option<Regex> {
    let escaped = regex::escape(name);
    Regex::new(&format!(r"(?i)(^|[^\p{{L}}\p{{N}}]){escaped}($|[^\p{{L}}\p{{N}}])")).ok()
}

impl Graph {
    pub fn book_map(&self, book_id: &str) -> Result<BookMap> {
        let book = self.book_page(book_id)?;
        let mut pages = self.book_section_pages(book_id, BookSection::Manuscript)?;
        let toc_title = section_title(&book.title, BookSection::Manuscript);
        pages.retain(|page| page.title != toc_title);

        // Table-of-contents order: `[[links]]` on the Manuscript page, then
        // any scene not linked there.
        let toc_page = self.db.get_page_by_title(&toc_title).ok();
        let mut order: Vec<String> = Vec::new();
        if let Some(toc) = toc_page {
            let link = Regex::new(r"\[\[([^\]]+)\]\]").expect("static regex");
            for block in self.db.list_blocks_for_page(&toc.id)? {
                for cap in link.captures_iter(&block.content) {
                    order.push(cap[1].trim().to_string());
                }
            }
        }
        let rank = |title: &str| order.iter().position(|t| t == title).unwrap_or(usize::MAX);
        pages.sort_by(|a, b| rank(&a.title).cmp(&rank(&b.title)).then(a.title.cmp(&b.title)));

        let mut scenes = Vec::new();
        let mut texts = Vec::new();
        for page in &pages {
            let text = self.page_text(&page.id, 2_000_000)?;
            scenes.push(MapScene {
                id: page.id.clone(),
                title: page.title.clone(),
                name: page.name.clone(),
                words: text.split_whitespace().count(),
            });
            texts.push(text);
        }

        let mut entities = Vec::new();
        for entry in self.book_section_pages(book_id, BookSection::Codex)? {
            let Some(kind) = entry.kind.clone() else { continue };
            let by_name = mention(&entry.name);
            let by_link = format!("[[{}]]", entry.title);
            let hits = texts
                .iter()
                .enumerate()
                .filter(|(_, text)| {
                    text.contains(&by_link) || by_name.as_ref().is_some_and(|re| re.is_match(text))
                })
                .map(|(i, _)| i)
                .collect();
            entities.push(MapEntity {
                id: entry.id,
                title: entry.title.clone(),
                name: last_segment(&entry.title).to_string(),
                kind,
                scenes: hits,
            });
        }
        Ok(BookMap { scenes, entities })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::book_project::CodexKind;

    fn write(graph: &Graph, page: &str, text: &str) {
        graph
            .create_block(page, None, 0, text, crate::models::BlockType::Text, serde_json::json!({}))
            .unwrap();
    }

    #[test]
    fn maps_codex_entries_to_scenes_in_toc_order() {
        let dir = tempfile::tempdir().unwrap();
        let graph = Graph::open(dir.path()).unwrap();
        let book = graph.book_project_create("Saga", None, None, None).unwrap();
        let id = &book.summary.id;
        let ada = graph.book_entry_create(id, BookSection::Codex, Some(CodexKind::Character), "Ada", None).unwrap();
        graph.book_entry_create(id, BookSection::Codex, Some(CodexKind::Place), "Vale", None).unwrap();
        let one = graph.book_entry_create(id, BookSection::Manuscript, None, "One", None).unwrap();
        let two = graph.book_entry_create(id, BookSection::Manuscript, None, "Two", None).unwrap();
        write(&graph, &one.id, "Ada walked into the vale.");
        write(&graph, &two.id, "Nobody here but adamant rocks.");

        let map = graph.book_map(id).unwrap();
        assert_eq!(map.scenes.len(), 2);
        let ada = map.entities.iter().find(|e| e.id == ada.id).unwrap();
        assert_eq!(ada.scenes.len(), 1, "whole words only: 'adamant' is not Ada");
        let vale = map.entities.iter().find(|e| e.name == "Vale").unwrap();
        assert_eq!(vale.scenes.len(), 1);
    }
}
