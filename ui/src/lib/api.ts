import { invoke } from "@tauri-apps/api/core";
import type { BlockMove } from "./blockStructure";
import type { PageKindFilter } from "./pageTreeState";

export interface Page {
  id: string;
  title: string;
  /** Graph-relative path of the page's markdown file, e.g.
   *  `pages/mybooks/coolbook/toc.md`. `null` until the page has content,
   *  since a page referenced by a link exists in the index before any file
   *  is written for it. */
  file_path?: string | null;
  is_journal: boolean;
  created_at: string;
  updated_at: string;
  properties: Record<string, unknown>;
}

export interface PageSummary {
  id: string;
  title: string;
  is_journal: boolean;
  is_book?: boolean;
}

export interface DeleteBookFolderResult {
  deleted_pages: number;
}

export interface DeletePageResult {
  deleted_pages: number;
  deleted_assets: number;
}

export interface Block {
  id: string;
  page_id: string;
  parent_id: string | null;
  order_index: number;
  content: string;
  block_type: string;
  properties: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface SearchResult {
  id: string;
  page_id: string;
  content: string;
}

export interface BacklinkResult {
  link: unknown;
  block: Block;
}

export type LinkCandidateStatus = "pending" | "accepted" | "dismissed";

export interface LinkCandidate {
  id: string;
  from_block_id: string;
  from_page_id: string;
  from_page_title: string;
  to_page_id: string | null;
  to_page_title: string;
  proposed_title?: string | null;
  resolution?: "reuse" | "new" | "ambiguous";
  alternatives?: { id: string; title: string }[];
  reason?: string;
  anchor_text: string;
  anchor_start: number;
  anchor_end: number;
  status: LinkCandidateStatus;
  source: string;
  confidence: number;
  created_at: number;
  updated_at: number;
}

export function resolveLinkCandidate(
  candidateId: string, targetPageId: string | null, createNew: boolean, graphPath: string,
): Promise<LinkCandidate> {
  return invoke("resolve_link_candidate", { candidateId, targetPageId, createNew, graphPath });
}

// Pages
export function listPageSummaries(): Promise<PageSummary[]> {
  return invoke("list_page_summaries");
}

export function listPages(limit = 100, offset = 0): Promise<Page[]> {
  return invoke("list_pages", { limit, offset });
}

export function countPages(filter: PageKindFilter = "all"): Promise<number> {
  return invoke("count_pages", { filter });
}

export function listPagesWindow(
  limit: number,
  offset: number,
  sortByTitle: boolean,
  filter: PageKindFilter = "all",
): Promise<Page[]> {
  return invoke("list_pages_window", { limit, offset, sortByTitle, filter });
}

export function listJournalPages(limit = 20, offset = 0): Promise<Page[]> {
  return invoke("list_journal_pages", { limit, offset });
}

export function listJournalNoteDates(year: number, month: number): Promise<string[]> {
  return invoke("list_journal_note_dates", { year, month });
}

export function getNoteEditCounts(days?: number): Promise<[string, number][]> {
  return invoke("get_note_edit_counts", { days });
}

export interface NoteEditDayEntry {
  page_id: string | null;
  page_title: string;
  file_path: string | null;
  first_edited_at: number;
  last_edited_at: number;
  edit_count: number;
  source: string;
}

export function getNoteEditsForDay(day: string): Promise<NoteEditDayEntry[]> {
  return invoke("get_note_edits_for_day", { day });
}

export async function getPage(opts: { id?: string; title?: string }): Promise<Page> {
  try {
    return await invoke("get_page", opts);
  } catch (error) {
    if (typeof error === "object" && error !== null
      && "code" in error && typeof error.code === "string"
      && "message" in error && typeof error.message === "string") {
      throw Object.assign(new Error(error.message), { code: error.code });
    }
    throw error;
  }
}

export function createPage(title: string, isJournal = false): Promise<Page> {
  return invoke("create_page", { title, isJournal });
}

export function updatePageMeta(id: string, title?: string, properties?: Record<string, unknown>): Promise<void> {
  return invoke("update_page_meta", { id, title, properties });
}

export function renamePage(id: string, title: string): Promise<Page> {
  return invoke("rename_page", { id, title });
}

export interface RenamedPage {
  id: string;
  old_title: string;
  new_title: string;
}

export interface SkippedRename {
  id: string | null;
  old_title: string;
  new_title: string;
  reason: string;
}

export interface MergedPage {
  source_id: string;
  dest_id: string;
  old_title: string;
  new_title: string;
}

export interface BulkRenameResult {
  renamed: RenamedPage[];
  merged: MergedPage[];
  skipped: SkippedRename[];
  links_updated: number;
}

export function bulkRenamePages(from: string, to: string, dryRun = false): Promise<BulkRenameResult> {
  return invoke("bulk_rename_pages", { from, to, dryRun });
}

export function deletePage(id: string): Promise<DeletePageResult> {
  return invoke("delete_page", { id });
}

export function deleteNamespace(title: string): Promise<DeletePageResult> {
  return invoke("delete_namespace", { title });
}

export function deleteBookFolder(bookTitle: string): Promise<DeleteBookFolderResult> {
  return invoke("delete_book_folder", { bookTitle });
}

export function openPageInFileBrowser(id: string): Promise<void> {
  return invoke("open_page_in_file_browser", { id });
}

export function openNamespaceInFileBrowser(title: string): Promise<void> {
  return invoke("open_namespace_in_file_browser", { title });
}

export function openBookFolderInFileBrowser(bookTitle: string): Promise<void> {
  return invoke("open_book_folder_in_file_browser", { bookTitle });
}

export function getPageSource(pageId: string): Promise<string> {
  return invoke("get_page_source", { pageId });
}

export function updatePageSource(
  pageId: string, content: string, guard: { expectedSource: string; graphPath: string },
): Promise<void> {
  return invoke("update_page_source", { pageId, content, ...guard });
}

export function getParentPage(title: string): Promise<Page | null> {
  return invoke("get_parent_page", { title });
}

export function getChildPages(parentTitle: string): Promise<Page[]> {
  return invoke("get_child_pages", { parentTitle });
}

export function searchPageTitles(query: string, limit = 10): Promise<PageSummary[]> {
  return invoke("search_page_titles", { query, limit });
}

// Blocks
export function listBlocks(pageId: string): Promise<Block[]> {
  return invoke("list_blocks", { pageId });
}

export function getBlock(blockId: string): Promise<Block> {
  return invoke("get_block", { blockId });
}

export function createBlock(
  pageId: string,
  parentId: string | null,
  orderIndex: number,
  content: string,
  blockType?: string,
  properties?: Record<string, unknown>
): Promise<Block> {
  return invoke("create_block", { pageId, parentId, orderIndex, content, blockType, properties });
}

/**
 * Insert a text block at `position` (0-based, in display order) among the
 * children of `parentId`. The native change numbers that list 0..n, so the
 * block is saved exactly where it is shown.
 */
export function insertBlock(
  pageId: string,
  parentId: string | null,
  position: number,
  content: string,
): Promise<Block> {
  return invoke("insert_block", { pageId, parentId, position, content });
}

export interface CreateBlockBatchItem {
  id?: string;
  parentId?: string | null;
  parentIndex?: number;
  orderIndex: number;
  content: string;
  blockType?: string;
  properties?: Record<string, unknown>;
}

export function createBlocks(pageId: string, blocks: CreateBlockBatchItem[]): Promise<Block[]> {
  return invoke("create_blocks", { pageId, blocks });
}

export function updateBlock(id: string, content: string, properties?: Record<string, unknown>): Promise<void> {
  return invoke("update_block", { id, content, properties });
}

export function deleteBlock(id: string): Promise<void> {
  return invoke("delete_block", { id });
}

export function deleteBlocks(pageId: string, ids: string[]): Promise<Block[]> {
  return invoke("delete_blocks", { pageId, ids });
}

export function moveBlock(id: string, newParentId: string | null, orderIndex: number): Promise<void> {
  return invoke("move_block", { id, newParentId, orderIndex });
}

/**
 * Move and delete blocks on one page as a single change (one transaction, one
 * file write). Only listed blocks are deleted; the backend rejects a batch that
 * would leave any block under a deleted parent. Returns the deleted blocks.
 */
export function restructureBlocks(pageId: string, moves: BlockMove[], deleteIds: string[] = []): Promise<Block[]> {
  return invoke("restructure_blocks", { pageId, moves, deleteIds });
}

export function reorderBlocks(pageId: string, blockIds: string[]): Promise<void> {
  return invoke("reorder_blocks", { pageId, blockIds });
}

export function searchFts(query: string, limit = 50): Promise<Block[]> {
  return invoke("search_fts", { query, limit });
}

// Links
export function getBacklinks(pageId: string): Promise<BacklinkResult[]> {
  return invoke("get_backlinks", { pageId });
}

export function discoverLinkCandidates(pageId?: string, limit = 100): Promise<LinkCandidate[]> {
  return invoke("discover_link_candidates", { pageId: pageId ?? null, limit });
}

export function listLinkCandidates(
  pageId?: string,
  status: LinkCandidateStatus | "all" = "pending",
  limit = 100
): Promise<LinkCandidate[]> {
  return invoke("list_link_candidates", { pageId: pageId ?? null, status, limit });
}

export function acceptLinkCandidate(candidateId: string): Promise<LinkCandidate> {
  return invoke("accept_link_candidate", { candidateId });
}

export function dismissLinkCandidate(candidateId: string): Promise<LinkCandidate> {
  return invoke("dismiss_link_candidate", { candidateId });
}

export function restoreLinkCandidate(candidateId: string): Promise<LinkCandidate> {
  return invoke("restore_link_candidate", { candidateId });
}

export function undoLinkCandidateAccept(candidateId: string): Promise<LinkCandidate> {
  return invoke("undo_link_candidate_accept", { candidateId });
}

// Tasks
export function listTasks(taskState?: string): Promise<unknown[]> {
  return invoke("list_tasks", { taskState });
}

export function updateTaskState(blockId: string, newState: string): Promise<string> {
  return invoke("update_task_state", { blockId, newState });
}

export function cycleTaskState(blockId: string): Promise<string> {
  return invoke("cycle_task_state", { blockId });
}

export type { OpenTaskRow, TaskFlowStats } from "./taskBoard";

/** Every open task with its dates, for grouping by when it is due. */
export function listOpenTaskRows(): Promise<import("./taskBoard").OpenTaskRow[]> {
  return invoke("list_open_task_rows", {});
}

/** Flow metrics for the Tasks dashboard. */
export function taskFlowStats(weeks = 12): Promise<import("./taskBoard").TaskFlowStats> {
  return invoke("task_flow_stats", { weeks });
}

export interface BackfillReport {
  pages_scanned: number;
  tasks_updated: number;
  backup_path: string | null;
  dry_run: boolean;
}

/** Write completion times held only in the database into the markdown.
 *  Always call with `dryRun` first — a real run edits notes in bulk. */
export function backfillTaskCompletions(dryRun: boolean): Promise<BackfillReport> {
  return invoke("backfill_task_completions", { dryRun });
}

export function setTaskDate(blockId: string, kind: "scheduled" | "deadline", date: string | null): Promise<string> {
  return invoke("set_task_date", { blockId, kind, date });
}

export interface CompletedTask {
  timestamp: number;
  content: string;
  page_title: string;
  block_id: string;
}

export function getCompletionCounts(days?: number): Promise<[string, number][]> {
  return invoke("get_completion_counts", { days });
}

export function getCompletedTasks(days?: number): Promise<CompletedTask[]> {
  return invoke("get_completed_tasks", { days });
}

export interface OpenTask {
  timestamp: number;
  content: string;
  page_title: string;
  block_id: string;
  state: string;
}

export function getOpenTasks(days?: number): Promise<OpenTask[]> {
  return invoke("get_open_tasks", { days });
}

/** Response from the shared voice-assistant NLU (`grafium_core::assistant`).
 *  Backs both the desktop UI and the Android AssistantReceiver JNI shim. */
export interface AssistantResponse {
  speech: string;
  followup: boolean;
}

/** Send a raw voice / text transcript to the shared Rust NLU. The same code
 *  path runs on Android via JNI, so the two platforms cannot drift. */
export function handleAssistantCommand(transcript: string): Promise<AssistantResponse> {
  return invoke("handle_assistant_command", { transcript });
}

export function getBlockPageTitle(blockId: string): Promise<string> {
  return invoke("get_block_page_title", { blockId });
}

// Flashcards
export interface Flashcard {
  id: string;
  block_id: string;
  front: string;
  back: string;
  tags: string[];
  created_at: number;
  updated_at: number;
  last_reviewed_at: number | null;
  next_review_at: number | null;
  ease_factor: number;
  interval_days: number;
  review_count: number;
  /** Graph-relative path of the page the card came from, when it has a file.
   *  Review happens away from the page, so media stored beside that page needs
   *  its directory to resolve. */
  page_file_path?: string | null;
}

export interface FlashcardTopic {
  topic: string; // "" = untagged
  total: number;
  due: number;
}

// topic: a tag name (e.g. "chinese"); "" = untagged; omit for mixed (all topics).
export function listFlashcardsDue(limit?: number, topic?: string): Promise<Flashcard[]> {
  return invoke("list_flashcards_due", { limit, topic });
}

export function listFlashcardTopics(): Promise<FlashcardTopic[]> {
  return invoke("list_flashcard_topics", {});
}

export function listAllFlashcards(limit?: number, offset?: number): Promise<Flashcard[]> {
  return invoke("list_all_flashcards", { limit, offset });
}

// quality: 0..5 (0-2 = fail, 3-5 = pass). Returns the updated card.
export function gradeFlashcard(id: string, quality: number): Promise<Flashcard> {
  return invoke("grade_flashcard", { id, quality });
}

export interface AnkiImportSummary {
  deck: string;
  page_title: string;
  topic: string;
  note_count: number;
  card_count: number;
  media_count: number;
}

// Import an Anki .apkg deck into the active graph. Converts it to a markdown
// page of `Front :: Back` flashcards tagged with the deck's topic and copies
// referenced media into the graph assets folder.
export function importAnkiApkg(path: string): Promise<AnkiImportSummary> {
  return invoke("import_anki_apkg", { path });
}

// Favorites & Recent
export function addFavorite(pageId: string): Promise<void> {
  return invoke("add_favorite", { pageId });
}

export function removeFavorite(pageId: string): Promise<void> {
  return invoke("remove_favorite", { pageId });
}

export function listFavorites(): Promise<Page[]> {
  return invoke("list_favorites", {});
}

export function recordPageOpen(pageId: string): Promise<void> {
  return invoke("record_page_open", { pageId });
}

export function listRecentPages(limit = 10): Promise<Page[]> {
  return invoke("list_recent_pages", { limit });
}

// Query — returns rows as arrays of [column_name, value] pairs
export type QueryRow = [string, unknown][];
export function runQuery(query: string): Promise<QueryRow[]> {
  return invoke("run_query", { queryString: query });
}

// Graph Management
export interface GraphInfo {
  name: string;
  path: string;
}

export interface GraphValidationReport {
  is_valid: boolean;
  has_pages_dir: boolean;
  has_journals_dir: boolean;
  has_knowledge_dir: boolean;
  has_metadata_dir: boolean;
  has_valid_db: boolean;
  not_nested_in_another_graph: boolean;
  has_no_nested_graph_roots: boolean;
  error_message: string | null;
}

export function getGraphInfo(): Promise<GraphInfo> {
  return invoke("get_graph_info", {});
}

export interface GraphNode {
  id: string;
  title: string;
  degree: number;
}

export interface GraphEdge {
  source: string;
  target: string;
  weight: number;
  suggested?: boolean;
  confidence?: number;
}

export interface GraphData {
  nodes: GraphNode[];
  edges: GraphEdge[];
  suggested_edges?: number;
}

export function getGraphData(
  nodeLimit: number,
  focusPageId?: string,
  includeSuggestedEdges = false
): Promise<GraphData> {
  return invoke("get_graph_data", {
    nodeLimit,
    focusPageId: focusPageId ?? null,
    includeSuggestedEdges,
  });
}

export function listGraphs(): Promise<GraphInfo[]> {
  return invoke("list_graphs", {});
}

export function validateGraph(path: string): Promise<GraphValidationReport> {
  return invoke("validate_graph", { path });
}

export async function openGraph(path: string): Promise<GraphInfo> {
  const { runGraphChange } = await import("./undoStack");
  return runGraphChange(() => invoke<GraphInfo>("open_graph", { path }));
}

export async function createGraph(path: string, name: string): Promise<GraphInfo> {
  const { runGraphChange } = await import("./undoStack");
  return runGraphChange(() => invoke<GraphInfo>("create_graph", { path, name }));
}

export function reindexCurrent(): Promise<void> {
  return invoke("reindex_current", {});
}

export function removeGraph(path: string): Promise<void> {
  return invoke("remove_graph", { path });
}

export function getAppVersion(): Promise<string> {
  return invoke("get_app_version", {});
}

export interface DirEntry {
  name: string;
  path: string;
  is_dir: boolean;
}

export interface DirListing {
  current_path: string;
  entries: DirEntry[];
}

export function listDirectory(path: string): Promise<DirListing> {
  return invoke("list_directory", { path });
}

export function getDefaultGraphBase(): Promise<string> {
  return invoke("get_default_graph_base", {});
}

export function getTutorialGraphPath(): Promise<string> {
  return invoke("get_tutorial_graph_path", {});
}

// Theme
export interface SystemAppearance {
  themeName: string | null;
  backgroundOpacity: number;
  nativeTransparency: boolean;
  transparencyUnavailableReason?: string | null;
  palette?: import("./themes").SystemThemePalette | null;
  paletteError?: string | null;
}

export function getSystemAppearance(): Promise<SystemAppearance> {
  return invoke("get_system_appearance", {});
}

export function getSmplosTheme(): Promise<string | null> {
  return invoke("get_smplos_theme", {});
}

export function getAppTheme(): Promise<string> {
  return invoke("get_app_theme", {});
}

export function setAppTheme(themeId: string): Promise<void> {
  return invoke("set_app_theme", { themeId });
}

export function setStartupChrome(background: string): Promise<void> {
  return invoke("set_startup_chrome", { background });
}

export interface LayoutPreferences {
  sidebarVisible: boolean;
  wideMode: boolean;
}

export function getLayoutPreferences(): Promise<LayoutPreferences> {
  return invoke("get_layout_preferences", {});
}

export function saveLayoutPreferences(preferences: Partial<LayoutPreferences>): Promise<void> {
  return invoke("set_layout_preferences", { preferences });
}

export type SpellScript = "latin" | "cyrillic" | "devanagari" | "arabic";

export interface SpellLanguage {
  code: string;
  name: string;
  nativeName: string;
  script: SpellScript;
  /** Approximate memory in MB once the dictionary has been loaded. */
  memoryMb: number;
}

export interface SpellcheckPreferences {
  enabled: boolean;
  languages: string[];
}

/** The dictionaries bundled with the app; no network is involved. */
export function listSpellLanguages(): Promise<SpellLanguage[]> {
  return invoke("spell_languages", {});
}

/** Pass the UI locale so the first run picks a matching language. */
export function getSpellcheckPreferences(locale?: string): Promise<SpellcheckPreferences> {
  return invoke("get_spellcheck_preferences", { locale });
}

/** Saves only the fields given and returns the resulting preferences. */
export function saveSpellcheckPreferences(
  preferences: Partial<SpellcheckPreferences>,
  locale?: string,
): Promise<SpellcheckPreferences> {
  return invoke("set_spellcheck_preferences", { preferences, locale });
}

/** For each word, whether it is misspelled. */
export function checkSpelling(words: string[], languages: string[]): Promise<boolean[]> {
  return invoke("spell_check_words", { words, languages });
}

export function suggestSpelling(word: string, languages: string[], limit?: number): Promise<string[]> {
  return invoke("spell_suggest", { word, languages, limit });
}

export function listPersonalWords(): Promise<string[]> {
  return invoke("spell_personal_words", {});
}

/** Returns the updated personal dictionary. */
export function addPersonalWord(word: string): Promise<string[]> {
  return invoke("spell_add_personal_word", { word });
}

/** Returns the updated personal dictionary. */
export function removePersonalWord(word: string): Promise<string[]> {
  return invoke("spell_remove_personal_word", { word });
}

/**
 * `requested`: the webview was told to paste into whatever has focus.
 * `unsupported`: this platform has no such command, so the page must paste itself.
 */
export type NativePasteOutcome = "requested" | "unsupported";

/**
 * Pastes the system clipboard into the focused field. The page itself may not
 * read the clipboard without a permission prompt, but the webview can paste
 * on its own account, as Ctrl+V does.
 */
export function nativePaste(): Promise<NativePasteOutcome> {
  return invoke("native_paste", {});
}

// Asset management
export function downloadAsset(url: string, pageId?: string): Promise<string> {
  return invoke("download_asset", { url, pageId });
}

export function saveClipboardImage(data: Uint8Array, mimeType: string, pageId?: string): Promise<string> {
  return invoke("save_clipboard_image", { data: Array.from(data), mimeType, pageId });
}

export function saveSystemClipboardImage(pageId?: string): Promise<string | null> {
  return invoke("save_system_clipboard_image", { pageId });
}

export function readAssetDataUrl(path: string): Promise<string> {
  return invoke("read_asset_data_url", { path });
}

export function resolveAssetFilePath(path: string): Promise<string> {
  return invoke("resolve_asset_file_path", { path });
}

export function saveImageToPath(source: string, destination: string): Promise<void> {
  return invoke("save_image_to_path", { source, destination });
}

export function listAssets(): Promise<string[]> {
  return invoke("list_assets", {});
}

export interface OrphanedAsset {
  /** Graph-relative path, e.g. `assets/x.png` or
   *  `pages/mybooks/coolbook/assets/x.png`. Media can sit beside its own page,
   *  so a bare name would not say which file is meant. */
  filename: string;
  size: number;
  sha256: string;
}

export interface AssetCleanupScan {
  graph_path: string;
  assets: OrphanedAsset[];
}

export interface AssetCleanupResult {
  moved: string[];
  trash_path: string | null;
  errors: string[];
}

export function findOrphanedAssets(): Promise<AssetCleanupScan> {
  return invoke("find_orphaned_assets", {});
}

/** Move reviewed, unchanged assets to graph-local trash after rechecking references. */
export interface HandwritingStatus {
  available: boolean;
  modelName: string | null;
  personalModel?: boolean;
}

export interface HandwritingResult {
  lines: { text: string; top: number; bottom: number }[];
  text: string;
}

export interface HandwritingTrainingStats {
  sampleCount: number;
  calibrationCount: number;
  correctionCount: number;
  learnedWords: number;
  datasetDir: string;
}

export interface SaveCorrectionResult {
  savedLines: number;
  stats: HandwritingTrainingStats;
}

export function handwritingStatus(modelsDir?: string): Promise<HandwritingStatus> {
  return invoke("handwriting_status", { modelsDir });
}

/** Reads the handwriting in a graph image, entirely offline. Progress arrives as `handwriting-progress` events. */
export function recognizeHandwriting(path: string, modelsDir?: string): Promise<HandwritingResult> {
  return invoke("recognize_handwriting", { path, modelsDir });
}

/** Stops a recognition whose result is no longer wanted. */
export function cancelHandwriting(): Promise<void> {
  return invoke("cancel_handwriting");
}

export function handwritingTrainingStats(): Promise<HandwritingTrainingStats> {
  return invoke("handwriting_training_stats");
}

export function saveHandwritingCalibration(
  pngBase64: string,
  text: string,
  strokesJson?: string,
): Promise<HandwritingTrainingStats> {
  return invoke("save_handwriting_calibration", { pngBase64, strokesJson, text });
}

export function saveHandwritingCorrection(
  path: string,
  originalLines: string[],
  correctedText: string,
): Promise<SaveCorrectionResult> {
  return invoke("save_handwriting_correction", { path, originalLines, correctedText });
}

/** Moves the file to the recoverable asset trash if no page mentions it any more. */
export function trashAssetIfUnused(filename: string): Promise<string | null> {
  return invoke("trash_asset_if_unused", { filename });
}

export function trashAssets(graphPath: string, assets: OrphanedAsset[]): Promise<AssetCleanupResult> {
  return invoke("trash_assets", { graphPath, assets });
}

export interface AssetTrashEntry {
  filename: string;
  trash_filename: string;
  size: number;
  sha256: string;
}

export interface AssetTrashScan {
  graph_path: string;
  assets: AssetTrashEntry[];
}

export interface AssetTrashResult {
  restored: string[];
  purged: string[];
  errors: string[];
}

export function listAssetTrash(): Promise<AssetTrashScan> {
  return invoke("list_asset_trash", {});
}

export function openAssetTrashContainingFolder(graphPath: string, asset: AssetTrashEntry): Promise<void> {
  return invoke("open_asset_trash_containing_folder", { graphPath, asset });
}

export function restoreTrashedAssets(graphPath: string, assets: AssetTrashEntry[]): Promise<AssetTrashResult> {
  return invoke("restore_trashed_assets", { graphPath, assets });
}

export function purgeTrashedAssets(graphPath: string, assets: AssetTrashEntry[]): Promise<AssetTrashResult> {
  return invoke("purge_trashed_assets", { graphPath, assets });
}

// Media import (video/audio transcript -> background job)
export type MediaImportTarget = "new_page" | "journal";

export function mediaImportVideo(
  url: string,
  pageTitle?: string,
  lang?: string,
  target?: MediaImportTarget,
): Promise<string> {
  return invoke("media_import_video", { url, pageTitle, lang, target });
}

// Book import (recursive directory -> pages/Books/<Book>/...)
export function bookImportDirectory(sourceDir: string): Promise<string> {
  return invoke("books_import_directory", { sourceDir });
}

// Media / Whisper transcription settings
export interface MediaConfig {
  enabled: boolean;
  models_dir?: string;
  whisper: {
    model?: string;
    language?: string;
  };
}

export interface MediaConfigPayload {
  enabled: boolean;
  models_dir?: string;
  whisper_model_path?: string;
  language?: string;
}

export function mediaGetConfig(): Promise<MediaConfig> {
  return invoke("media_get_config");
}

export function mediaSetConfig(payload: MediaConfigPayload): Promise<void> {
  return invoke("media_set_config", { payload });
}

export interface SpeechDownloadOption {
  file_name: string;
  label: string;
}

export function ocrToolsStatus(): Promise<{ missing: string[] }> {
  return invoke("ocr_tools_status");
}

export function mediaSpeechDownloads(): Promise<SpeechDownloadOption[]> {
  return invoke("media_speech_downloads");
}

// Starts a background job; progress shows in the Jobs view.
export function mediaDownloadSpeechModel(fileName: string, modelsDir?: string): Promise<string> {
  return invoke("media_download_speech_model", { fileName, modelsDir });
}

export interface SpeechTrial {
  text: string;
  seconds: number;
  audio_seconds: number;
}

// Transcribes the first minutes of a local file without saving anything.
export function mediaTrySpeechModel(path: string, model: string, modelsDir?: string, language?: string): Promise<SpeechTrial> {
  return invoke("media_try_speech_model", { path, model, modelsDir, language });
}

// Local model library (browse locally-downloaded model files for dropdowns)
export interface LocalModelInfo {
  file_name: string;
  size_bytes: number;
  /** "whisper" covers every speech model, including Cohere Transcribe. */
  kind: "llm" | "whisper" | "embedding" | "reranker" | "unknown";
  /** How this model is expected to perform on the current GPU. Only
   *  meaningful for `kind: "llm"`; other kinds always report `"unknown"`. */
  gpu_fit: "fits" | "tight" | "cpu_only" | "unknown";
  /** Plain-English rationale for `gpu_fit`, safe to render verbatim. */
  gpu_fit_detail: string;
  architecture: string | null;
  description: string | null;
  unstable_architecture: boolean;
  // How comfortably this model is expected to run on the detected GPU —
  // computed backend-side by comparing estimated VRAM need against
  // `detectGpuInfo().total_vram_bytes`. "unknown" when GPU detection
  // failed, in which case the UI shows no fit annotation. Only set for
  // `kind === "llm"`; other kinds always report "unknown".
  vram_fit: "fits" | "tight" | "wont-fit" | "unknown";
  // Estimated VRAM needed (weights + KV cache + compute buffers). Used
  // by the description pane to show "needs ~15 GB VRAM". Null when we
  // wouldn't show it (non-LLM kind).
  vram_needed_bytes: number | null;
}

export function listLocalModels(modelsDir?: string): Promise<LocalModelInfo[]> {
  return invoke("list_local_models", { modelsDir });
}

// Last worker device sample or safe host counters. Opening a picker does not
// initialize a graphics driver; actual admission always uses a fresh budget.
export interface GpuInfo {
  name: string | null;
  total_vram_bytes: number | null;
  available_vram_bytes: number | null;
  source: "none" | "native-backend" | "nvidia-smi" | "rocm-smi" | "vulkaninfo" | "sysfs";
}

export function detectGpuInfo(): Promise<GpuInfo> {
  return invoke("detect_gpu_info");
}
