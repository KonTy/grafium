//! Tauri commands for the My books workspace. Thin wrappers over
//! `grafium_core::knowledge::book_project`, which holds the logic and tests.

use crate::AppState;
use grafium_core::knowledge::book_project::{
    BookDetail, BookEntry, BookPatch, BookProgress, BookSection, BookSummary, CodexKind,
};
use grafium_core::knowledge::book_map::BookMap;
use grafium_core::knowledge::book_ai::{BookAiContext, BookPrompt};
use grafium_core::knowledge::book_style::{Field, Style, FIELDS, STYLES};
use tauri::State;

#[tauri::command]
pub fn book_style_catalog() -> (Vec<Style>, Vec<Field>) {
    (STYLES.to_vec(), FIELDS.to_vec())
}

#[tauri::command]
pub fn book_prompts(state: State<AppState>, book_id: String) -> Result<Vec<BookPrompt>, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_prompts(&book_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_ai_context(
    state: State<AppState>,
    book_id: String,
    focus_title: Option<String>,
) -> Result<BookAiContext, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph
        .book_ai_context(&book_id, focus_title.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_export_markdown(state: State<AppState>, book_id: String) -> Result<String, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_export_markdown(&book_id).map_err(|e| e.to_string())
}

/// Writes the EPUB to `path` (a save-dialog choice or a temp file for Library import).
#[tauri::command]
pub fn book_export_epub(state: State<AppState>, book_id: String, path: String) -> Result<(), String> {
    let bytes = {
        let graph = state.graph.lock().map_err(|e| e.to_string())?;
        graph.book_export_epub(&book_id).map_err(|e| e.to_string())?
    };
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_projects_list(state: State<AppState>) -> Result<Vec<BookSummary>, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_projects_list().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_project_create(
    state: State<AppState>,
    name: String,
    category: Option<String>,
    style: Option<String>,
    field: Option<String>,
) -> Result<BookDetail, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph
        .book_project_create(&name, category.as_deref(), style.as_deref(), field.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_project_open(state: State<AppState>, book_id: String) -> Result<BookDetail, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_project_open(&book_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_progress(state: State<AppState>, book_id: String) -> Result<BookProgress, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_progress(&book_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_map(state: State<AppState>, book_id: String) -> Result<BookMap, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_map(&book_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_project_update(
    state: State<AppState>,
    book_id: String,
    patch: BookPatch,
) -> Result<(), String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph.book_project_update(&book_id, &patch).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_entry_create(
    state: State<AppState>,
    book_id: String,
    section: BookSection,
    kind: Option<CodexKind>,
    name: String,
    parent_block_id: Option<String>,
) -> Result<BookEntry, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph
        .book_entry_create(&book_id, section, kind, &name, parent_block_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn book_section_pages(
    state: State<AppState>,
    book_id: String,
    section: BookSection,
) -> Result<Vec<BookEntry>, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    graph
        .book_section_pages(&book_id, section)
        .map_err(|e| e.to_string())
}
