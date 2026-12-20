//! Knowledge Engine — the orchestrator that ties AI, vectors, and graphs together.
//!
//! This is the main entry point for all knowledge-OS operations.
//! It manages provider lifecycle, coordinates embeddings, and dispatches queries.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::ai::config::{AiConfig, AiMode, ProviderType};
use crate::ai::embeddings::EmbeddingPipeline;
use crate::ai::references::{PageReferencesMeta, PageSummary, ReferenceEngine};
use crate::ai::traits::{Embedder, LlmProvider, SearchResult, VectorStore};
use crate::error::{CoreError, Result};
use crate::knowledge::conversation::{self, ChatTurn};
use crate::knowledge::registry::GraphRegistry;
use crate::knowledge::research_intent;
use crate::knowledge::retrieval::{self, ContextEntry, RetrievedHit};
use crate::knowledge::vector_store::SqliteVectorStore;
use crate::models::{Block, Page};
use crate::parser::TagTerm;

#[path = "ask_budget.rs"]
mod ask_budget;
mod index_lifecycle;
#[path = "reading_research.rs"]
mod reading_research;
#[path = "reading_scope.rs"]
pub mod reading_scope;
pub use reading_research::ResearchWebMode;

/// A chat provider borrowed from the engine or built for a per-request choice.
pub enum ResolvedLlm<'a> {
    Active(&'a dyn LlmProvider),
    Chosen(Box<dyn LlmProvider>),
}

impl ResolvedLlm<'_> {
    pub fn get(&self) -> &dyn LlmProvider {
        match self {
            Self::Active(llm) => *llm,
            Self::Chosen(llm) => llm.as_ref(),
        }
    }
}

/// The Knowledge Engine — main orchestrator for all AI/knowledge operations.
pub struct KnowledgeEngine {
    config: AiConfig,
    runtime_manager: Option<Arc<model_runtime::manager::ModelManager>>,
    llm: Option<Box<dyn LlmProvider>>,
    /// Manager serving the last per-request model choice, kept so repeated
    /// requests do not reload the same model.
    choice_cache: std::sync::Mutex<
        Option<(
            crate::ai::model_choice::ModelChoice,
            Arc<model_runtime::manager::ModelManager>,
        )>,
    >,
    embedder: Option<Box<dyn Embedder>>,
    vector_store: Option<Arc<dyn VectorStore>>,
    pipeline: RwLock<EmbeddingPipeline>,
    index_state: tokio::sync::Mutex<index_lifecycle::IndexState>,
    reference_engine: ReferenceEngine,
    /// Why the embedded chat model last failed to load, cleared once one
    /// loads. The reason was already known and logged, but only to the
    /// terminal — the UI could only say "AI engine not ready", which tells a
    /// user nothing about a model that simply does not fit in their VRAM.
    llm_load_error: Option<String>,
    registry: RwLock<GraphRegistry>,
    data_dir: PathBuf,
    /// Where `model_library::default_models_dir` looks for locally-managed
    /// model files (embedded LLM GGUFs) when `LocalConfig::models_dir` is
    /// unset. Defaults to `data_dir` (old behaviour), but callers that keep
    /// `data_dir` scoped to a feature-specific subfolder (e.g.
    /// `<app_data_dir>/knowledge`, so vectors.db/graph_registry.json don't
    /// share a folder with other data) should supply the actual app data root
    /// to [`Self::new_with_models_root`], so "leave
    /// Models Directory blank" resolves to the *same* shared folder the
    /// Whisper settings default to as well — one shared models folder
    /// instead of two different feature-namespaced ones a user would never
    /// guess at.
    models_root: PathBuf,
}

use crate::ai::chat_models::is_on_device_endpoint as is_loopback_url;

impl KnowledgeEngine {
    /// Create a new Knowledge Engine.
    /// `data_dir` is the app's data directory where vector store and registry live.
    pub fn new(data_dir: &Path, config: AiConfig) -> Result<Self> {
        Self::new_with_models_root(data_dir, config, data_dir)
    }

    /// Construct providers using the same models root as the host's model picker.
    /// Set it before initialization, not after resolving the configured models.
    pub fn new_with_models_root(
        data_dir: &Path,
        config: AiConfig,
        models_root: &Path,
    ) -> Result<Self> {
        let registry_path = data_dir.join("graph_registry.json");
        let registry = GraphRegistry::load(&registry_path)?;

        let pipeline = EmbeddingPipeline::new(config.embedding.clone());
        let reference_engine = ReferenceEngine::new(config.references.clone());

        let mut engine = Self {
            llm_load_error: None,
            config: config.clone(),
            runtime_manager: None,
            llm: None,
            choice_cache: Default::default(),
            embedder: None,
            vector_store: None,
            pipeline: RwLock::new(pipeline),
            index_state: Default::default(),
            reference_engine,
            registry: RwLock::new(registry),
            data_dir: data_dir.to_path_buf(),
            models_root: models_root.to_path_buf(),
        };

        if config.enabled {
            engine.initialize_providers()?;
        }

        Ok(engine)
    }

    /// Override the models root for subsequent reconfiguration. To apply the
    /// root to initial provider construction, use [`Self::new_with_models_root`].
    pub fn with_models_root(mut self, root: PathBuf) -> Self {
        self.models_root = root;
        self
    }

    /// Initialize AI providers based on config.
    fn initialize_providers(&mut self) -> Result<()> {
        use model_runtime::{
            manager::ModelManager,
            providers::NetworkConfig,
            settings::{ModelRole, SettingsPolicy},
        };
        let (settings, credentials) = crate::ai::runtime_config::configuration(&self.config)?;
        let manager = Arc::new(ModelManager::new(
            crate::model_library::default_models_dir(&self.models_root),
            SettingsPolicy::default(),
            NetworkConfig::new(std::time::Duration::from_secs(120))?,
            Arc::new(credentials),
        ));
        let status = manager.configure(settings)?;
        self.llm = if status.prepared.contains(&ModelRole::Chat) {
            Some(Box::new(manager.chat()?) as Box<dyn LlmProvider>)
        } else {
            None
        };
        self.embedder = if status.prepared.contains(&ModelRole::Embeddings) {
            Some(Box::new(manager.embeddings()?) as Box<dyn Embedder>)
        } else {
            None
        };
        self.llm_load_error = status
            .issues
            .iter()
            .find(|issue| issue.role == ModelRole::Chat)
            .map(|issue| issue.message.clone());
        self.runtime_manager = Some(manager);

        // Initialize vector store.
        let vs_path = self
            .config
            .embedding
            .vector_store_path
            .clone()
            .unwrap_or_else(|| self.data_dir.join("vectors.db"));
        self.vector_store = Some(Arc::new(SqliteVectorStore::open(&vs_path)?));

        // Tell the chunk pipeline which embedding scheme (document prefix) is
        // active, so content hashes change when the prefix scheme changes and
        // stale, differently-prefixed vectors get re-embedded on reindex.
        let scheme = self
            .embedder
            .as_ref()
            .map(|e| e.embedding_scheme_id())
            .unwrap_or_default();
        self.pipeline.get_mut().set_embedding_scheme(scheme);

        Ok(())
    }

    /// Reconfigure the engine with new settings.
    pub fn reconfigure(&mut self, config: AiConfig) -> Result<()> {
        self.reconfigure_persisted(config, |_| Ok(()))
    }

    /// Prepare a replacement before the host saves settings atomically. Failed
    /// preparation or persistence leaves the current bindings and registry intact.
    pub fn reconfigure_persisted(
        &mut self,
        config: AiConfig,
        persist: impl FnOnce(&AiConfig) -> Result<()>,
    ) -> Result<()> {
        config.validate()?;
        let replacement =
            Self::new_with_models_root(&self.data_dir, config.clone(), &self.models_root)?;
        if let Some(manager) = &self.runtime_manager {
            let next = replacement
                .runtime_manager
                .as_ref()
                .map(|m| m.status())
                .transpose()?
                .map(|status| status.settings)
                .unwrap_or_default();
            if manager.status()?.settings != next {
                match manager.unload_idle() {
                    Err(model_runtime::RuntimeError::WorkerBusy) => {
                        tracing::info!(
                            "Native unload deferred until the active model job finishes"
                        );
                    }
                    result => result?,
                }
            }
        }
        persist(&config)?;
        self.config = replacement.config;
        self.choice_cache = replacement.choice_cache;
        self.runtime_manager = replacement.runtime_manager;
        self.llm = replacement.llm;
        self.embedder = replacement.embedder;
        self.llm_load_error = replacement.llm_load_error;
        self.vector_store = replacement.vector_store;
        self.pipeline = replacement.pipeline;
        *self.index_state.get_mut() = Default::default();
        self.reference_engine = replacement.reference_engine;
        Ok(())
    }

    pub fn model_manager(&self) -> Option<Arc<model_runtime::manager::ModelManager>> {
        self.runtime_manager.clone()
    }

    pub fn runtime_settings(&self) -> Result<model_runtime::settings::RuntimeSettings> {
        match &self.runtime_manager {
            Some(manager) => Ok(manager.status()?.settings),
            None => Ok(crate::ai::runtime_config::configuration(&self.config)?.0),
        }
    }

    pub fn library_semantic_scheme(&self) -> Option<String> {
        if self.library_semantic_unavailable_reason().is_some() {
            return None;
        }
        let embedder = self.embedder.as_ref()?;
        let settings = self.runtime_settings().ok()?;
        let backend = settings.backend(model_runtime::settings::ModelRole::Embeddings)?;
        Some(format!(
            "embedded:{backend:?}:model={}:dim={}:prefix={}",
            embedder.model_name(),
            embedder.dimension(),
            embedder.embedding_scheme_id()
        ))
    }

    pub fn library_semantic_unavailable_reason(&self) -> Option<String> {
        if self.config.mode != AiMode::Local {
            return Some(
                "Library semantic search only uses Grafium's built-in on-device embedding model."
                    .into(),
            );
        }
        let settings = match self.runtime_settings() {
            Ok(settings) => settings,
            Err(error) => return Some(format!("Could not read AI runtime settings: {error}")),
        };
        if !matches!(
            settings.backend(model_runtime::settings::ModelRole::Embeddings),
            Some(model_runtime::settings::BackendSettings::Embedded { .. })
        ) {
            return Some(
                "Library semantic search only uses Grafium's built-in on-device embedding model."
                    .into(),
            );
        }
        if self.embedder.is_none() {
            return Some("No built-in on-device embedding model is configured.".into());
        }
        None
    }

    pub fn library_chat_unavailable_reason(&self) -> Option<String> {
        const MESSAGE: &str = "Library questions need a chat model on this computer, so book and transcript text never leaves it. Choose one in Settings > AI.";
        let Ok(settings) = self.runtime_settings() else {
            return Some(MESSAGE.into());
        };
        let Some(chat) = settings.backend(model_runtime::settings::ModelRole::Chat) else {
            return Some(MESSAGE.into());
        };
        match chat {
            model_runtime::settings::BackendSettings::Embedded { .. } => None,
            model_runtime::settings::BackendSettings::Ollama { base_url, .. }
            | model_runtime::settings::BackendSettings::OpenAiCompatible { base_url, .. }
                if self.config.mode == AiMode::Local && is_loopback_url(base_url) =>
            {
                None
            }
            _ => Some(MESSAGE.into()),
        }
    }

    pub async fn embed_library_documents(
        &self,
        texts: &[String],
    ) -> Result<Option<(String, Vec<Vec<f32>>)>> {
        if self.library_semantic_unavailable_reason().is_some() {
            return Ok(None);
        }
        let Some(embedder) = self.embedder.as_deref() else {
            return Ok(None);
        };
        let vectors = embedder.embed_documents(texts).await?;
        Ok(Some((
            self.library_semantic_scheme().unwrap_or_default(),
            vectors,
        )))
    }

    async fn embed_library_query(&self, query: &str) -> Result<Option<(String, Vec<f32>)>> {
        if self.library_semantic_unavailable_reason().is_some() {
            return Ok(None);
        }
        let Some(embedder) = self.embedder.as_deref() else {
            return Ok(None);
        };
        Ok(Some((
            self.library_semantic_scheme().unwrap_or_default(),
            embedder.embed_query(query).await?,
        )))
    }

    pub async fn embed_library_query_for_host(
        &self,
        query: &str,
    ) -> Result<Option<(String, Vec<f32>)>> {
        self.embed_library_query(query).await
    }

    /// Request GPU offload without bypassing fitting, admission or crash
    /// recovery. Explicit retries can authorize a quarantined model once.
    /// The previous provider stays installed if preparation fails.
    pub fn retry_llm_on_gpu(&mut self) -> Result<()> {
        #[cfg(feature = "llm-local")]
        {
            if !matches!(self.config.mode, crate::ai::config::AiMode::Local)
                || !self
                    .config
                    .local
                    .as_ref()
                    .is_some_and(|l| l.provider == crate::ai::config::ProviderType::HuggingFace)
            {
                return Err(CoreError::Other(
                    "Retry on GPU only applies to the embedded local chat model.".to_string(),
                ));
            }
            let manager = self.runtime_manager.as_ref().ok_or_else(|| {
                CoreError::Other("Shared model manager is not initialized".into())
            })?;
            manager.retry_gpu(model_runtime::settings::ModelRole::Chat)?;
            self.llm = Some(Box::new(manager.chat()?));
            Ok(())
        }
        #[cfg(not(feature = "llm-local"))]
        {
            Err(CoreError::Other(
                "This build has no embedded local LLM support.".to_string(),
            ))
        }
    }

    /// Whether all providers needed for semantic search and chat are configured.
    /// Local model weights load lazily; this is not a successful inference or
    /// GPU-health check. Load errors are returned by the requested operation.
    pub fn is_ready(&self) -> bool {
        self.config.enabled
            && self.llm.is_some()
            && self.embedder.is_some()
            && self.vector_store.is_some()
    }

    /// Check if the engine can index/embed content — requires an embedder and
    /// a vector store, but deliberately *not* an LLM. Auto-indexing and manual
    /// "Index my notes" only need to embed, so a user who configured an
    /// embedder but no chat model still gets a fresh index.
    pub fn can_index(&self) -> bool {
        self.config.enabled && self.embedder.is_some() && self.vector_store.is_some()
    }

    /// Check if the engine is ready for LLM-only operations (chat/"Ask") —
    /// deliberately does *not* require an embedder, unlike [`Self::is_ready`],
    /// since [`Self::ask`] degrades gracefully to a non-RAG direct answer
    /// when no embedder is configured (e.g. the Embedded local provider).
    pub fn is_llm_ready(&self) -> bool {
        self.config.enabled && self.llm.is_some()
    }

    /// Asks the model whether a question needs live information from the web.
    /// Returns `false` when no LLM is configured, so the caller degrades to
    /// the rule-based trigger alone rather than erroring.
    pub async fn classify_needs_web(&self, question: &str) -> bool {
        match self.llm.as_ref() {
            Some(llm) => research_intent::classify_needs_web(llm.as_ref(), question).await,
            None => false,
        }
    }

    /// GPU/CPU status of the loaded local LLM, if it reports one. Lets the
    /// command layer return fresh accelerator status after a "Retry on GPU"
    /// reload without going through a full [`Self::index_status`] (which needs
    /// a graph DB handle).
    pub fn llm_accelerator_status(&self) -> Option<crate::ai::traits::AcceleratorStatus> {
        self.llm.as_ref().and_then(|l| l.accelerator_status())
    }

    /// Health check — verify all providers are reachable.
    /// The active chat provider, for callers that need to reach past the
    /// engine — cancelling an in-flight generation, in particular.
    pub fn llm_provider(&self) -> Option<&dyn LlmProvider> {
        self.llm.as_deref()
    }

    /// The provider for one request: the one Settings selects when `choice` is
    /// `None` or names that same model, otherwise a provider for the choice.
    pub fn resolve_llm(
        &self,
        choice: Option<&crate::ai::model_choice::ModelChoice>,
    ) -> Result<ResolvedLlm<'_>> {
        let active = || {
            self.llm
                .as_deref()
                .map(ResolvedLlm::Active)
                .ok_or_else(|| CoreError::Other("No model is configured.".into()))
        };
        let Some(choice) = choice else {
            return active();
        };
        let (settings, credentials) = crate::ai::model_choice::chat_runtime(&self.config, choice)?;
        if self.llm.is_some() && self.runtime_settings()?.chat == settings.chat {
            return active();
        }
        let manager = {
            let mut cache = self
                .choice_cache
                .lock()
                .map_err(|_| CoreError::Other("Model choice cache is unavailable.".into()))?;
            match cache.as_ref() {
                Some((cached, manager)) if cached == choice => manager.clone(),
                _ => {
                    use model_runtime::{
                        manager::ModelManager, providers::NetworkConfig, settings::SettingsPolicy,
                    };
                    // Free the previous override before loading another.
                    cache.take();
                    let manager = Arc::new(ModelManager::new(
                        crate::model_library::default_models_dir(&self.models_root),
                        SettingsPolicy::default(),
                        NetworkConfig::new(std::time::Duration::from_secs(120))?,
                        Arc::new(credentials),
                    ));
                    manager.configure(settings)?;
                    *cache = Some((choice.clone(), manager.clone()));
                    manager
                }
            }
        };
        Ok(ResolvedLlm::Chosen(Box::new(manager.chat()?)))
    }

    /// Every chat model the user can pick: model files on this computer and
    /// the models the connected server offers.
    pub async fn list_model_options(&self) -> Vec<crate::ai::model_choice::ModelOption> {
        use crate::ai::model_choice::{ModelChoice, ModelChoiceKind, ModelOption};
        let active = self.runtime_settings().ok().and_then(|s| s.chat);
        let is_active = |choice: &ModelChoice| {
            crate::ai::model_choice::chat_runtime(&self.config, choice)
                .ok()
                .is_some_and(|(settings, _)| settings.chat == active)
        };
        let mut options = Vec::new();
        let dir = self
            .config
            .local
            .as_ref()
            .and_then(|l| l.models_dir.clone())
            .unwrap_or_else(|| crate::model_library::default_models_dir(&self.models_root));
        if let Ok(models) = crate::model_library::scan_models_dir(&dir) {
            for m in models
                .into_iter()
                .filter(|m| matches!(m.kind, model_runtime::models::ModelKind::Llm))
            {
                let choice = ModelChoice {
                    kind: ModelChoiceKind::Embedded,
                    model: m.file_name.clone(),
                };
                options.push(ModelOption {
                    active: is_active(&choice),
                    label: m.file_name.clone(),
                    detail: format!("On this computer · {:.1} GB", m.size_bytes as f64 / 1e9),
                    choice,
                });
            }
        }
        for name in crate::ai::model_choice::list_server_models(&self.config).await {
            let choice = ModelChoice {
                kind: ModelChoiceKind::Server,
                model: name.clone(),
            };
            options.push(ModelOption {
                active: is_active(&choice),
                label: name,
                detail: "Server".into(),
                choice,
            });
        }
        options
    }

    /// Why the embedded chat model last failed to load, if it did.
    pub fn llm_load_error(&self) -> Option<&str> {
        self.llm_load_error.as_deref()
    }

    fn current_runtime_recovery(&self) -> Vec<model_runtime::recovery::BlockedModel> {
        let Some(manager) = &self.runtime_manager else {
            return Vec::new();
        };
        manager
            .filter_current_recovery(crate::ai::resources::runtime_recovery())
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "Cannot identify current model recovery records");
                Vec::new()
            })
    }

    pub async fn health_check(&self) -> Result<HealthStatus> {
        let llm_ok = if let Some(llm) = &self.llm {
            llm.health_check().await.unwrap_or(false)
        } else {
            false
        };

        let vector_count = if let Some(store) = &self.vector_store {
            store.count().await.unwrap_or(0)
        } else {
            0
        };

        Ok(HealthStatus {
            llm_load_error: self.llm_load_error.clone(),
            runtime_warnings: crate::ai::resources::runtime_warnings(),
            runtime_recovery: self.current_runtime_recovery(),
            enabled: self.config.enabled,
            llm_available: llm_ok,
            embedder_available: self.embedder.is_some(),
            vector_store_available: self.vector_store.is_some(),
            vector_count,
            mode: self.config.mode.clone(),
        })
    }

    /// Report indexing status for a graph so the UI can show the empty-index
    /// banner and post-index confirmation. `total_blocks` is the number of
    /// blocks in the graph's own DB; `indexed_chunks` is how many vectors are
    /// stored for this graph.
    pub async fn index_status(
        &self,
        db: &crate::db::Database,
        graph_id: &str,
    ) -> Result<IndexStatus> {
        let indexed_chunks = if let Some(store) = &self.vector_store {
            store.count_for_graph(graph_id).await.unwrap_or(0)
        } else {
            0
        };
        let total_blocks = db.count_blocks().unwrap_or(0);
        let pending_pages = db.count_pending_reindex().unwrap_or(0);
        Ok(IndexStatus {
            indexed_chunks,
            total_blocks,
            pending_pages,
            embedder_ready: self.embedder.is_some() && self.vector_store.is_some(),
            llm_ready: self.is_llm_ready(),
            accelerator: self.llm.as_ref().and_then(|l| l.accelerator_status()),
            runtime_warnings: crate::ai::resources::runtime_warnings(),
            runtime_recovery: self.current_runtime_recovery(),
        })
    }

    /// Rebuild the in-memory hash cache from vectors already stored for a
    /// graph, so a fresh process doesn't re-embed unchanged content on the
    /// next reindex. No-op once the cache is populated, or when there's no
    /// vector store. Best-effort — a failure just means some content may be
    /// needlessly re-embedded, never a wrong result.
    pub async fn restore_hash_cache(&self, graph_id: &str) -> Result<()> {
        self.restore_index_hashes(graph_id).await
    }

    /// Index a single page — embed its blocks and store vectors.
    pub async fn index_page(&self, page: &Page, blocks: &[Block], graph_id: &str) -> Result<usize> {
        self.index_snapshot(page, blocks, graph_id, None, &mut |_, _| {})
            .await
    }

    /// Remove a page's vectors from the index — used when a page is deleted so
    /// stale vectors don't surface phantom citations in Chat. Deletion needs no
    /// embedder (nothing to embed), so this works even in degraded states as
    /// long as a vector store is present; a missing store is a silent no-op.
    /// Also drops the page's chunk hashes so a later re-create re-embeds it.
    pub async fn remove_page(&self, graph_id: &str, page_id: &str) -> Result<()> {
        self.remove_indexed_page(graph_id, page_id).await
    }

    /// Semantic search across all (or specific) graphs.
    pub async fn search(
        &self,
        query: &str,
        top_k: usize,
        graph_id: Option<&str>,
    ) -> Result<Vec<SearchResult>> {
        let embedder = self
            .embedder
            .as_ref()
            .ok_or_else(|| CoreError::Other("Embedder not initialized".to_string()))?;
        let store = self
            .vector_store
            .as_ref()
            .ok_or_else(|| CoreError::Other("Vector store not initialized".to_string()))?;

        let query_vec = embedder.embed_query(query).await?;

        store.search(&query_vec, top_k, graph_id).await
    }

    /// Hybrid retrieval: fuse dense (vector) and sparse (BM25/FTS) rankings
    /// with Reciprocal Rank Fusion, then hydrate the top block IDs with
    /// page/date metadata from `db`.
    ///
    /// Degrades gracefully:
    /// - no embedder / empty or unavailable vector index → pure BM25,
    /// - FTS unavailable → pure vector,
    /// - both unavailable → empty result (never an error).
    ///
    /// `db` is the graph's own SQLite database, so FTS is inherently scoped
    /// to that graph; `graph_id` only filters the (shared) vector store.
    pub async fn hybrid_search(
        &self,
        db: &crate::db::Database,
        query: &str,
        top_k: usize,
        graph_id: Option<&str>,
    ) -> Result<Vec<RetrievedHit>> {
        // Over-fetch each arm generously so fusion has a deep pool to work
        // with and semantic-only synonym matches aren't crowded out by
        // two-arm overlaps. Trivial cost at graph scale (a few thousand
        // blocks); the win is recall for queries like "upset" → "frustrated".
        let fetch = HYBRID_CANDIDATE_POOL.max(top_k);

        // Dense arm — best-effort. An empty index or a transient embedder
        // failure must not sink the whole query. Keep cosine scores so the
        // relevance gate and prompt-mode selection can use them.
        let dense_results: Vec<SearchResult> =
            if self.embedder.is_some() && self.vector_store.is_some() {
                match self.search(query, fetch, graph_id).await {
                    Ok(results) => results,
                    Err(_) => Vec::new(),
                }
            } else {
                Vec::new()
            };
        let cosine_by_id: std::collections::HashMap<String, f32> = dense_results
            .iter()
            .filter_map(|r| r.block_id.clone().map(|id| (id, r.score)))
            .collect();
        let vector_ids: Vec<String> = dense_results
            .into_iter()
            .filter_map(|r| r.block_id)
            .collect();

        // Sparse arm — best-effort BM25 over the graph's FTS index, using the
        // chat-query path (stopword-stripped, OR-joined) so a full question
        // retrieves results instead of ANDing every word and matching nothing.
        let fts_ids: Vec<String> = match db.search_fts_chat(query, fetch as i64) {
            Ok(blocks) => blocks.into_iter().map(|b| b.id).collect(),
            Err(_) => Vec::new(),
        };

        // Reserve slots for the top dense-only candidates (in the vector
        // ranking but not the FTS ranking) so a semantic synonym match that
        // only one arm found survives fusion's overlap bias.
        let fts_set: std::collections::HashSet<String> = fts_ids.iter().cloned().collect();
        let mut protected: std::collections::HashSet<String> = vector_ids
            .iter()
            .filter(|id| !fts_set.contains(id.as_str()))
            .take(DENSE_ONLY_RESERVED)
            .cloned()
            .collect();

        let mut rankings: Vec<Vec<String>> = Vec::new();
        if !vector_ids.is_empty() {
            rankings.push(vector_ids);
        }
        if !fts_ids.is_empty() {
            rankings.push(fts_ids);
        }
        if rankings.is_empty() {
            return Ok(Vec::new());
        }

        let fused = retrieval::reciprocal_rank_fusion(&rankings, retrieval::RRF_K);

        // Also protect the very top fused hits so a rank-#1 non-journal can
        // never be dropped by temporal reordering + truncation.
        for f in fused.iter().take(TOP_RRF_RESERVED) {
            protected.insert(f.id.clone());
        }

        // Hydrate the whole candidate pool so ordering + reservation have
        // material beyond `top_k` to work with; expansion happens later on
        // just the final hits.
        let intent = retrieval::detect_temporal_intent(query);
        let hydrate_count = fused.len().min(fetch);

        let top_ids: Vec<String> = fused
            .iter()
            .take(hydrate_count)
            .map(|f| f.id.clone())
            .collect();
        let metas = db.get_blocks_with_page_meta(&top_ids)?;
        // Hydrate evidence from current source-only page projections, never
        // stale annotation embeddings or an unclassified FTS snippet.
        let mut source_by_id = std::collections::HashMap::new();
        let mut source_pages = std::collections::HashSet::new();
        for meta in &metas {
            if source_pages.insert(meta.page_id.clone()) {
                let blocks = db.list_blocks_for_page(&meta.page_id)?;
                for block in crate::knowledge::source_projection::project_source_blocks(&blocks) {
                    source_by_id.insert(block.id, block.content);
                }
            }
        }
        let score_by_id: std::collections::HashMap<&str, f64> =
            fused.iter().map(|f| (f.id.as_str(), f.score)).collect();
        let meta_by_id: std::collections::HashMap<&str, &crate::db::BlockPageMeta> =
            metas.iter().map(|m| (m.block_id.as_str(), m)).collect();

        // Salient content terms drive both the sparse arm (above) and the
        // lexical branch of the relevance gate (below), so a BM25 hit counts
        // as evidence only when it shares a real content word with the query.
        let salient_terms = crate::db::chat_salient_terms(query);

        // Adaptive dense-relevance discriminator: judge the dense arm from the
        // spread of ALL its candidate cosines, not a fixed absolute floor. When
        // the answer isn't in the graph every candidate bunches at the model's
        // baseline similarity and the arm carries no signal, so its hits are
        // gated out en masse. Computed once over the whole candidate pool.
        let dense_cosines: Vec<f32> = cosine_by_id.values().copied().collect();
        let dense_has_signal = dense_arm_has_signal(&dense_cosines);

        if std::env::var_os("GRAFIUM_LOG_COSINES").is_some() {
            let mut sorted = dense_cosines.clone();
            sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            let top = sorted.first().copied().unwrap_or(0.0);
            let median = if sorted.is_empty() {
                0.0
            } else {
                sorted[sorted.len() / 2]
            };
            eprintln!(
                "cosine-log: query={query:?} candidates={} top={top:.3} median~={median:.3} \
                 margin={:.3} dense_has_signal={dense_has_signal}",
                sorted.len(),
                top - median,
            );
        }

        let hits: Vec<RetrievedHit> = top_ids
            .iter()
            .filter_map(|id| {
                let meta = meta_by_id.get(id.as_str())?;
                let source = source_by_id.get(id.as_str())?;
                if source.trim().is_empty() {
                    return None;
                }
                let (date_ms, note_created_ms) = Self::resolve_hit_dates(meta);
                let cosine = cosine_by_id.get(id.as_str()).copied();
                let lexical = fts_set.contains(id.as_str());
                Some(RetrievedHit {
                    block_id: meta.block_id.clone(),
                    page_id: meta.page_id.clone(),
                    page_title: meta.page_title.clone(),
                    content: source.clone(),
                    date_ms,
                    note_created_ms,
                    is_journal: meta.is_journal,
                    score: score_by_id.get(id.as_str()).copied().unwrap_or(0.0),
                    cosine,
                    lexical,
                    parents: Vec::new(),
                    children: Vec::new(),
                })
            })
            // Calibration hook (opt-in): `GRAFIUM_LOG_COSINES=1` prints the
            // observed cosine + gate outcome for every candidate so the floor
            // and margin can be tuned against real data (see the summary line
            // logged above, and ASK_DENSE_RELATIVE_MARGIN's calibration table).
            .inspect(|h| {
                if std::env::var_os("GRAFIUM_LOG_COSINES").is_some() {
                    eprintln!(
                        "cosine-log:   pass={} lexical={} cosine={:?} title={:?} :: {}",
                        passes_relevance_gate(h, &salient_terms, dense_has_signal),
                        h.lexical,
                        h.cosine,
                        h.page_title,
                        h.content.chars().take(80).collect::<String>(),
                    );
                }
            })
            // Relevance gate (HIGH 5 + re-audit): drop candidates that aren't
            // genuine evidence. A dense hit must clear the absolute floor AND
            // belong to a dense arm that carries signal (top cosine stands clear
            // of the candidate median); a lexical hit must share a salient
            // content term (BM25 matches "work"/"how"/"explain" happily). This
            // keeps a general question ("explain how mutexes work") from
            // dragging irrelevant notes into the prompt once the index is
            // populated, while the empty-index BM25-only path is unaffected
            // (those hits match a salient term by construction).
            .filter(|h| passes_relevance_gate(h, &salient_terms, dense_has_signal))
            .collect();

        // Establish relevance ordering (temporal reorder is a soft boost, not
        // a partition), then truncate to top_k while guaranteeing reserved
        // (top-RRF and dense-only) hits survive.
        let ordered = if intent.is_temporal {
            retrieval::order_hits_temporally(hits, &intent)
        } else {
            hits
        };
        let hits = retrieval::finalize_hits(ordered, top_k, &protected);

        Ok(hits)
    }

    /// Resolve a hit's defensible *event* date and its "note saved"
    /// timestamp, kept separate so a note's creation/import time is never
    /// presented as when the described event actually happened (HIGH 4).
    ///
    /// - Journal page → the journal date is the event date.
    /// - Otherwise → an explicit ISO date written in the block's own text is
    ///   the event date, if present.
    /// - The block's `created_at` is always returned as `note_created`, used
    ///   only as a "note saved" hint, never for event ordering.
    fn resolve_hit_dates(meta: &crate::db::BlockPageMeta) -> (Option<i64>, Option<i64>) {
        let note_created = Some(meta.created_at);
        if meta.is_journal {
            if let Some(ms) = retrieval::journal_title_to_ms(&meta.page_title) {
                return (Some(ms), note_created);
            }
        }
        let event = retrieval::extract_content_date(&meta.content);
        (event, note_created)
    }

    /// Fill each hit's `parents` (ancestor chain, outermost first) and
    /// `children` (immediate children) from the DB, for small-to-big
    /// context expansion. Best-effort per hit — a failed lookup just leaves
    /// that hit's expansion empty rather than failing the whole query.
    pub fn expand_hits(&self, db: &crate::db::Database, hits: &mut [RetrievedHit]) {
        for hit in hits.iter_mut() {
            if let Ok(parents) = db.get_ancestor_chain(&hit.block_id) {
                hit.parents = crate::knowledge::source_projection::project_source_blocks(&parents)
                    .into_iter()
                    .map(|b| retrieval::ContextItem {
                        block_id: b.id,
                        content: b.content,
                    })
                    .collect();
            }
            if let Ok(children) = db.list_child_blocks(&hit.block_id) {
                hit.children =
                    crate::knowledge::source_projection::project_source_blocks(&children)
                        .into_iter()
                        .map(|b| retrieval::ContextItem {
                            block_id: b.id,
                            content: b.content,
                        })
                        .collect();
            }
        }
    }

    /// Retrieve (hybrid), expand (small-to-big), and assemble a dated, cited
    /// context block bounded by `budget_tokens`.
    pub async fn retrieve_context(
        &self,
        db: &crate::db::Database,
        query: &str,
        top_k: usize,
        budget_tokens: usize,
        graph_id: Option<&str>,
    ) -> Result<Vec<ContextEntry>> {
        let mut hits = self.hybrid_search(db, query, top_k, graph_id).await?;
        self.expand_hits(db, &mut hits);
        Ok(retrieval::assemble_within_budget(&hits, budget_tokens))
    }

    /// Generate references for a page using AI.
    pub async fn generate_references(
        &self,
        page_id: &str,
        page_title: &str,
        blocks: &[(String, String)], // (block_id, content)
        graph_id: &str,
        on_progress: &mut (dyn FnMut(&str) + Send),
    ) -> Result<PageReferencesMeta> {
        let blocks: Vec<_> = blocks
            .iter()
            .map(|(id, content)| {
                (
                    id.clone(),
                    crate::knowledge::source_projection::source_text(content),
                )
            })
            .filter(|(_, content)| !content.trim().is_empty())
            .collect();
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;
        let embedder = self
            .embedder
            .as_ref()
            .ok_or_else(|| CoreError::Other("Embedder not initialized".to_string()))?;
        let store = self
            .vector_store
            .as_ref()
            .ok_or_else(|| CoreError::Other("Vector store not initialized".to_string()))?;

        self.reference_engine
            .generate_references(
                page_id,
                page_title,
                &blocks,
                graph_id,
                llm.as_ref(),
                embedder.as_ref(),
                store.as_ref(),
                on_progress,
                &crate::cancel::CancellationToken::new(),
            )
            .await
    }

    /// Summarize an arbitrary piece of text (title-answer, prose summary,
    /// hashtag-style topic tags) using the configured LLM — the same shape
    /// `generate_references` produces for "Research this page", reused here
    /// so callers like the media-import pipeline (video/audio transcripts)
    /// don't need their own copy of the summarization prompt/parsing.
    /// Only needs `self.llm`, not the embedder/vector store, so it works
    /// even with the Embedded (llama.cpp) provider, which is chat-only.
    pub async fn summarize_text(
        &self,
        title: &str,
        full_text: &str,
        on_progress: &mut (dyn FnMut(&str) + Send),
    ) -> Result<PageSummary> {
        let full_text = crate::knowledge::source_projection::source_text(full_text);
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        crate::ai::references::generate_page_summary(
            title,
            &full_text,
            llm.as_ref(),
            on_progress,
            &crate::cancel::CancellationToken::new(),
        )
        .await
    }

    /// Extract durable semantic concept-edge candidates from arbitrary text.
    /// This intentionally uses a stricter prompt than `summarize_text` because
    /// reviewable graph edges need page-title quality concepts, not loose
    /// summary tags or frequent keywords.
    pub async fn concept_edge_tags(
        &self,
        title: &str,
        full_text: &str,
        on_progress: &mut (dyn FnMut(&str) + Send),
        cancel: &crate::cancel::CancellationToken,
    ) -> Result<Vec<TagTerm>> {
        let full_text = crate::knowledge::source_projection::source_text(full_text);
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        crate::ai::references::generate_concept_edge_tags(
            title,
            &full_text,
            self.config.references.concept_edge_prompt.as_deref(),
            llm.as_ref(),
            on_progress,
            cancel,
        )
        .await
    }

    /// Actually researches `title`/`seed_text` on the open internet — plans
    /// search queries, searches, picks sources, fetches them, and
    /// synthesizes a cited summary — as opposed to `summarize_text`, which
    /// only ever reflects content already given to it. Only needs
    /// `self.llm` (a plain HTTP fetch is used for both search and page
    /// fetching, requiring no separate configuration), so it works with
    /// any configured provider, local or cloud.
    pub async fn research_web(
        &self,
        title: &str,
        seed_text: &str,
        on_progress: &mut (dyn FnMut(&str) + Send),
    ) -> Result<crate::ai::web_research::WebResearchResult> {
        let seed_text = crate::knowledge::source_projection::source_text(seed_text);
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        let browser = crate::scraping::HttpBrowserDriver::new();
        crate::ai::web_research::WebResearchEngine::new(llm.as_ref(), &browser)
            .research(title, &seed_text, on_progress)
            .await
    }

    /// Ask a question against the knowledge base (RAG).
    ///
    /// Falls back to a direct (non-RAG) answer when no embedder is
    /// configured — the Embedded (llama.cpp) local provider is chat-only,
    /// so requiring semantic search here would make "Ask" completely
    /// unusable for it even though the LLM itself works fine.
    pub async fn ask(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        history: &[ChatTurn],
    ) -> Result<AskResponse> {
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        let request = self
            .build_ask_request(db, llm.as_ref(), question, graph_id, history)
            .await?;

        self.complete_ask_request(llm.as_ref(), question, request)
            .await
    }

    pub async fn ask_scoped(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        history: &[ChatTurn],
        target: &crate::knowledge::scoped_context::AskContextTarget,
    ) -> Result<AskResponse> {
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".into()))?;
        let request = self
            .build_scoped_ask_request(db, llm.as_ref(), question, graph_id, history, target)
            .await?;
        self.complete_ask_request(llm.as_ref(), question, request)
            .await
    }

    async fn complete_ask_request(
        &self,
        llm: &dyn LlmProvider,
        question: &str,
        request: AskRequest,
    ) -> Result<AskResponse> {
        let raw = llm
            .complete(
                &request.messages,
                &crate::ai::traits::CompletionOptions {
                    // Cap output so prompt + generation stays within n_ctx.
                    max_tokens: Some(request.output_tokens as u32),
                    ..Default::default()
                },
            )
            .await?;

        // Reasoning models wrap a chain-of-thought in <think>…</think>; strip
        // it, and if the model only reasoned (budget exhausted with no answer)
        // surface a clear message instead of raw chain-of-thought.
        let answer = match crate::ai::reasoning::strip_think_blocks(&raw) {
            crate::ai::reasoning::ThinkStripResult::Answer(a) => {
                if crate::ai::language::expects_english(question, std::iter::empty()) {
                    crate::ai::language::repair_english_answer(
                        llm,
                        &a,
                        &crate::ai::traits::CompletionOptions {
                            max_tokens: Some(request.output_tokens as u32),
                            ..Default::default()
                        },
                    )
                    .await
                } else {
                    a
                }
            }
            crate::ai::reasoning::ThinkStripResult::ReasoningOnly => {
                crate::ai::reasoning::REASONING_ONLY_MESSAGE.to_string()
            }
        };

        let sources = build_sources(&request.entries, &answer);
        Ok(AskResponse { answer, sources })
    }

    /// Streaming counterpart to [`Self::ask`]: runs the same retrieval,
    /// gating, budgeting and prompt assembly, hiding `<think>` reasoning behind a
    /// `Thinking` signal. English-guarded answers are buffered until validated,
    /// with progress notes driven by received answer characters; other answers
    /// stream incrementally through `on_event`. `cancel` can be flipped from the UI to
    /// abort a slow local generation. Returns the cited sources and, when the
    /// model produced only reasoning, a trailing message to show in place of
    /// an answer.
    pub async fn ask_stream(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        history: &[ChatTurn],
        cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
        on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
    ) -> Result<AskStreamOutcome> {
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        // Retrieval runs first; announce it so the UI shows "Searching your
        // notes…" instead of a blank pause. This is fast, but it's honest.
        on_event(AskStreamEvent::Phase(AskPhase::Retrieving));

        let request = self
            .build_ask_request(db, llm.as_ref(), question, graph_id, history)
            .await?;

        let options = crate::ai::traits::CompletionOptions {
            max_tokens: Some(request.output_tokens as u32),
            cancel,
            ..Default::default()
        };

        // The prompt is built and about to be handed to the model. Until the
        // first token arrives the model is processing the prompt — the slow,
        // previously-silent phase — so label it explicitly.
        on_event(AskStreamEvent::Phase(AskPhase::ProcessingPrompt));

        let mut filter = crate::ai::reasoning::ThinkStreamFilter::new();
        let guard_english = crate::ai::language::expects_english(
            question,
            history
                .iter()
                .rev()
                .filter(|turn| turn.is_user())
                .map(|turn| turn.content.as_str()),
        );
        // Track the last phase we announced so token-level updates only emit a
        // Phase event on a real transition (into Thinking, into Generating),
        // not once per token.
        let mut phase = AskPhase::ProcessingPrompt;
        let mut progress = BufferedGenerationProgress::default();
        {
            let mut on_token = |piece: &str| match filter.push(piece) {
                crate::ai::reasoning::StreamStep::Answer(delta) => {
                    if phase != AskPhase::Generating {
                        phase = AskPhase::Generating;
                        on_event(AskStreamEvent::Phase(AskPhase::Generating));
                    }
                    // Validate before displaying: a refusal (or a late paragraph)
                    // can switch language even after an English opening.
                    if !guard_english {
                        on_event(AskStreamEvent::Delta(&delta));
                    } else {
                        progress.record(&delta, on_event);
                    }
                }
                crate::ai::reasoning::StreamStep::Thinking => {
                    if phase != AskPhase::Thinking {
                        phase = AskPhase::Thinking;
                        on_event(AskStreamEvent::Phase(AskPhase::Thinking));
                    }
                }
                crate::ai::reasoning::StreamStep::Idle => {}
            };
            llm.complete_stream(&request.messages, &options, &mut on_token)
                .await?;
        }

        match filter.finish() {
            crate::ai::reasoning::ThinkStripResult::Answer(answer) => {
                let answer = if guard_english {
                    if crate::ai::language::has_language_drift(&answer) {
                        on_event(AskStreamEvent::Note(
                            "Translating the response into English…",
                        ));
                    }
                    let answer =
                        crate::ai::language::repair_english_answer(llm.as_ref(), &answer, &options)
                            .await;
                    if !answer.is_empty() {
                        on_event(AskStreamEvent::Delta(&answer));
                    }
                    answer
                } else {
                    let pending = filter.remaining_answer();
                    if !pending.is_empty() {
                        on_event(AskStreamEvent::Delta(&pending));
                    }
                    answer
                };
                Ok(AskStreamOutcome {
                    sources: build_sources(&request.entries, &answer),
                    trailing_message: None,
                    web_citations: Vec::new(),
                    library_sources: Vec::new(),
                })
            }
            crate::ai::reasoning::ThinkStripResult::ReasoningOnly => Ok(AskStreamOutcome {
                sources: Vec::new(),
                trailing_message: Some(crate::ai::reasoning::REASONING_ONLY_MESSAGE.to_string()),
                web_citations: Vec::new(),
                library_sources: Vec::new(),
            }),
        }
    }

    /// Two-part "research on the web" answer: streams the ordinary
    /// notes-grounded answer under a `## From your notes` header, then runs a
    /// live [`crate::ai::web_research`] pass and streams its cited summary
    /// under `## From the web`, validating its language before any summary text
    /// reaches the transcript. Callers must explicitly authorize Internet scope;
    /// this method performs web requests regardless of the question's wording.
    ///
    /// The two arms are isolated so a weakness in one never eats the other: if
    /// the notes arm finds nothing relevant it *says so* (rather than
    /// fabricating from general knowledge) and the web arm still runs; if the
    /// web arm fails — offline, blocked, no results — the notes answer above it
    /// still stands and a calm one-line note explains the web part didn't
    /// finish. `cancel` is honoured in *both* arms (the local generation and
    /// the web fetches), so a single Stop halts the whole run.
    pub async fn ask_stream_with_web(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
        on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
    ) -> Result<AskStreamOutcome> {
        let browser = crate::scraping::HttpBrowserDriver::new();
        self.ask_stream_with_web_using(db, question, graph_id, &browser, cancel, on_event)
            .await
    }

    /// [`Self::ask_stream_with_web`] with an injected browser, so tests can
    /// drive the web arm from canned search results and pages instead of the
    /// live network. Production callers use the public wrapper above, which
    /// supplies the real [`crate::scraping::HttpBrowserDriver`].
    pub async fn ask_stream_with_web_using(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        browser: &dyn crate::scraping::browser::BrowserDriver,
        cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
        on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
    ) -> Result<AskStreamOutcome> {
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        // ── Part 1: From your notes ─────────────────────────────────────────
        // Shared with the Deep Research flow so both produce a byte-identical
        // notes section (see [`Self::stream_notes_arm`]).
        let notes_sources = self
            .stream_notes_arm(db, llm.as_ref(), question, graph_id, &cancel, on_event)
            .await?;

        // A Stop during the notes arm means the user doesn't want the web pass
        // either — return what we have without starting it.
        if cancel_requested(&cancel) {
            return Ok(AskStreamOutcome {
                sources: notes_sources,
                trailing_message: None,
                web_citations: Vec::new(),
                library_sources: Vec::new(),
            });
        }

        // ── Part 2: From the web ────────────────────────────────────────────
        on_event(AskStreamEvent::Delta("\n\n## From the web\n\n"));
        on_event(AskStreamEvent::Phase(AskPhase::SearchingWeb));

        let mut web_citations = Vec::new();
        let research = {
            // Translate the research engine's textual progress into UI signals:
            // the first "Reading source …" line flips the phase to
            // ReadingSources, and every line is forwarded verbatim as a Note so
            // the status label can show "Reading source 2/5: …".
            let mut announced_reading = false;
            let mut on_progress = |msg: &str| {
                if !announced_reading && msg.starts_with("Reading source") {
                    announced_reading = true;
                    on_event(AskStreamEvent::Phase(AskPhase::ReadingSources));
                }
                on_event(AskStreamEvent::Note(msg));
            };
            let engine = crate::ai::web_research::WebResearchEngine::new(llm.as_ref(), browser);
            // The cleaned question is both the "title" (what to answer) and the
            // seed text (what to search around) here — a Chat question has no
            // separate page body to draw on.
            engine
                .research_cancellable(question, question, cancel.as_deref(), &mut on_progress)
                .await
        };

        match research {
            Ok(result) => {
                on_event(AskStreamEvent::Phase(AskPhase::Generating));
                emit_guarded_web_section(llm.as_ref(), question, &result, &cancel, on_event).await;
                web_citations = result.citations;
            }
            // A cancelled web arm is a deliberate Stop, not a failure — stay
            // silent rather than scaring the user with an error they caused.
            Err(_) if cancel_requested(&cancel) => {}
            Err(e) => on_event(AskStreamEvent::Delta(&describe_web_failure(&e.to_string()))),
        }

        Ok(AskStreamOutcome {
            sources: notes_sources,
            trailing_message: None,
            web_citations,
            library_sources: Vec::new(),
        })
    }

    /// Stream the shared "From your notes" arm (Part 1 of the two-part flows):
    /// emit the header, run gated hybrid retrieval, then buffer the notes-only
    /// answer for capability/language checks. Received characters drive progress
    /// notes; reasoning remains hidden. Return the sources the model cited.
    ///
    /// Extracted so [`Self::ask_stream_with_web_using`] and
    /// [`Self::ask_stream_with_deep_research_using`] produce an identical notes
    /// section — the only thing that differs between "research on the web" and
    /// "deep research" is the Part 2 engine, and duplicating ~60 lines of
    /// streaming/`<think>`-handling to say that would be a maintenance trap.
    async fn stream_notes_arm(
        &self,
        db: &crate::db::Database,
        llm: &dyn LlmProvider,
        question: &str,
        graph_id: Option<&str>,
        cancel: &Option<Arc<std::sync::atomic::AtomicBool>>,
        on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
    ) -> Result<Vec<Source>> {
        // The header is answer text, streamed first so the reader immediately
        // sees the two-part structure forming.
        on_event(AskStreamEvent::Delta("## From your notes\n\n"));
        on_event(AskStreamEvent::Phase(AskPhase::Retrieving));

        let notes_request = self
            .build_notes_only_request(db, llm, question, graph_id)
            .await?;

        let mut notes_sources = Vec::new();
        match notes_request {
            // Gate rejected everything: be honest about the empty result rather
            // than letting the model paper over it with general knowledge —
            // that's what Part 2 is for.
            None => on_event(AskStreamEvent::Delta(
                "I couldn't find anything about this in your notes.",
            )),
            Some(request) => {
                on_event(AskStreamEvent::Phase(AskPhase::ProcessingPrompt));
                let options = crate::ai::traits::CompletionOptions {
                    max_tokens: Some(request.output_tokens as u32),
                    cancel: cancel.clone(),
                    ..Default::default()
                };
                let mut filter = crate::ai::reasoning::ThinkStreamFilter::new();
                let mut phase = AskPhase::ProcessingPrompt;
                let mut progress = BufferedGenerationProgress::default();
                {
                    let mut on_token = |piece: &str| match filter.push(piece) {
                        crate::ai::reasoning::StreamStep::Answer(delta) => {
                            if phase != AskPhase::Generating {
                                phase = AskPhase::Generating;
                                on_event(AskStreamEvent::Phase(AskPhase::Generating));
                            }
                            // The notes arm is a supporting section in a web
                            // research answer. Buffer it so capability
                            // disclaimers ("I can't browse the web") can be
                            // replaced before they reach the transcript.
                            progress.record(&delta, on_event);
                        }
                        crate::ai::reasoning::StreamStep::Thinking => {
                            if phase != AskPhase::Thinking {
                                phase = AskPhase::Thinking;
                                on_event(AskStreamEvent::Phase(AskPhase::Thinking));
                            }
                        }
                        crate::ai::reasoning::StreamStep::Idle => {}
                    };
                    llm.complete_stream(&request.messages, &options, &mut on_token)
                        .await?;
                }
                match filter.finish() {
                    crate::ai::reasoning::ThinkStripResult::Answer(answer) => {
                        let answer = sanitize_notes_research_answer(question, &answer);
                        let answer =
                            if crate::ai::language::expects_english(question, std::iter::empty()) {
                                if crate::ai::language::has_language_drift(&answer) {
                                    on_event(AskStreamEvent::Note(
                                        "Translating the response into English…",
                                    ));
                                }
                                crate::ai::language::repair_english_answer(llm, &answer, &options)
                                    .await
                            } else {
                                answer
                            };
                        if !answer.is_empty() {
                            on_event(AskStreamEvent::Delta(&answer));
                        }
                        notes_sources = build_sources(&request.entries, &answer);
                    }
                    // Reasoning models can burn their whole budget thinking; show
                    // the standard placeholder instead of a blank notes section.
                    crate::ai::reasoning::ThinkStripResult::ReasoningOnly => on_event(
                        AskStreamEvent::Delta(crate::ai::reasoning::REASONING_ONLY_MESSAGE),
                    ),
                }
            }
        }
        Ok(notes_sources)
    }

    /// The two-part "notes + Deep Research" answer: the same "From your notes"
    /// section as [`Self::ask_stream_with_web`], followed by a "From the web"
    /// section produced by the multi-round [`crate::research::DeepResearchEngine`]
    /// instead of the single-round web-research pass.
    ///
    /// It intentionally shares the notes arm, the `AskStreamOutcome` shape, and
    /// the `render_web_section`/`describe_web_failure` rendering with the
    /// single-round flow, so the UI renders a Deep Research answer with no new
    /// rendering path. The one real difference — the multi-round loop — is
    /// confined to Part 2, and its finer-grained phases (planning, assessing,
    /// refining, synthesizing) are surfaced through the extra [`AskPhase`]
    /// variants.
    #[allow(clippy::too_many_arguments)]
    pub async fn ask_stream_with_deep_research(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        config: &crate::research::ResearchConfig,
        history: &[ChatTurn],
        cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
        on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
    ) -> Result<AskStreamOutcome> {
        let browser = crate::scraping::HttpBrowserDriver::new();
        self.ask_stream_with_deep_research_using(
            db, question, graph_id, config, history, &browser, cancel, on_event,
        )
        .await
    }

    /// [`Self::ask_stream_with_deep_research`] with an injected browser, so tests
    /// can drive the Deep Research arm from canned engine responses and pages
    /// instead of the live network.
    #[allow(clippy::too_many_arguments)]
    pub async fn ask_stream_with_deep_research_using(
        &self,
        db: &crate::db::Database,
        question: &str,
        graph_id: Option<&str>,
        config: &crate::research::ResearchConfig,
        history: &[ChatTurn],
        browser: &dyn crate::scraping::browser::BrowserDriver,
        cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
        on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
    ) -> Result<AskStreamOutcome> {
        let llm = self
            .llm
            .as_ref()
            .ok_or_else(|| CoreError::Other("LLM not initialized".to_string()))?;

        // ── Part 1: From your notes (shared) ────────────────────────────────
        let notes_sources = self
            .stream_notes_arm(db, llm.as_ref(), question, graph_id, &cancel, on_event)
            .await?;

        // A Stop during the notes arm means the user doesn't want the web pass
        // either — return what we have without starting it.
        if cancel_requested(&cancel) {
            return Ok(AskStreamOutcome {
                sources: notes_sources,
                trailing_message: None,
                web_citations: Vec::new(),
                library_sources: Vec::new(),
            });
        }

        // ── Part 2: From the web (multi-round Deep Research) ─────────────────
        on_event(AskStreamEvent::Delta("\n\n## From the web\n\n"));

        // Every research step is a model call about the user's question, and a
        // follow-up is only answerable against the turns before it: "can you
        // flash a global OS image onto it?" names no subject of its own. Give
        // the loop the same transcript the notes arm gets, so planning, source
        // selection and synthesis can all resolve what "it" refers to.
        // `budget::complete` drops the oldest turns first when a step does not
        // fit, so a long conversation costs relevance, never a hard failure.
        let thread = ask_budget::research_history(llm.as_ref(), history);
        let mut web_citations = Vec::new();
        let research = {
            // The agent emits structured phase/note progress; map its phases
            // onto the ask flow's phases and forward its notes verbatim so the
            // status label shows the live per-source / per-round play-by-play.
            let mut on_progress = |progress: crate::research::ResearchProgress| match progress {
                crate::research::ResearchProgress::Phase(phase) => {
                    on_event(AskStreamEvent::Phase(map_research_phase(phase)));
                }
                crate::research::ResearchProgress::Note(note) => {
                    on_event(AskStreamEvent::Note(note));
                }
            };
            let engine = crate::research::DeepResearchEngine::new(llm.as_ref(), browser, config)
                .with_history(&thread);
            engine
                .research_cancellable(question, cancel.clone(), &mut on_progress)
                .await
        };

        match research {
            Ok(result) => {
                // Rendering the finished result is the answer-text phase, same
                // as the single-round flow.
                on_event(AskStreamEvent::Phase(AskPhase::Generating));
                emit_guarded_web_section(llm.as_ref(), question, &result, &cancel, on_event).await;
                web_citations = result.citations;
            }
            // A cancelled arm is a deliberate Stop, not a failure — stay silent.
            Err(_) if cancel_requested(&cancel) => {}
            Err(e) => on_event(AskStreamEvent::Delta(&describe_web_failure(&e.to_string()))),
        }

        Ok(AskStreamOutcome {
            sources: notes_sources,
            trailing_message: None,
            web_citations,
            library_sources: Vec::new(),
        })
    }
    /// prompt assembly — kept in one place so the blocking and streaming paths
    /// can never drift apart.
    async fn build_ask_request(
        &self,
        db: &crate::db::Database,
        llm: &dyn LlmProvider,
        question: &str,
        graph_id: Option<&str>,
        history: &[ChatTurn],
    ) -> Result<AskRequest> {
        // Reasoning models need more room: they spend tokens thinking *before*
        // answering, so reserve a larger output budget (which also shrinks the
        // retrieved-context budget symmetrically, keeping prompt + output
        // inside n_ctx).
        let reserved_output = if llm.supports_thinking() {
            ASK_THINKING_OUTPUT_TOKENS
        } else {
            ASK_RESERVED_OUTPUT_TOKENS
        };
        let budget = ask_context_budget_with(Some(self.ask_context_window(llm)), reserved_output);

        // Retrieval can't infer the missing anchors in follow-ups like
        // "it/that" or "the drive", so search those under the prior exchange
        // too instead of relying only on the new wording.
        let retrieval_query = conversation::resolve_retrieval_query(question, history);

        let mut hits = self
            .hybrid_search(db, &retrieval_query, ASK_TOP_K, graph_id)
            .await
            .unwrap_or_default();

        // Choose the prompt regime outside the model (HIGH 5) from the gated
        // hits, so it answers a single clear instruction instead of branching.
        // An explicit "answer from your own knowledge" in the question
        // overrides the retrieval-derived regime.
        let mode = choose_answer_mode_for(question, &hits);

        // The transcript and the retrieved notes share one context window, so
        // the notes budget is reduced by whatever the transcript will occupy.
        // Filling notes to the whole budget and *then* prepending history
        // overspends `n_ctx` by exactly the size of the conversation — which
        // grows silently as a thread gets longer, so it would surface as a
        // model that inexplicably degrades the more you talk to it.
        let history_tokens = conversation::history_budget(budget);
        let notes_budget = budget.saturating_sub(history_tokens);

        // In General mode we deliberately include no context at all — nothing
        // relevant was retrieved, so any notes would only contaminate a
        // general answer.
        let entries = if mode == AnswerMode::General {
            Vec::new()
        } else {
            self.expand_hits(db, &mut hits);
            retrieval::assemble_within_budget(&hits, notes_budget)
        };

        self.fit_ask_request(
            llm,
            question,
            history,
            entries,
            reserved_output,
            |context| build_system_prompt(context, mode),
        )
        .await
    }

    /// Planning for the "From your notes" arm of the two-part research flow:
    /// the same hybrid retrieval and gating as [`Self::build_ask_request`], but
    /// it returns `Ok(None)` when the relevance gate rejected everything,
    /// instead of falling back to a general-knowledge answer. That difference
    /// is the whole point of the split — Part 1 must speak *only* to what the
    /// user's own notes contain (and honestly admit when that's nothing),
    /// because here it is Part 2's live web pass, not the model's training
    /// data, that covers the outside world.
    async fn build_notes_only_request(
        &self,
        db: &crate::db::Database,
        llm: &dyn LlmProvider,
        question: &str,
        graph_id: Option<&str>,
    ) -> Result<Option<AskRequest>> {
        let reserved_output = if llm.supports_thinking() {
            ASK_THINKING_OUTPUT_TOKENS
        } else {
            ASK_RESERVED_OUTPUT_TOKENS
        };
        let budget = ask_context_budget_with(Some(self.ask_context_window(llm)), reserved_output);

        let mut hits = self
            .hybrid_search(db, question, ASK_TOP_K, graph_id)
            .await
            .unwrap_or_default();

        // General mode == nothing relevant survived the gate. Signal "no notes"
        // to the caller rather than assembling an empty, general-knowledge
        // prompt.
        if choose_answer_mode(&hits) == AnswerMode::General {
            return Ok(None);
        }

        self.expand_hits(db, &mut hits);
        let entries = retrieval::assemble_within_budget(&hits, budget);
        self.fit_ask_request(
            llm,
            question,
            &[],
            entries,
            reserved_output,
            build_notes_only_system_prompt,
        )
        .await
        .map(Some)
    }

    /// Get the graph registry (read access).
    pub async fn registry(&self) -> tokio::sync::RwLockReadGuard<'_, GraphRegistry> {
        self.registry.read().await
    }

    /// Get the graph registry (write access).
    pub async fn registry_mut(&self) -> tokio::sync::RwLockWriteGuard<'_, GraphRegistry> {
        self.registry.write().await
    }

    /// Get current config.
    pub fn config(&self) -> &AiConfig {
        &self.config
    }
}

/// Health status of the knowledge engine.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthStatus {
    pub enabled: bool,
    pub llm_available: bool,
    /// A configured embedding provider, not a claim that native weights are
    /// resident. Deferred native load failures are returned by embedding calls.
    pub embedder_available: bool,
    pub vector_store_available: bool,
    pub vector_count: usize,
    pub mode: AiMode,
    /// Why the embedded chat model failed to load, when it did.
    ///
    /// Lets the UI say what actually went wrong — typically that the model
    /// does not fit in available VRAM — instead of "AI engine not ready",
    /// which gives the reader nothing to act on.
    #[serde(default)]
    pub llm_load_error: Option<String>,
    #[serde(default)]
    pub runtime_warnings: Vec<String>,
    #[serde(default)]
    pub runtime_recovery: Vec<model_runtime::recovery::BlockedModel>,
}

/// Indexing coverage for a graph, for the Chat empty-index banner and
/// post-index confirmation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct IndexStatus {
    /// Vectors stored for this graph.
    pub indexed_chunks: usize,
    /// Total blocks in the graph's DB.
    pub total_blocks: usize,
    /// Pages edited since their last index that are awaiting a background
    /// vector refresh — lets Chat show "N pages pending" instead of implying
    /// the index is perfectly current.
    pub pending_pages: usize,
    /// Whether an embedder + vector store are configured (indexing can be
    /// requested). Local weights load on demand and may report a load error.
    pub embedder_ready: bool,
    /// Whether the LLM is ready for chat.
    pub llm_ready: bool,
    /// GPU/CPU status of the local LLM, when it can report one (embedded
    /// local provider only). Lets Chat warn the user when inference silently
    /// fell back to CPU — a 5–10× slowdown that otherwise looks like a hang.
    /// `None` for remote providers or when no LLM is loaded.
    pub accelerator: Option<crate::ai::traits::AcceleratorStatus>,
    /// Recent native admission/worker warnings, without prompts or note content.
    #[serde(default)]
    pub runtime_warnings: Vec<String>,
    #[serde(default)]
    pub runtime_recovery: Vec<model_runtime::recovery::BlockedModel>,
}

/// How many hits `ask` retrieves before context assembly.
const ASK_TOP_K: usize = 10;
/// Candidate pool fetched per retrieval arm before fusion. Deep enough that
/// semantic-only synonym matches aren't crowded out by two-arm overlaps;
/// trivial cost at graph scale.
const HYBRID_CANDIDATE_POOL: usize = 80;
/// Reserved final-result slots for top dense-only (semantic synonym)
/// candidates that only the vector arm found, so fusion's overlap bias can't
/// evict them.
const DENSE_ONLY_RESERVED: usize = 3;
/// Reserved final-result slots for the very top fused (RRF) hits, so a
/// rank-#1 non-journal is never dropped by temporal reordering + truncation.
const TOP_RRF_RESERVED: usize = 3;
/// Tokens reserved for the model's answer. Also used as the `ask`
/// completion's `max_tokens`, so prompt + output can never exceed `n_ctx`.
const ASK_RESERVED_OUTPUT_TOKENS: usize = 1024;
/// Larger output reservation for reasoning ("thinking") models: they spend
/// tokens on a `<think>` chain-of-thought *before* the answer, so a 1024-token
/// budget can be entirely consumed reasoning (observed: an 8B Qwen3 model used
/// its whole budget thinking and never answered). Reserving more here also
/// shrinks the retrieved-context budget symmetrically, so prompt + output
/// still fit inside `n_ctx`.
const ASK_THINKING_OUTPUT_TOKENS: usize = 2048;
/// Tokens reserved for the fixed prompt scaffolding (system-prompt template,
/// the user's question, chat-template control tokens, and per-line
/// formatting) that sits outside the retrieved-context budget. Generous on
/// purpose — `estimate_tokens` (chars/4) under-counts real tokenization.
const ASK_PROMPT_OVERHEAD_TOKENS: usize = 1024;
/// Floor for the retrieved-context budget so a tiny window still gets *some*
/// context rather than none.
const ASK_MIN_CONTEXT_BUDGET_TOKENS: usize = 512;
/// Retrieved-context budget used when the LLM can't report its context
/// window (most remote providers). Deliberately conservative — the embedded
/// llama.cpp default window is only 4096 and it hard-errors on overflow.
const ASK_DEFAULT_CONTEXT_BUDGET_TOKENS: usize = 2048;

/// Model-aware retrieved-context budget: `n_ctx − prompt_overhead −
/// reserved_output`, floored, or a conservative default when the window is
/// unknown. Keeps the assembled prompt from overflowing the model's context
/// window (embedded llama.cpp hard-errors once prompt tokens reach `n_ctx`).
/// The explicit `reserved_output` lets a reasoning model (which needs a larger
/// output allowance) still leave the retrieved context small enough that
/// prompt + output fit inside `n_ctx`.
fn ask_context_budget_with(context_window: Option<usize>, reserved_output: usize) -> usize {
    match context_window {
        Some(n_ctx) => n_ctx
            .saturating_sub(ASK_PROMPT_OVERHEAD_TOKENS)
            .saturating_sub(reserved_output)
            .max(ASK_MIN_CONTEXT_BUDGET_TOKENS),
        None => ASK_DEFAULT_CONTEXT_BUDGET_TOKENS,
    }
}

/// Minimum cosine similarity for a *dense-only* hit to be considered relevant
/// enough to enter the prompt. Below this, a nearest-neighbour is just the
/// closest of an irrelevant bunch and would only contaminate a general answer
/// (HIGH 5).
///
/// This is retained purely as an absolute *sanity backstop* — clearing it is
/// necessary but NOT sufficient. The primary discriminator is the relative
/// margin below, because every embedding model has a different baseline
/// similarity and the user can switch models freely, so no fixed absolute
/// floor is correct across models. Set `GRAFIUM_LOG_COSINES=1` to log observed
/// cosines (see [`KnowledgeEngine::hybrid_search`]) for re-calibration.
const ASK_SIMILARITY_FLOOR: f32 = 0.25;
/// Cosine at/above which a dense hit is treated as strong evidence, enough to
/// answer purely from notes rather than a cautious blend.
const ASK_STRONG_SIMILARITY: f32 = 0.6;

/// Primary dense-relevance discriminator: how far the best candidate cosine
/// must stand above the candidate *median* for the dense arm to be considered
/// to carry real signal. When a query's answer is genuinely present, the top
/// hit stands well clear of the pack; when it isn't, every candidate bunches
/// at the model's baseline similarity and the margin collapses. Measuring the
/// spread relative to the model's own distribution makes this model-agnostic
/// where a fixed absolute floor is brittle.
///
/// Calibrated 2026-09 against the user's real 8,288-chunk index with
/// **Qwen3-Embedding-0.6B** (via `GRAFIUM_LOG_COSINES`):
///
/// | query                        | top   | ~median | margin | verdict |
/// |------------------------------|-------|---------|--------|---------|
/// | what is a fresco             | 0.777 | ~0.51   | 0.27   | signal  |
/// | what does meticulous mean    | 0.791 | ~0.56   | 0.23   | signal  |
/// | explain how mutexes work     | 0.421 | ~0.40   | 0.02   | noise   |
///
/// 0.10 sits an order of magnitude below observed real signal (0.23–0.27) and
/// well above pure noise (0.02). Re-derive when the embedding model changes:
///   `GRAFIUM_LOG_COSINES=1 CHAT_E2E_QUERIES="q1|q2" cargo run -p grafium-core \
///     --release --features llm-local --example chat_e2e -- <graph> <data>`
const ASK_DENSE_RELATIVE_MARGIN: f32 = 0.10;

/// Decide whether the dense arm carries real signal for this query, from the
/// distribution of *all* its candidate cosines. Returns true only when the
/// best candidate both clears the absolute sanity floor and stands at least
/// [`ASK_DENSE_RELATIVE_MARGIN`] above the candidate median. On a query whose
/// answer isn't in the graph, the candidates bunch at the model's baseline,
/// the margin collapses, and this returns false → the dense arm contributes no
/// evidence and the answer falls back to general knowledge.
///
/// Degenerate cases are handled without panicking or dividing by zero: an
/// empty candidate set is "no signal"; a single candidate (or an all-identical
/// pack) has a zero margin and is likewise treated as no signal, since nothing
/// stands out from the pack.
fn dense_arm_has_signal(cosines: &[f32]) -> bool {
    let mut sorted: Vec<f32> = cosines.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let Some(&top) = sorted.last() else {
        return false;
    };
    if top < ASK_SIMILARITY_FLOOR {
        return false;
    }
    let n = sorted.len();
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    top - median >= ASK_DENSE_RELATIVE_MARGIN
}

/// Relevance gate for a single hit. A hit is admissible evidence only if it is
/// genuinely on-topic:
///
/// - A **dense** hit must clear the cosine similarity floor *and* the dense arm
///   as a whole must carry signal (`dense_has_signal`, computed once per query
///   from the candidate distribution). This is what keeps a general question
///   whose answer isn't in the graph — where every candidate clusters at the
///   model's baseline similarity — from admitting the least-irrelevant note.
/// - A **lexical** (BM25) hit must match at least one *salient* query term —
///   a non-stopword content word. This is the fix for HIGH 5: BM25 happily
///   matches common filler ("work", "how", "explain"), so a bare `hit.lexical`
///   is NOT evidence. Requiring a salient-term overlap means a general
///   question like "explain how mutexes work" — whose only salient term is
///   "mutexes" — retrieves nothing from a graph that never mentions mutexes.
///
/// The empty-index BM25-only path is preserved: those hits are still lexical
/// and still pass as long as they match a salient term (they do, because the
/// sparse arm is itself built from the salient terms).
fn passes_relevance_gate(
    hit: &RetrievedHit,
    salient_terms: &[String],
    dense_has_signal: bool,
) -> bool {
    if hit.lexical {
        return content_matches_salient_term(&hit.content, salient_terms);
    }
    dense_has_signal && matches!(hit.cosine, Some(c) if c >= ASK_SIMILARITY_FLOOR)
}

/// True if `content` contains at least one of the `salient_terms`, matched
/// prefix-first to approximate the FTS `porter`/prefix (`*`) tokenizer (so
/// "painted" satisfies the salient term "paint"). An empty salient set never
/// matches — a question with no content terms has no lexical evidence.
fn content_matches_salient_term(content: &str, salient_terms: &[String]) -> bool {
    if salient_terms.is_empty() {
        return false;
    }
    let lower = content.to_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .any(|tok| {
            salient_terms.iter().any(|term| {
                // Prefix match in either direction covers light stemming:
                // note "painted" vs query "paint", note "run" vs query
                // "running". Guard the reverse direction against trivially
                // short tokens so a two-letter word can't match everything.
                tok.starts_with(term.as_str()) || (term.starts_with(tok) && tok.len() >= 3)
            })
        })
}

/// Prompt regime chosen *outside* the model, so a small local model follows a
/// single unambiguous instruction instead of branching through a conditional
/// tree it tends to blur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnswerMode {
    /// No relevant notes — answer purely from general knowledge.
    General,
    /// Strong note evidence — answer from the notes and cite them.
    Notes,
    /// Only weak/partial note evidence — allow blending, kept clearly
    /// separated and labelled.
    Blend,
}

/// Decide the answering regime for a real user question, letting an explicit
/// instruction from the user outrank the retrieval scores.
///
/// [`choose_answer_mode`] looks only at what was retrieved, which is right
/// when the question is a genuine query about the graph. But it made Chat
/// refuse a direct request: because some note matched, "based on your
/// knowledge that you don't have in my notes" was answered under the notes
/// regime, which instructs the model to answer from the notes and say plainly
/// when they don't cover the question — so it replied "I do not have knowledge
/// outside of the notes provided." The user asked for general knowledge and
/// was told it didn't exist.
///
/// Retrieval confidence is a guess about intent; the words the user typed are
/// a statement of it, so the statement wins.
fn choose_answer_mode_for(question: &str, hits: &[RetrievedHit]) -> AnswerMode {
    if research_intent::wants_general_knowledge(question) {
        return AnswerMode::General;
    }
    choose_answer_mode(hits)
}

/// Decide the prompt regime from the gated hits. Empty → General. Any strong
/// hit (a term match or a high-cosine semantic match) → Notes. Otherwise only
/// weak semantic matches survived the gate → Blend.
fn choose_answer_mode(hits: &[RetrievedHit]) -> AnswerMode {
    if hits.is_empty() {
        return AnswerMode::General;
    }
    let strong = hits
        .iter()
        .any(|h| h.lexical || matches!(h.cosine, Some(c) if c >= ASK_STRONG_SIMILARITY));
    if strong {
        AnswerMode::Notes
    } else {
        AnswerMode::Blend
    }
}

/// Parse the set of `[N]` citation markers the model actually used, so the UI
/// shows only sources that informed the answer rather than everything
/// retrieved (HIGH 5). Pure manual scan — no regex dependency.
fn parse_cited_indices(answer: &str) -> std::collections::HashSet<usize> {
    let mut out = std::collections::HashSet::new();
    let bytes = answer.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n {
        if bytes[i] == b'[' {
            let mut j = i + 1;
            while j < n && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j < n && bytes[j] == b']' {
                if let Ok(num) = answer[i + 1..j].parse::<usize>() {
                    out.insert(num);
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// A structured citation returned alongside an answer so the UI can render
/// which notes were used and navigate to them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Source {
    /// The `[N]` citation marker used in the context and answer.
    pub index: usize,
    pub page_id: String,
    pub page_title: String,
    pub block_id: String,
    /// ISO `YYYY-MM-DD` date when known (journal date or block created_at).
    pub date: Option<String>,
}

/// A blended answer plus the structured sources that informed it.
#[derive(Debug, Clone)]
pub struct AskResponse {
    pub answer: String,
    pub sources: Vec<Source>,
}

/// Fully-planned inputs for a single `ask`, shared by the blocking and
/// streaming paths (see [`KnowledgeEngine::build_ask_request`]).
struct AskRequest {
    messages: Vec<crate::ai::traits::ChatMessage>,
    entries: Vec<ContextEntry>,
    /// Output-token allowance for this request (larger for reasoning models).
    output_tokens: usize,
}

/// A coarse phase of answering a question, emitted so the UI can show *what*
/// the model is doing right now (and, crucially, whether it's genuinely
/// working) instead of an undifferentiated spinner. Every phase is driven by a
/// real backend transition — never a timer — so a stalled or failed generation
/// stops reporting progress rather than lying.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskPhase {
    /// Hybrid retrieval (BM25 + vector) is running. Fast (~250ms).
    Retrieving,
    /// The prompt has been assembled and handed to the model; it's processing
    /// the prompt (tokenize + eval) but hasn't emitted any output yet. This is
    /// the phase that grows slow with a large retrieved context and, without a
    /// label, is indistinguishable from a hang.
    ProcessingPrompt,
    /// The model is reasoning inside a `<think>` block — no answer text will
    /// appear yet, and the raw chain-of-thought is never forwarded.
    Thinking,
    /// Real answer tokens are streaming.
    Generating,
    /// A live web-research pass is running its planned searches — only in the
    /// two-part "research on the web" flow ([`KnowledgeEngine::ask_stream_with_web`]).
    /// Distinct from `Retrieving`, which is the *local* notes search; this one
    /// is hitting the open internet.
    SearchingWeb,
    /// The web-research pass has chosen its sources and is fetching and reading
    /// them (the slowest part of a research run, gated by network latency).
    ReadingSources,
    /// Deep Research is planning its search queries from the question (the
    /// opening LLM step of the multi-round agentic loop,
    /// [`KnowledgeEngine::ask_stream_with_deep_research`]).
    Planning,
    /// Deep Research is judging whether the sources gathered so far are enough
    /// to answer the question — the step that decides whether to loop again.
    Assessing,
    /// Deep Research found the material insufficient and is proposing better
    /// queries to fill the gap before searching again.
    Refining,
    /// Deep Research has enough and is writing the final cited answer.
    Synthesizing,
}

impl AskPhase {
    /// Stable lowercase identifier for the UI/event wire format.
    pub fn as_str(self) -> &'static str {
        match self {
            AskPhase::Retrieving => "retrieving",
            AskPhase::ProcessingPrompt => "processing_prompt",
            AskPhase::Thinking => "thinking",
            AskPhase::Generating => "generating",
            AskPhase::SearchingWeb => "searching_web",
            AskPhase::ReadingSources => "reading_sources",
            AskPhase::Planning => "planning",
            AskPhase::Assessing => "assessing",
            AskPhase::Refining => "refining",
            AskPhase::Synthesizing => "synthesizing",
        }
    }
}

/// An event emitted while streaming an answer via
/// [`KnowledgeEngine::ask_stream`].
pub enum AskStreamEvent<'a> {
    /// The answering phase changed — the UI should update its status label.
    /// Emitted only on genuine transitions (deduplicated), so its arrival is
    /// itself evidence the backend is alive.
    Phase(AskPhase),
    /// A chunk of answer text to append in the UI.
    Delta(&'a str),
    /// Model-provided reasoning for transient display, never answer/history data.
    Reasoning(&'a str),
    /// A human-readable progress note for the *current* phase — e.g.
    /// "Reading source 2/5: …" during a web-research pass. Unlike `Phase` (a
    /// coarse, machine-readable state) a `Note` carries transient detail the UI
    /// can show verbatim under the status label and then discard. It is never
    /// part of the answer text, so dropping it loses nothing but the live
    /// play-by-play.
    Note(&'a str),
}

/// Result of a streamed answer once generation finishes.
pub struct AskStreamOutcome {
    /// Sources the model actually cited (empty for a general answer).
    pub sources: Vec<Source>,
    /// A message to display *in place of* an answer when the model produced
    /// only reasoning and never answered — `None` for a normal answer.
    pub trailing_message: Option<String>,
    /// Web sources cited by the "From the web" section, when the two-part
    /// research flow ran ([`KnowledgeEngine::ask_stream_with_web`]). Empty for
    /// an ordinary graph-only answer, so existing callers are unaffected.
    pub web_citations: Vec<crate::ai::web_research::Citation>,
    /// Private Library sources cited by a Library-context answer.
    pub library_sources: Vec<crate::library_index::LibrarySource>,
}

/// Build the cited-sources list for an answer: only entries whose `[N]` marker
/// the model actually referenced (HIGH 5). General/reasoning-only answers cite
/// nothing and so carry no sources.
fn build_sources(entries: &[ContextEntry], answer: &str) -> Vec<Source> {
    let cited = parse_cited_indices(answer);
    entries
        .iter()
        .filter(|e| cited.contains(&e.index))
        .map(|e| Source {
            index: e.index,
            page_id: e.page_id.clone(),
            page_title: e.page_title.clone(),
            block_id: e.block_id.clone(),
            // Only a defensible *event* date is surfaced to the UI chip; a
            // note's saved/imported timestamp is never presented as when the
            // event happened (HIGH 4).
            date: e.date_ms.map(retrieval::format_date_ms),
        })
        .collect()
}

fn build_library_sources(
    entries: &[ContextEntry],
    answer: &str,
) -> Vec<crate::library_index::LibrarySource> {
    let cited = parse_cited_indices(answer);
    entries
        .iter()
        .filter(|e| cited.contains(&e.index))
        .filter_map(|e| {
            serde_json::from_str::<crate::library_index::LibrarySource>(&e.block_id).ok()
        })
        .collect()
}

/// Render assembled context entries into numbered, dated prompt lines. The
/// date label distinguishes a defensible *event* date (a journal date or an
/// explicit date written in the note) from a mere "note saved" timestamp, so
/// the model never reports an import time as when something happened (HIGH 4):
/// - journal event date → `[N] 2026-03-14 (journal) — from "Title":`
/// - explicit in-note date → `[N] 2026-03-14 (dated in note) — from "Title":`
/// - only a saved timestamp → `[N] note saved 2026-03-14; event date unknown — from "Title":`
/// - nothing → `[N] undated — from "Title":`
fn build_context_block(entries: &[ContextEntry]) -> String {
    let mut out = String::new();
    for e in entries {
        let label = match (e.date_ms, e.note_created_ms) {
            (Some(ms), _) if e.is_journal => {
                format!("{} (journal)", retrieval::format_date_ms(ms))
            }
            (Some(ms), _) => format!("{} (dated in note)", retrieval::format_date_ms(ms)),
            (None, Some(created)) => format!(
                "note saved {}; event date unknown",
                retrieval::format_date_ms(created)
            ),
            (None, None) => "undated".to_string(),
        };
        out.push_str(&format!(
            "[{}] {} — from \"{}\":\n{}\n\n",
            e.index,
            label,
            crate::ai::truncate_to_char_boundary(&e.page_title, 512),
            e.text
        ));
    }
    out.trim_end().to_string()
}

/// Whether a cancellation flag (if any) has been tripped. Mirrors the check
/// the web-research engine makes internally, so the two-part flow can decide
/// between arms whether the user has asked to stop.
fn cancel_requested(cancel: &Option<Arc<std::sync::atomic::AtomicBool>>) -> bool {
    cancel
        .as_ref()
        .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed))
}

/// System prompt for the "From your notes" arm of the two-part research flow.
/// Unlike [`build_system_prompt`]'s Blend/General regimes — which are allowed
/// to reach for general knowledge — this one forbids it outright: Part 1
/// answers *only* from the retrieved notes and admits when they don't cover the
/// question, because the companion "From the web" section is what supplies
/// outside information in this flow. Keeping the two strictly separate is what
/// makes the split honest rather than two overlapping general answers.
fn build_notes_only_system_prompt(context_block: &str) -> String {
    format!(
        "You are Grafium's assistant answering STRICTLY from the user's own notes below — their \
personal writing and journal entries. Use ONLY these notes; do NOT add anything from your general \
knowledge in this section (a separate web-research section handles outside information). Cite each \
claim with its [N] marker.\n\
- This section is ONLY for relevant facts found in the user's notes. Do not discuss your abilities, \
limitations, lack of tools, inability to browse, inability to implement code, or what the separate \
web-research section can/cannot do.\n\
- For \"when\" / temporal questions, use only explicit dates from the cited notes. A line that \
says \"note saved …; event date unknown\" is not an event date — don't treat it as one.\n\
- Never invent citations or dates. If these notes don't contain concrete facts that answer the \
user's domain question, say exactly: \"I didn't find an answer in your notes.\" and stop — do not \
guess.\n\n\
The user's notes (each prefixed with its [N] citation marker and date):\n\n{context_block}\n\n{}",
        crate::ai::ANSWER_LANGUAGE_RULE
    )
}

fn sanitize_notes_research_answer(_question: &str, answer: &str) -> String {
    let trimmed = answer.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == "I didn't find an answer in your notes." {
        return trimmed.to_string();
    }
    if !looks_like_notes_capability_refusal(trimmed)
        && (crate::ai::language::is_english_refusal(trimmed)
            || crate::ai::language::is_chinese_refusal(trimmed))
    {
        return trimmed.to_string();
    }
    if looks_like_notes_capability_refusal(trimmed)
        || trimmed.to_lowercase().contains("[n]")
        || parse_cited_indices(trimmed).is_empty()
    {
        "I didn't find an answer in your notes.".to_string()
    } else {
        trimmed.to_string()
    }
}

fn looks_like_notes_capability_refusal(answer: &str) -> bool {
    let lower = answer.to_lowercase();
    let limitation = [
        "cannot",
        "can't",
        "do not have access",
        "don't have access",
        "outside the scope",
        "limited strictly",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
    limitation
        && [
            "external research",
            "external tools",
            "web",
            "internet",
            "implement",
            "current function",
            "current role",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
}

/// Turns a web-research failure into something the user can act on.
///
/// A raw error was being shown verbatim, so a routine throttle appeared as a
/// wall of URL and HTTP status. Rate limiting in particular is both the most
/// common failure and the most recoverable — a research run fires several
/// queries back to back, which is the exact burst engines throttle — so it is
/// worth saying plainly that waiting will fix it, rather than implying
/// something is broken.
/// Map a [`crate::research::ResearchPhase`] onto the ask flow's [`AskPhase`] so
/// a Deep Research run drives the same status label as an ordinary answer. The
/// three loop-specific phases (assessing, refining, and the planning step) have
/// dedicated `AskPhase` variants; search and read reuse the existing web-flow
/// phases so the two flows look identical when they overlap.
fn map_research_phase(phase: crate::research::ResearchPhase) -> AskPhase {
    match phase {
        crate::research::ResearchPhase::Planning => AskPhase::Planning,
        crate::research::ResearchPhase::Searching => AskPhase::SearchingWeb,
        crate::research::ResearchPhase::Reading => AskPhase::ReadingSources,
        crate::research::ResearchPhase::Assessing => AskPhase::Assessing,
        crate::research::ResearchPhase::Refining => AskPhase::Refining,
        crate::research::ResearchPhase::Synthesizing => AskPhase::Synthesizing,
    }
}

fn describe_web_failure(error: &str) -> String {
    let rate_limited = error.contains("429") || error.to_lowercase().contains("too many requests");
    if rate_limited {
        "I couldn't search the web just now — the search engine is rate-limiting requests \
         (too many searches in a short time). This usually clears within a minute or two; \
         your notes answer above is unaffected."
            .to_string()
    } else {
        format!(
            "I couldn't complete the web research just now ({error}). Your notes answer above is \
             unaffected — you can try again."
        )
    }
}

#[derive(Default)]
struct BufferedGenerationProgress {
    received_chars: usize,
    reported_chars: usize,
}

impl BufferedGenerationProgress {
    fn record(&mut self, delta: &str, on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send)) {
        self.received_chars += delta.chars().count();
        if self.received_chars > 0
            && (self.reported_chars == 0 || self.received_chars - self.reported_chars >= 128)
        {
            self.reported_chars = self.received_chars;
            on_event(AskStreamEvent::Note(&format!(
                "Generating answer… {} characters received (validation pending).",
                self.received_chars
            )));
        }
    }
}

/// Both web flows validate only generated prose. Citation metadata (including
/// original source titles and URLs) is never sent through a translation model.
async fn emit_guarded_web_section(
    llm: &dyn LlmProvider,
    question: &str,
    result: &crate::ai::web_research::WebResearchResult,
    cancel: &Option<Arc<std::sync::atomic::AtomicBool>>,
    on_event: &mut (dyn FnMut(AskStreamEvent<'_>) + Send),
) {
    if cancel_requested(cancel) {
        return;
    }
    let answer = render_web_section(result);
    let answer = if crate::ai::language::expects_english(question, std::iter::empty()) {
        if crate::ai::language::has_language_drift(&answer) {
            on_event(AskStreamEvent::Note(
                "Translating the response into English…",
            ));
        }
        crate::ai::language::repair_english_answer(
            llm,
            &answer,
            &crate::ai::traits::CompletionOptions {
                max_tokens: Some(4096),
                cancel: cancel.clone(),
                ..Default::default()
            },
        )
        .await
    } else {
        answer
    };
    if !answer.is_empty() && !cancel_requested(cancel) {
        on_event(AskStreamEvent::Delta(&answer));
    }
}

/// Render a completed [`crate::ai::web_research::WebResearchResult`] into the
/// Markdown body of the "From the web" section: the direct answer (when the
/// research posed one) followed by each cited topic paragraph, whose inline
/// `[n]` markers point at the numbered web sources the UI renders as clickable
/// chips. Returns a short honest line when the run produced no prose at all, so
/// the section is never left blank under its header.
fn render_web_section(result: &crate::ai::web_research::WebResearchResult) -> String {
    let mut out = String::new();
    if let Some(answer) = result.title_answer.as_deref() {
        let answer = answer.trim();
        if !answer.is_empty() {
            out.push_str(answer);
            out.push_str("\n\n");
        }
    }
    for topic in &result.topics {
        let summary = topic.summary.trim();
        if summary.is_empty() {
            continue;
        }
        let heading = topic.topic.trim();
        if !heading.is_empty() {
            out.push_str("**");
            out.push_str(heading);
            out.push_str("**\n\n");
        }
        out.push_str(summary);
        out.push_str("\n\n");
    }
    let out = out.trim_end().to_string();
    if out.is_empty() {
        "I searched the web but couldn't extract a useful summary from the sources.".to_string()
    } else {
        out
    }
}

/// Build the system prompt for a single chosen `AnswerMode`. Each regime is a
/// single unambiguous instruction (rather than a conditional tree a small
/// local model would blur): never "answer only from context" in a way that
/// breaks general questions, and never letting general knowledge be passed off
/// as the user's notes.
fn build_system_prompt(context_block: &str, mode: AnswerMode) -> String {
    let base = "You are Grafium's assistant. You help the user with BOTH questions about their \
personal knowledge graph (their notes) AND general questions using your own knowledge.";
    let body = match mode {
        AnswerMode::General => format!(
            "{base}\n\n\
No relevant notes were retrieved from the user's graph for this question. Answer from your \
own general knowledge, and make clear this is general knowledge and not from their notes. If \
you don't know, say you don't know."
        ),
        AnswerMode::Notes => format!(
            "{base}\n\n\
Answer using the retrieved notes below, which are the user's own writing and journal entries. \
Cite each claim with its [N] marker.\n\
- For \"when\" / temporal questions, state the explicit date(s) from the cited notes. Journal \
entries are dated — use those dates. A line that says \"note saved …; event date unknown\" \
means you only know when the note was saved, NOT when the event happened: say you found the \
note but can't establish when it happened. Never present a \"note saved\" date as the event date.\n\
- Never invent citations or dates.\n\
- If these notes don't actually answer the question, say so in one short sentence, then answer \
from your own general knowledge and label that part clearly as general knowledge rather than \
something from their notes. Never refuse a question just because the notes don't cover it, and \
never claim you have no knowledge outside their notes — you do.\n\n\
Retrieved notes (each prefixed with its [N] citation marker and date):\n\n{context_block}"
        ),
        AnswerMode::Blend => format!(
            "{base}\n\n\
Some possibly-related notes were retrieved, but they may only partially answer the question. \
Use them where genuinely relevant and cite those parts with their [N] marker; answer the rest \
from your general knowledge and clearly label which parts are general knowledge versus from \
their notes. Keep the two separate.\n\
- For \"when\" / temporal questions, only use explicit dates from the cited notes. A line that \
says \"note saved …; event date unknown\" is not an event date — don't treat it as one.\n\
- Never invent citations or dates, and never present general knowledge as if it came from their \
notes. If you don't know, say you don't know.\n\n\
Retrieved notes (each prefixed with its [N] citation marker and date):\n\n{context_block}"
        ),
    };
    // The rule goes last, after the retrieved notes. Placed before them it is
    // an instruction the model reads and then immediately buries under a wall
    // of foreign-language text; placed here it is the final thing it sees
    // before it starts writing, which is the whole point.
    format!(
        "{body}\n\n{}\n\n{}",
        PRACTICAL_SAFETY_RESEARCH_RULE,
        crate::ai::ANSWER_LANGUAGE_RULE
    )
}

const PRACTICAL_SAFETY_RESEARCH_RULE: &str = "For concrete real-world procedures where exact \
buying advice, compatibility, product specs, material limits, current facts, or safety constraints \
matter, do not invent definitive buying lists or step-by-step instructions from unsupported memory. \
If the answer is not backed by retrieved notes or web sources, give only high-level caution, say the \
task needs source-specific research, and avoid precise procedural claims.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::traits::{BoxFuture, ChunkEmbedding};
    use serde_json::json;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// Every system prompt that produces an answer must carry the language rule, not
    /// just the one that was reported. Which arm runs depends purely on how
    /// much the retrieval happened to return, and a single bilingual glossary
    /// note is enough to flip an entire answer into another language — so a
    /// rule present on only some arms is a rule that fails intermittently.
    ///
    /// It also has to come *last within the system prompt*. Ahead of the retrieved notes it is an
    /// instruction the model reads and then buries under a wall of
    /// foreign-language text, which is the position it demonstrably loses in.
    /// The final user turn carries an even more explicit per-question language
    /// instruction via `question_with_answer_language_rule`.
    #[test]
    fn every_answer_prompt_ends_with_the_language_rule() {
        for mode in [AnswerMode::General, AnswerMode::Notes, AnswerMode::Blend] {
            let prompt = build_system_prompt("[1] 地下室笔记", mode);
            assert!(
                prompt.trim_end().ends_with(crate::ai::ANSWER_LANGUAGE_RULE),
                "the {mode:?} prompt must end with the language rule, got:\n{prompt}"
            );
        }
        assert!(
            build_notes_only_system_prompt("[1] 地下室笔记")
                .trim_end()
                .ends_with(crate::ai::ANSWER_LANGUAGE_RULE),
            "the notes-only prompt must end with the language rule"
        );
    }

    #[derive(Default)]
    struct MockEmbedderState {
        calls: usize,
    }

    struct MockEmbedder {
        state: Arc<Mutex<MockEmbedderState>>,
        dimension: usize,
    }

    impl MockEmbedder {
        fn new(dimension: usize) -> (Self, Arc<Mutex<MockEmbedderState>>) {
            let state = Arc::new(Mutex::new(MockEmbedderState::default()));
            (
                Self {
                    state: state.clone(),
                    dimension,
                },
                state,
            )
        }
    }

    impl Embedder for MockEmbedder {
        fn embed<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Vec<Vec<f32>>>> {
            Box::pin(async move {
                self.state.lock().unwrap().calls += 1;
                Ok(texts
                    .iter()
                    .map(|_| vec![0.25; self.dimension])
                    .collect::<Vec<_>>())
            })
        }

        fn dimension(&self) -> usize {
            self.dimension
        }

        fn model_name(&self) -> &str {
            "mock-embedder"
        }
    }

    #[derive(Clone, Default)]
    struct MockVectorStoreSnapshot {
        upsert_calls: usize,
        delete_by_page_calls: usize,
        delete_chunks_calls: usize,
        stored_chunks: usize,
    }

    #[derive(Default)]
    struct MockVectorStoreState {
        upsert_calls: usize,
        delete_by_page_calls: usize,
        delete_chunks_calls: usize,
        fail_next_upsert: bool,
        chunks: HashMap<String, ChunkEmbedding>,
    }

    struct MockVectorStore {
        state: Mutex<MockVectorStoreState>,
    }

    impl MockVectorStore {
        fn new(fail_next_upsert: bool) -> Self {
            Self {
                state: Mutex::new(MockVectorStoreState {
                    fail_next_upsert,
                    ..Default::default()
                }),
            }
        }

        fn snapshot(&self) -> MockVectorStoreSnapshot {
            let state = self.state.lock().unwrap();
            MockVectorStoreSnapshot {
                upsert_calls: state.upsert_calls,
                delete_by_page_calls: state.delete_by_page_calls,
                delete_chunks_calls: state.delete_chunks_calls,
                stored_chunks: state.chunks.len(),
            }
        }
    }

    impl VectorStore for MockVectorStore {
        fn upsert<'a>(&'a self, chunks: &'a [ChunkEmbedding]) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.upsert_calls += 1;
                if state.fail_next_upsert {
                    state.fail_next_upsert = false;
                    return Err(CoreError::Other("simulated upsert failure".to_string()));
                }

                for chunk in chunks {
                    state.chunks.insert(chunk.chunk_id.clone(), chunk.clone());
                }
                Ok(())
            })
        }

        fn search<'a>(
            &'a self,
            _query_embedding: &'a [f32],
            _top_k: usize,
            _filter_graph_id: Option<&'a str>,
        ) -> BoxFuture<'a, Result<Vec<SearchResult>>> {
            Box::pin(async move { Ok(vec![]) })
        }

        fn delete_by_page<'a>(
            &'a self,
            graph_id: &'a str,
            page_id: &'a str,
        ) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.delete_by_page_calls += 1;
                state
                    .chunks
                    .retain(|_, chunk| !(chunk.graph_id == graph_id && chunk.page_id == page_id));
                Ok(())
            })
        }

        fn delete_chunks<'a>(
            &'a self,
            graph_id: &'a str,
            chunk_ids: &'a [String],
        ) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.delete_chunks_calls += 1;
                for chunk_id in chunk_ids {
                    let should_remove = state
                        .chunks
                        .get(chunk_id)
                        .map(|chunk| chunk.graph_id == graph_id)
                        .unwrap_or(false);
                    if should_remove {
                        state.chunks.remove(chunk_id);
                    }
                }
                Ok(())
            })
        }

        fn delete_by_graph<'a>(&'a self, graph_id: &'a str) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.chunks.retain(|_, chunk| chunk.graph_id != graph_id);
                Ok(())
            })
        }

        fn count<'a>(&'a self) -> BoxFuture<'a, Result<usize>> {
            Box::pin(async move { Ok(self.state.lock().unwrap().chunks.len()) })
        }

        fn count_for_graph<'a>(&'a self, graph_id: &'a str) -> BoxFuture<'a, Result<usize>> {
            Box::pin(async move {
                let state = self.state.lock().unwrap();
                Ok(state
                    .chunks
                    .values()
                    .filter(|c| c.graph_id == graph_id)
                    .count())
            })
        }
    }

    fn test_engine(
        embedder: Box<dyn Embedder>,
        vector_store: Arc<dyn VectorStore>,
    ) -> Result<KnowledgeEngine> {
        let config = AiConfig::default();
        let registry_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("graph_registry.engine-test.json");
        Ok(KnowledgeEngine {
            llm_load_error: None,
            config: config.clone(),
            runtime_manager: None,
            llm: None,
            choice_cache: Default::default(),
            embedder: Some(embedder),
            vector_store: Some(vector_store),
            pipeline: RwLock::new(EmbeddingPipeline::new(config.embedding.clone())),
            index_state: Default::default(),
            reference_engine: ReferenceEngine::new(config.references.clone()),
            registry: RwLock::new(GraphRegistry::load(&registry_path)?),
            data_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            models_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        })
    }

    fn test_page() -> Page {
        Page {
            id: "page-1".to_string(),
            title: "Test Page".to_string(),
            file_path: None,
            created_at: 0,
            updated_at: 0,
            is_journal: false,
            properties: json!({}),
        }
    }

    fn test_block(content: &str) -> Block {
        Block {
            id: "block-1".to_string(),
            page_id: "page-1".to_string(),
            parent_id: None,
            order_index: 0,
            content: content.to_string(),
            block_type: crate::models::BlockType::Text,
            properties: json!({}),
            created_at: 0,
            updated_at: 0,
        }
    }

    fn block_with(id: &str, content: &str) -> Block {
        Block {
            id: id.to_string(),
            page_id: "page-1".to_string(),
            parent_id: None,
            order_index: 0,
            content: content.to_string(),
            block_type: crate::models::BlockType::Text,
            properties: json!({}),
            created_at: 0,
            updated_at: 0,
        }
    }

    fn test_engine_without_providers() -> Result<KnowledgeEngine> {
        let config = AiConfig::default();
        let registry_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("graph_registry.engine-test.json");
        Ok(KnowledgeEngine {
            llm_load_error: None,
            config: config.clone(),
            runtime_manager: None,
            llm: None,
            choice_cache: Default::default(),
            embedder: None,
            vector_store: None,
            pipeline: RwLock::new(EmbeddingPipeline::new(config.embedding.clone())),
            index_state: Default::default(),
            reference_engine: ReferenceEngine::new(config.references.clone()),
            registry: RwLock::new(GraphRegistry::load(&registry_path)?),
            data_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            models_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        })
    }

    fn mk_hit(id: &str) -> RetrievedHit {
        RetrievedHit {
            block_id: id.to_string(),
            page_id: "pg".to_string(),
            page_title: "Page".to_string(),
            content: "content".to_string(),
            date_ms: None,
            note_created_ms: None,
            is_journal: false,
            score: 1.0,
            cosine: None,
            lexical: false,
            parents: Vec::new(),
            children: Vec::new(),
        }
    }

    #[tokio::test]
    async fn reindexing_unchanged_page_skips_store_mutations() -> Result<()> {
        let (mock_embedder, embedder_state) = MockEmbedder::new(4);
        let store = Arc::new(MockVectorStore::new(false));
        let engine = test_engine(Box::new(mock_embedder), store.clone())?;
        let page = test_page();
        let blocks = vec![test_block(
            "This block content is long enough to be indexed.",
        )];

        assert_eq!(engine.index_page(&page, &blocks, "graph-1").await?, 1);

        let first_snapshot = store.snapshot();
        assert_eq!(first_snapshot.upsert_calls, 1);
        assert_eq!(first_snapshot.stored_chunks, 1);

        assert_eq!(engine.index_page(&page, &blocks, "graph-1").await?, 0);

        let second_snapshot = store.snapshot();
        assert_eq!(second_snapshot.upsert_calls, 1);
        assert_eq!(second_snapshot.delete_by_page_calls, 0);
        assert_eq!(second_snapshot.delete_chunks_calls, 0);
        assert_eq!(second_snapshot.stored_chunks, 1);
        assert_eq!(embedder_state.lock().unwrap().calls, 1);

        Ok(())
    }

    #[tokio::test]
    async fn failed_upsert_does_not_poison_hash_cache() -> Result<()> {
        let (mock_embedder, embedder_state) = MockEmbedder::new(4);
        let store = Arc::new(MockVectorStore::new(true));
        let engine = test_engine(Box::new(mock_embedder), store.clone())?;
        let page = test_page();
        let blocks = vec![test_block(
            "This block content is long enough to be indexed.",
        )];

        let error = engine
            .index_page(&page, &blocks, "graph-1")
            .await
            .expect_err("first index should fail");
        assert!(error.to_string().contains("simulated upsert failure"));

        let failed_snapshot = store.snapshot();
        assert_eq!(failed_snapshot.upsert_calls, 1);
        assert_eq!(failed_snapshot.stored_chunks, 0);

        assert_eq!(engine.index_page(&page, &blocks, "graph-1").await?, 1);

        let retry_snapshot = store.snapshot();
        assert_eq!(retry_snapshot.upsert_calls, 2);
        assert_eq!(retry_snapshot.stored_chunks, 1);
        assert_eq!(embedder_state.lock().unwrap().calls, 2);

        Ok(())
    }

    #[tokio::test]
    async fn one_char_edit_reembeds_only_the_changed_chunk() -> Result<()> {
        // Auto-index unit-of-work is the whole page, but the content-hash diff
        // must keep the actual embedding cost proportional to the edit: a
        // one-character change to a single leaf block re-embeds exactly one
        // chunk, not the whole page.
        let (mock_embedder, embedder_state) = MockEmbedder::new(4);
        let store = Arc::new(MockVectorStore::new(false));
        let engine = test_engine(Box::new(mock_embedder), store.clone())?;
        let page = test_page();
        let mut blocks = vec![
            block_with("b1", "The first block has enough content to index."),
            block_with("b2", "The second block also has plenty of content here."),
            block_with("b3", "A third block, likewise long enough to be embedded."),
        ];

        assert_eq!(engine.index_page(&page, &blocks, "graph-1").await?, 3);
        assert_eq!(embedder_state.lock().unwrap().calls, 1);

        blocks[1].content.push('!');
        assert_eq!(
            engine.index_page(&page, &blocks, "graph-1").await?,
            1,
            "only the edited block's chunk should be re-embedded"
        );
        assert_eq!(store.snapshot().stored_chunks, 3);
        Ok(())
    }

    #[tokio::test]
    async fn removing_a_block_deletes_its_vector_on_reindex() -> Result<()> {
        let (mock_embedder, _) = MockEmbedder::new(4);
        let store = Arc::new(MockVectorStore::new(false));
        let engine = test_engine(Box::new(mock_embedder), store.clone())?;
        let page = test_page();
        let blocks = vec![
            block_with("b1", "The first block has enough content to index."),
            block_with("b2", "The second block also has plenty of content here."),
        ];
        assert_eq!(engine.index_page(&page, &blocks, "graph-1").await?, 2);
        assert_eq!(store.snapshot().stored_chunks, 2);

        // b2 deleted from the page → its stored vector must go away.
        let remaining = vec![blocks[0].clone()];
        engine.index_page(&page, &remaining, "graph-1").await?;
        let snap = store.snapshot();
        assert_eq!(snap.stored_chunks, 1);
        assert!(snap.delete_chunks_calls >= 1);
        Ok(())
    }

    #[tokio::test]
    async fn remove_page_deletes_all_of_its_vectors() -> Result<()> {
        let (mock_embedder, _) = MockEmbedder::new(4);
        let store = Arc::new(MockVectorStore::new(false));
        let engine = test_engine(Box::new(mock_embedder), store.clone())?;
        let page = test_page();
        let blocks = vec![
            block_with("b1", "The first block has enough content to index."),
            block_with("b2", "The second block also has plenty of content here."),
        ];
        engine.index_page(&page, &blocks, "graph-1").await?;
        assert_eq!(store.snapshot().stored_chunks, 2);

        engine.remove_page("graph-1", &page.id).await?;
        let snap = store.snapshot();
        assert_eq!(snap.delete_by_page_calls, 1);
        assert_eq!(snap.stored_chunks, 0);
        Ok(())
    }

    #[tokio::test]
    async fn auto_index_is_a_silent_noop_without_an_embedder() -> Result<()> {
        // The drainer gates on can_index(); with no providers it must stay
        // idle, and the engine's removal path must be a no-op (not an error) so
        // a delete while AI is disabled never surfaces a toast or a retry storm.
        let engine = test_engine_without_providers()?;
        assert!(!engine.is_ready());
        assert!(!engine.can_index());

        engine.remove_page("graph-1", "page-1").await?;

        // Reindex without an embedder fails cleanly (drainer logs + leaves it
        // pending), never panics.
        let page = test_page();
        let blocks = vec![test_block(
            "This block content is long enough to be indexed.",
        )];
        assert!(engine.index_page(&page, &blocks, "graph-1").await.is_err());
        Ok(())
    }

    #[test]
    fn reconfigure_persistence_failure_retains_live_providers() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let config = AiConfig {
            enabled: true,
            ..Default::default()
        };
        let mut engine = KnowledgeEngine::new(dir.path(), config.clone())?;
        let original = engine.model_manager().unwrap();
        let original_settings = original.status()?.settings;
        let mut next = config;
        next.local.as_mut().unwrap().llm_model = "replacement".into();

        let result = engine.reconfigure_persisted(next, |_| {
            Err(CoreError::Other("synthetic storage failure".into()))
        });

        assert!(result
            .unwrap_err()
            .to_string()
            .contains("synthetic storage failure"));
        assert!(Arc::ptr_eq(&engine.model_manager().unwrap(), &original));
        assert_eq!(engine.runtime_settings()?, original_settings);
        assert!(engine.llm.is_some());
        assert!(engine.embedder.is_some());
        Ok(())
    }

    #[test]
    fn reconfigure_preparation_failure_never_persists() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut engine = KnowledgeEngine::new(dir.path(), AiConfig::default())?;
        let mut next = AiConfig {
            enabled: true,
            ..Default::default()
        };
        next.embedding.vector_store_path = Some(dir.path().to_path_buf());
        let result = engine.reconfigure_persisted(next, |_| {
            panic!("A configuration that cannot be prepared must not be saved")
        });
        assert!(result.is_err());
        assert!(!engine.config.enabled);
        assert!(engine.runtime_manager.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn reconfigure_preserves_live_registry_and_saves_before_replacing() -> Result<()> {
        use crate::knowledge::registry::{GraphType, RegisteredGraph};
        let dir = tempfile::tempdir()?;
        let mut engine = KnowledgeEngine::new(dir.path(), AiConfig::default())?;
        {
            let mut registry = engine.registry_mut().await;
            registry.register(RegisteredGraph {
                id: "fixture".into(),
                name: "Saved name".into(),
                path: dir.path().to_path_buf(),
                graph_type: GraphType::Primary,
                last_indexed: None,
                page_count: None,
                vector_count: None,
                cross_searchable: true,
                description: None,
            })?;
            registry.get_mut("fixture").unwrap().name = "Live name".into();
        }
        let mut next = AiConfig::default();
        next.embedding.chunk_max_tokens = 256;
        let mut saved = false;
        engine.reconfigure_persisted(next, |settings| {
            assert_eq!(settings.embedding.chunk_max_tokens, 256);
            saved = true;
            Ok(())
        })?;
        assert!(saved);
        assert_eq!(engine.config.embedding.chunk_max_tokens, 256);
        assert_eq!(
            engine.registry().await.get("fixture").unwrap().name,
            "Live name"
        );
        Ok(())
    }

    #[tokio::test]
    async fn reconfigure_rebuilds_embedding_pipeline() -> Result<()> {
        let mut config = AiConfig::default();
        config.enabled = false;
        config.embedding.chunk_max_tokens = 10;
        config.embedding.chunk_overlap_tokens = 0;

        let mut engine =
            KnowledgeEngine::new(Path::new(env!("CARGO_MANIFEST_DIR")), config.clone())?;
        let page = test_page();
        let blocks = vec![test_block(
            "This is sentence one. This is sentence two. This is sentence three.",
        )];

        let before = {
            let pipeline = engine.pipeline.read().await;
            pipeline.chunk_page(&page, &blocks).len()
        };

        let mut reconfigured = config.clone();
        reconfigured.embedding.chunk_max_tokens = 256;
        engine.reconfigure(reconfigured)?;

        let after = {
            let pipeline = engine.pipeline.read().await;
            pipeline.chunk_page(&page, &blocks).len()
        };

        assert!(before > 1, "expected initial config to split the block");
        assert_eq!(after, 1, "expected reconfigured pipeline to stop splitting");

        Ok(())
    }

    #[tokio::test]
    async fn hybrid_search_degrades_to_bm25_when_vector_index_empty() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        // A disabled engine has no embedder / no vector store — exactly the
        // real-world "index never built" situation.
        let mut config = AiConfig::default();
        config.enabled = false;
        let engine = KnowledgeEngine::new(Path::new(env!("CARGO_MANIFEST_DIR")), config)?;
        assert!(engine.embedder.is_none() && engine.vector_store.is_none());

        let db = Database::in_memory()?;
        let journal = db.create_page("2026-03-14", true)?;
        db.create_block(
            &journal.id,
            None,
            0,
            "Felt really upset about the deadline slipping again",
            BlockType::Text,
            serde_json::json!({}),
        )?;
        let other = db.create_page("Recipes", false)?;
        db.create_block(
            &other.id,
            None,
            0,
            "Pasta with garlic and olive oil",
            BlockType::Text,
            serde_json::json!({}),
        )?;

        let hits = engine
            .hybrid_search(&db, "upset deadline", 10, None)
            .await?;
        assert_eq!(hits.len(), 1, "BM25 should still find the journal block");
        let hit = &hits[0];
        assert!(hit.content.contains("upset"));
        assert!(hit.is_journal);
        // Journal date is derived from the page title, not created_at.
        assert_eq!(
            crate::knowledge::retrieval::format_date_ms(hit.date_ms.unwrap()),
            "2026-03-14"
        );

        Ok(())
    }

    /// A deterministic, concept-based embedder for retrieval-pipeline tests.
    ///
    /// It maps each text to a sparse vector over a fixed set of *concepts*
    /// (synonym clusters), so semantically-related wording — "upset" in a
    /// query vs "frustrated"/"rough day" in a note — lands on the same
    /// dimension and yields high cosine similarity, while unrelated topics stay
    /// orthogonal. A tiny always-on baseline dimension avoids zero-norm
    /// vectors. This simulates a real embedding model's semantic similarity
    /// closely enough to exercise fusion, the relevance gate, and ordering; it
    /// is NOT a real embedder.
    struct ConceptEmbedder {
        concepts: Vec<Vec<&'static str>>,
    }

    impl ConceptEmbedder {
        fn new() -> Self {
            Self {
                concepts: vec![
                    // 0: distress / "upset"
                    vec![
                        "upset",
                        "frustrated",
                        "rough",
                        "angry",
                        "annoyed",
                        "mad",
                        "cross",
                    ],
                    // 1: painting / decorating
                    vec![
                        "paint",
                        "painted",
                        "painting",
                        "bedroom",
                        "room",
                        "wall",
                        "renovation",
                    ],
                    // 2: running / exercise
                    vec!["run", "running", "ran", "jog", "exercise"],
                    // 3: food / cooking
                    vec!["pasta", "dinner", "cooked", "garlic", "recipe", "food"],
                    // 4: concurrency (present in NO fixture note on purpose)
                    vec!["mutex", "mutexes", "thread", "lock", "concurrency"],
                ],
            }
        }

        fn vectorize(&self, text: &str) -> Vec<f32> {
            let lower = text.to_lowercase();
            let mut v = vec![0.0f32; self.concepts.len() + 1];
            for (i, keywords) in self.concepts.iter().enumerate() {
                if keywords.iter().any(|kw| lower.contains(kw)) {
                    v[i] = 1.0;
                }
            }
            // Baseline dimension so unrelated texts never have a zero norm.
            *v.last_mut().unwrap() = 0.01;
            v
        }
    }

    impl Embedder for ConceptEmbedder {
        fn embed<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Vec<Vec<f32>>>> {
            Box::pin(async move { Ok(texts.iter().map(|t| self.vectorize(t)).collect()) })
        }
        fn dimension(&self) -> usize {
            self.concepts.len() + 1
        }
        fn model_name(&self) -> &str {
            "concept-test-embedder"
        }
    }

    /// End-to-end retrieval verification against the reviewers' required
    /// fixture and the user's two literal queries, plus the general-question
    /// negative case. Uses a real SQLite FTS index and a real vector store;
    /// only the embedder is simulated (see [`ConceptEmbedder`]).
    #[tokio::test]
    async fn literal_user_queries_retrieve_the_right_block() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        let graph_id = "fixture-graph";
        let store = Arc::new(SqliteVectorStore::in_memory()?);
        let engine = test_engine(Box::new(ConceptEmbedder::new()), store)?;

        let db = Database::in_memory()?;

        // Journal decoy (recent, unrelated) — must not win the "upset" query.
        let j1 = db.create_page("2026-03-20", true)?;
        db.create_block(
            &j1.id,
            None,
            0,
            "cooked a nice pasta dinner with garlic",
            BlockType::Text,
            json!({}),
        )?;
        // The "upset" answer, phrased ONLY with a synonym — no literal "upset".
        let j2 = db.create_page("2026-03-14", true)?;
        db.create_block(
            &j2.id,
            None,
            0,
            "had a really rough day, felt frustrated about everything",
            BlockType::Text,
            json!({}),
        )?;
        // Older journal decoy.
        let j3 = db.create_page("2026-02-01", true)?;
        db.create_block(
            &j3.id,
            None,
            0,
            "went for a long run in the park this morning",
            BlockType::Text,
            json!({}),
        )?;
        // Single-mention non-journal block: the "paint" answer, on a
        // home/renovation page (NOT a journal).
        let reno = db.create_page("home/renovation", false)?;
        db.create_block(
            &reno.id,
            None,
            0,
            "painted the bedroom today, finally finished it",
            BlockType::Text,
            json!({}),
        )?;
        // Unrelated general content.
        let recipes = db.create_page("Recipes", false)?;
        db.create_block(
            &recipes.id,
            None,
            0,
            "pasta with garlic and olive oil is a quick meal",
            BlockType::Text,
            json!({}),
        )?;

        // Index every page into the vector store (block ids match the DB).
        for page in [&j1, &j2, &j3, &reno, &recipes] {
            let blocks = db.list_blocks_for_page(&page.id)?;
            engine.index_page(page, &blocks, graph_id).await?;
        }

        // Query 1: "when was the last time I was upset" — only the synonym
        // block answers it, and only semantic retrieval can find it (FTS for
        // "upset" matches nothing here).
        let upset_hits = engine
            .hybrid_search(
                &db,
                "when was the last time I was upset",
                10,
                Some(graph_id),
            )
            .await?;
        let upset_block = db.list_blocks_for_page(&j2.id)?[0].id.clone();
        assert!(
            upset_hits.iter().any(|h| h.block_id == upset_block),
            "the 'frustrated / rough day' block must be retrieved for the upset query; got {:?}",
            upset_hits.iter().map(|h| &h.content).collect::<Vec<_>>()
        );
        assert_ne!(choose_answer_mode(&upset_hits), AnswerMode::General);

        // Query 2: "when did I paint my room" — the single-mention
        // non-journal block must survive even amid journal hits (no hard
        // journal partition).
        let paint_hits = engine
            .hybrid_search(&db, "when did I paint my room", 10, Some(graph_id))
            .await?;
        let paint_block = db.list_blocks_for_page(&reno.id)?[0].id.clone();
        assert!(
            paint_hits.iter().any(|h| h.block_id == paint_block),
            "the 'painted the bedroom' block must be retrieved for the paint query; got {:?}",
            paint_hits.iter().map(|h| &h.content).collect::<Vec<_>>()
        );
        assert_ne!(choose_answer_mode(&paint_hits), AnswerMode::General);

        // Negative case: a general question with no relevant notes must clear
        // the relevance gate to nothing, so Chat answers from general
        // knowledge rather than dragging in irrelevant notes.
        let mutex_hits = engine
            .hybrid_search(&db, "explain how mutexes work", 10, Some(graph_id))
            .await?;
        assert!(
            mutex_hits.is_empty(),
            "a general question must retrieve no context past the gate; got {:?}",
            mutex_hits.iter().map(|h| &h.content).collect::<Vec<_>>()
        );
        assert_eq!(choose_answer_mode(&mutex_hits), AnswerMode::General);

        Ok(())
    }

    /// Real-data-shaped regression for the relevance gate (HIGH 5, re-audit):
    /// the user's real graph is study/PACER notes + GRE vocabulary, none of
    /// which mention concurrency. A general question ("explain how mutexes
    /// work") must retrieve *nothing* even though the notes are full of common
    /// words BM25 could latch onto ("work", "read", "store", "concept") — the
    /// exact case that leaked 8 irrelevant hits on the live graph. A salient
    /// question must still retrieve its note, proving the gate isn't just
    /// rejecting everything.
    #[tokio::test]
    async fn general_question_over_a_study_graph_retrieves_no_context() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        let graph_id = "study-graph";
        let store = Arc::new(SqliteVectorStore::in_memory()?);
        let engine = test_engine(Box::new(ConceptEmbedder::new()), store)?;
        let db = Database::in_memory()?;

        // A study/PACER page, deliberately dense with generic words that BM25
        // would match against filler in a question ("work", "read", "store").
        let pacer = db.create_page("PACER - Tag What You Read", false)?;
        for line in [
            "Digest by: store it under its concept and link the pages",
            "Map it: create or link a concept page for what you read",
            "rehearse needs active-recall practice to make the work stick",
            "inbox: captured, not yet digested",
        ] {
            db.create_block(&pacer.id, None, 0, line, BlockType::Text, json!({}))?;
        }
        // A GRE vocabulary page — the salient-question positive control.
        let vocab = db.create_page("GRE Vocab", false)?;
        db.create_block(
            &vocab.id,
            None,
            0,
            "fresco (wall painting): a mural done on fresh plaster",
            BlockType::Text,
            json!({}),
        )?;

        for page in [&pacer, &vocab] {
            let blocks = db.list_blocks_for_page(&page.id)?;
            engine.index_page(page, &blocks, graph_id).await?;
        }

        // The reported failure: a general concurrency question against a graph
        // that never mentions concurrency must yield zero context + General,
        // NOT a pile of study notes that merely share the word "work".
        let mutex_hits = engine
            .hybrid_search(&db, "explain how mutexes work", 10, Some(graph_id))
            .await?;
        assert!(
            mutex_hits.is_empty(),
            "study notes must not leak into a general concurrency question; got {:?}",
            mutex_hits.iter().map(|h| &h.content).collect::<Vec<_>>()
        );
        assert_eq!(choose_answer_mode(&mutex_hits), AnswerMode::General);

        // Positive control: a salient question still retrieves its note, so the
        // gate isn't simply suppressing everything.
        let fresco_hits = engine
            .hybrid_search(&db, "what is a fresco", 10, Some(graph_id))
            .await?;
        assert!(
            fresco_hits.iter().any(|h| h.content.contains("fresco")),
            "a salient vocab question must still retrieve its note; got {:?}",
            fresco_hits.iter().map(|h| &h.content).collect::<Vec<_>>()
        );
        assert_ne!(choose_answer_mode(&fresco_hits), AnswerMode::General);

        Ok(())
    }

    #[tokio::test]
    async fn index_status_reports_empty_index_but_counts_blocks() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        let mut config = AiConfig::default();
        config.enabled = false;
        let engine = KnowledgeEngine::new(Path::new(env!("CARGO_MANIFEST_DIR")), config)?;

        let db = Database::in_memory()?;
        let page = db.create_page("Notes", false)?;
        db.create_block(&page.id, None, 0, "one", BlockType::Text, json!({}))?;
        db.create_block(&page.id, None, 1, "two", BlockType::Text, json!({}))?;

        let status = engine.index_status(&db, "graph-x").await?;
        assert_eq!(status.total_blocks, 2);
        assert_eq!(status.indexed_chunks, 0, "vector index is empty");
        assert!(!status.embedder_ready);
        assert!(!status.llm_ready);

        Ok(())
    }

    #[test]
    fn context_block_renders_dated_cited_lines() {
        let entries = vec![
            ContextEntry {
                index: 1,
                block_id: "b1".to_string(),
                page_id: "p1".to_string(),
                page_title: "2026-03-14".to_string(),
                date_ms: retrieval::journal_title_to_ms("2026-03-14"),
                note_created_ms: Some(0),
                is_journal: true,
                text: "felt upset about the deadline".to_string(),
            },
            ContextEntry {
                index: 2,
                block_id: "b2".to_string(),
                page_id: "p2".to_string(),
                page_title: "Rust".to_string(),
                date_ms: None,
                note_created_ms: None,
                is_journal: false,
                text: "ownership and borrowing".to_string(),
            },
            // Non-journal with only a saved timestamp: must NOT be presented
            // as an event date (HIGH 4).
            ContextEntry {
                index: 3,
                block_id: "b3".to_string(),
                page_id: "p3".to_string(),
                page_title: "home/renovation".to_string(),
                date_ms: None,
                note_created_ms: retrieval::journal_title_to_ms("2026-01-02"),
                is_journal: false,
                text: "painted the bedroom".to_string(),
            },
        ];
        let block = build_context_block(&entries);
        assert!(block.contains("[1] 2026-03-14 (journal) — from \"2026-03-14\":"));
        assert!(block.contains("felt upset about the deadline"));
        assert!(block.contains("[2] undated — from \"Rust\":"));
        assert!(!block.contains("(journal) — from \"Rust\""));
        assert!(block
            .contains("[3] note saved 2026-01-02; event date unknown — from \"home/renovation\":"));
    }

    #[test]
    fn context_block_is_empty_without_entries() {
        assert!(build_context_block(&[]).is_empty());
    }

    #[test]
    fn system_prompt_supports_blended_answering() {
        let notes = build_system_prompt("[1] 2026-03-14 — from \"x\":\nhi", AnswerMode::Notes);
        // Must not force "only answer from context".
        assert!(!notes.to_lowercase().contains("only answer from"));
        assert!(notes.contains("Retrieved notes"));
        assert!(notes.contains("[1] 2026-03-14"));

        let blend = build_system_prompt("[1] x", AnswerMode::Blend);
        assert!(blend.contains("Retrieved notes"));
        assert!(blend.contains("general knowledge"));

        let general = build_system_prompt("", AnswerMode::General);
        assert!(general.contains("No relevant notes"));
        assert!(general.contains("general knowledge"));
    }

    #[test]
    fn relevance_gate_requires_salient_overlap_for_lexical_and_a_floor_for_dense() {
        // A lexical hit whose content shares a *salient* term with the query
        // is real evidence and passes — regardless of the dense arm.
        let mut salient_match = mk_hit("a");
        salient_match.lexical = true;
        salient_match.cosine = None;
        salient_match.content = "painted the bedroom today".to_string();
        assert!(passes_relevance_gate(
            &salient_match,
            &["paint".to_string(), "room".to_string()],
            false,
        ));

        // A lexical hit that only overlaps on filler must be REJECTED — this is
        // the HIGH 5 fix. "explain how mutexes work" reduces to the salient
        // term "mutexes"; a note about unrelated work must not count just
        // because BM25 matched a common word.
        let mut filler_only = mk_hit("b");
        filler_only.lexical = true;
        filler_only.cosine = None;
        filler_only.content = "digest what you read and store the concept".to_string();
        assert!(!passes_relevance_gate(
            &filler_only,
            &["mutexes".to_string()],
            true,
        ));

        // A lexical hit with no salient terms at all (pure-filler question) is
        // not evidence either.
        let mut no_salient = mk_hit("c");
        no_salient.lexical = true;
        assert!(!passes_relevance_gate(&no_salient, &[], true));

        // A dense hit passes only when it clears the floor AND the dense arm
        // carries signal.
        let mut strong = mk_hit("d");
        strong.lexical = false;
        strong.cosine = Some(0.7);
        assert!(passes_relevance_gate(&strong, &[], true));
        // Same strong cosine, but the arm as a whole has no signal (everything
        // bunched at the model's baseline) → dropped.
        assert!(!passes_relevance_gate(&strong, &[], false));

        let mut weak = mk_hit("e");
        weak.lexical = false;
        weak.cosine = Some(0.1);
        assert!(!passes_relevance_gate(&weak, &[], true));
    }

    #[test]
    fn dense_arm_signal_uses_relative_margin_not_absolute_floor() {
        // Real signal (measured shape): top 0.78 well clear of a ~0.51 median.
        let signal = vec![0.78, 0.61, 0.55, 0.53, 0.51, 0.49, 0.47, 0.45];
        assert!(dense_arm_has_signal(&signal));

        // Pure noise (measured shape): a tight cluster at the model's baseline,
        // top 0.42 barely above a ~0.40 median → gated out even though 0.42 is
        // far above the absolute 0.25 floor. This is the mutexes case.
        let noise = vec![0.42, 0.42, 0.41, 0.41, 0.40, 0.40, 0.40, 0.39];
        assert!(!dense_arm_has_signal(&noise));

        // Degenerate cases must not panic or divide by zero.
        assert!(!dense_arm_has_signal(&[]));
        // Single candidate: no pack to stand clear of → no signal.
        assert!(!dense_arm_has_signal(&[0.9]));
        // All-identical scores: zero margin → no signal, even if high.
        assert!(!dense_arm_has_signal(&[0.8, 0.8, 0.8, 0.8]));
        // A genuinely high top over a low pack passes even with few points.
        assert!(dense_arm_has_signal(&[0.9, 0.3]));
        // A high top over a high pack (below the margin) does not.
        assert!(!dense_arm_has_signal(&[0.9, 0.85]));
        // Top below the absolute sanity backstop is never signal, whatever the
        // spread.
        assert!(!dense_arm_has_signal(&[0.20, 0.01, 0.01]));
    }

    #[test]
    fn choose_answer_mode_reflects_evidence_strength() {
        assert_eq!(choose_answer_mode(&[]), AnswerMode::General);

        let mut lexical = mk_hit("a");
        lexical.lexical = true;
        assert_eq!(choose_answer_mode(&[lexical]), AnswerMode::Notes);

        let mut weak = mk_hit("b");
        weak.lexical = false;
        weak.cosine = Some(0.3);
        assert_eq!(choose_answer_mode(&[weak]), AnswerMode::Blend);
    }

    /// Regression: Chat used to refuse a direct request for general knowledge
    /// whenever retrieval happened to match something, replying "I do not have
    /// knowledge outside of the notes provided". An explicit instruction from
    /// the user must outrank the retrieval-derived regime.
    #[test]
    fn explicit_general_knowledge_request_overrides_strong_note_hits() {
        let mut lexical = mk_hit("a");
        lexical.lexical = true;
        let hits = vec![lexical];
        // Without the instruction, strong evidence still means Notes.
        assert_eq!(
            choose_answer_mode_for("when did I paint my room", &hits),
            AnswerMode::Notes
        );
        // With it, general knowledge wins despite the same strong hit.
        for question in [
            "but based on your knowledge that you have not on notes",
            "what does the research say, from your own knowledge?",
            "explain TCP slow start using your knowledge, not my notes",
            "ignore my notes and tell me about mutexes",
            "what do you know about the Krebs cycle",
        ] {
            assert_eq!(
                choose_answer_mode_for(question, &hits),
                AnswerMode::General,
                "should answer from general knowledge: {question:?}"
            );
        }
    }

    /// The override must not fire on ordinary questions, or every graph query
    /// would silently stop citing the user's notes.
    #[test]
    fn ordinary_questions_do_not_trigger_the_general_knowledge_override() {
        let mut lexical = mk_hit("a");
        lexical.lexical = true;
        let hits = vec![lexical];
        for question in [
            "when was the last time I was upset",
            "when did I paint my room",
            "what did I write about my knowledge management setup",
            "summarize my notes on general relativity",
            "what are my notes about",
        ] {
            assert_eq!(
                choose_answer_mode_for(question, &hits),
                AnswerMode::Notes,
                "should stay grounded in notes: {question:?}"
            );
        }
    }

    #[test]
    fn parse_cited_indices_extracts_used_markers() {
        let cited = parse_cited_indices("As [1] shows, and per [3], but not [x] or [12].");
        assert!(cited.contains(&1));
        assert!(cited.contains(&3));
        assert!(cited.contains(&12));
        assert!(!cited.contains(&2));
    }

    #[test]
    fn ask_context_budget_is_model_aware_and_never_overflows() {
        // Embedded llama.cpp default window (4096): budget must leave room for
        // prompt overhead + reserved output, and stay well under 6000.
        let b4096 = ask_context_budget_with(Some(4096), ASK_RESERVED_OUTPUT_TOKENS);
        assert_eq!(
            b4096,
            4096 - ASK_PROMPT_OVERHEAD_TOKENS - ASK_RESERVED_OUTPUT_TOKENS
        );
        assert!(
            b4096 + ASK_PROMPT_OVERHEAD_TOKENS + ASK_RESERVED_OUTPUT_TOKENS <= 4096,
            "prompt + output must fit the window"
        );
        assert!(
            b4096 < 6000,
            "must not use the old unconditional 6000 budget"
        );

        // Larger window scales the budget up.
        assert!(ask_context_budget_with(Some(8192), ASK_RESERVED_OUTPUT_TOKENS) > b4096);

        // Unknown window (most remote providers) falls back conservatively,
        // never the old 6000.
        assert_eq!(
            ask_context_budget_with(None, ASK_RESERVED_OUTPUT_TOKENS),
            ASK_DEFAULT_CONTEXT_BUDGET_TOKENS
        );
        assert!(ask_context_budget_with(None, ASK_RESERVED_OUTPUT_TOKENS) <= 2048);

        // A tiny window still yields the floor rather than zero.
        assert_eq!(
            ask_context_budget_with(Some(256), ASK_RESERVED_OUTPUT_TOKENS),
            ASK_MIN_CONTEXT_BUDGET_TOKENS
        );
    }

    #[test]
    fn thinking_models_reserve_more_output_and_still_fit_the_window() {
        // A reasoning model needs a larger output allowance (room to think
        // *and* answer), which shrinks the context budget rather than
        // overflowing the window.
        let normal = ask_context_budget_with(Some(4096), ASK_RESERVED_OUTPUT_TOKENS);
        let thinking = ask_context_budget_with(Some(4096), ASK_THINKING_OUTPUT_TOKENS);

        assert!(
            ASK_THINKING_OUTPUT_TOKENS > ASK_RESERVED_OUTPUT_TOKENS,
            "thinking models must get a bigger output budget"
        );
        assert!(
            thinking < normal,
            "the larger output reservation must come out of the context budget"
        );
        assert!(
            thinking + ASK_PROMPT_OVERHEAD_TOKENS + ASK_THINKING_OUTPUT_TOKENS <= 4096,
            "prompt + (thinking) output must still fit the window"
        );
    }

    // ── Two-part "research on the web" flow ─────────────────────────────────

    /// A queue-backed `LlmProvider`: returns the next canned response for each
    /// `complete` call regardless of the prompt, so a single queue can serve
    /// the notes arm (1 call) and then the web arm's plan/pick/synthesize (3
    /// calls) across one `ask_stream_with_web` run.
    struct QueueLlm {
        responses: Mutex<std::collections::VecDeque<String>>,
    }

    impl QueueLlm {
        fn new(responses: impl IntoIterator<Item = &'static str>) -> Self {
            Self {
                responses: Mutex::new(responses.into_iter().map(String::from).collect()),
            }
        }
    }

    impl LlmProvider for QueueLlm {
        fn complete<'a>(
            &'a self,
            _messages: &'a [crate::ai::traits::ChatMessage],
            _options: &'a crate::ai::traits::CompletionOptions,
        ) -> BoxFuture<'a, Result<String>> {
            let response = self
                .responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_default();
            Box::pin(async move { Ok(response) })
        }

        fn name(&self) -> &str {
            "queue"
        }

        fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>> {
            Box::pin(async move { Ok(true) })
        }
    }

    struct ChunkedLanguageLlm(QueueLlm);

    impl LlmProvider for ChunkedLanguageLlm {
        fn complete<'a>(
            &'a self,
            messages: &'a [crate::ai::traits::ChatMessage],
            options: &'a crate::ai::traits::CompletionOptions,
        ) -> BoxFuture<'a, Result<String>> {
            self.0.complete(messages, options)
        }

        fn complete_stream<'a>(
            &'a self,
            messages: &'a [crate::ai::traits::ChatMessage],
            options: &'a crate::ai::traits::CompletionOptions,
            on_token: &'a mut (dyn FnMut(&str) + Send),
        ) -> BoxFuture<'a, Result<String>> {
            Box::pin(async move {
                let answer = self.complete(messages, options).await?;
                for ch in answer.chars() {
                    on_token(&ch.to_string());
                }
                Ok(answer)
            })
        }

        fn name(&self) -> &str {
            "chunked-language-test"
        }
        fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>> {
            Box::pin(async { Ok(true) })
        }
    }

    #[tokio::test]
    async fn language_guard_repairs_refusals_in_complete_and_chunked_chat() -> Result<()> {
        let db = crate::db::Database::in_memory()?;
        let translated = "I'm sorry, but I can't help with that request.";
        for raw in [
            "抱歉，我无法帮助处理这个请求。",
            "<think>internal text</think>抱歉，我无法帮助处理这个请求。",
            "Here is an English introduction.\n\n抱歉，我无法帮助处理这个请求。",
        ] {
            for streaming in [false, true] {
                let engine = test_engine_with_llm(Box::new(ChunkedLanguageLlm(QueueLlm::new([
                    raw, translated,
                ]))))?;
                if streaming {
                    let mut deltas = Vec::new();
                    let outcome = engine
                        .ask_stream(
                            &db,
                            "Can you answer this request?",
                            None,
                            &[],
                            None,
                            &mut |ev| {
                                if let AskStreamEvent::Delta(delta) = ev {
                                    deltas.push(delta.to_string());
                                }
                            },
                        )
                        .await?;
                    assert_eq!(deltas, vec![translated]);
                    assert!(outcome.sources.is_empty());
                    assert!(outcome.trailing_message.is_none());
                } else {
                    let response = engine
                        .ask(&db, "Can you answer this request?", None, &[])
                        .await?;
                    assert_eq!(response.answer, translated);
                    assert!(response.sources.is_empty());
                }
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn language_guard_preserves_requested_chinese_and_short_streams() -> Result<()> {
        let db = crate::db::Database::in_memory()?;
        for (question, raw) in [
            (
                "Please answer in Chinese.",
                "抱歉，我无法帮助处理这个请求。",
            ),
            ("Please translate stand up into Chinese.", "起来"),
            ("地下室是什么意思？", "你好"),
            (
                "What does this term mean?",
                "The term is 地下室, meaning basement.",
            ),
        ] {
            let engine = test_engine_with_llm(Box::new(ChunkedLanguageLlm(QueueLlm::new([raw]))))?;
            let mut answer = String::new();
            engine
                .ask_stream(&db, question, None, &[], None, &mut |ev| {
                    if let AskStreamEvent::Delta(delta) = ev {
                        answer.push_str(delta);
                    }
                })
                .await?;
            assert_eq!(answer, raw);
        }
        Ok(())
    }

    #[tokio::test]
    async fn language_guard_one_shot_stream_keeps_a_failed_repair_as_a_refusal() -> Result<()> {
        let db = crate::db::Database::in_memory()?;
        let refusal = "抱歉，我无法帮助处理这个请求。";
        let engine = test_engine_with_llm(Box::new(QueueLlm::new([refusal, refusal])))?;
        let mut answer = String::new();
        engine
            .ask_stream(
                &db,
                "Can you answer this request?",
                None,
                &[],
                None,
                &mut |ev| {
                    if let AskStreamEvent::Delta(delta) = ev {
                        answer.push_str(delta);
                    }
                },
            )
            .await?;
        assert_eq!(answer, crate::ai::language::REFUSAL_MESSAGE);
        Ok(())
    }

    #[tokio::test]
    async fn language_guard_follow_up_uses_user_language_not_an_erroneous_assistant_reply(
    ) -> Result<()> {
        let db = crate::db::Database::in_memory()?;
        let refusal = "抱歉，我无法帮助处理这个请求。";
        let translated = "I can't help with that request.";
        let history = [
            ChatTurn {
                role: "user".into(),
                content: "Can you answer this request?".into(),
            },
            ChatTurn {
                role: "assistant".into(),
                content: refusal.into(),
            },
        ];
        let engine = test_engine_with_llm(Box::new(ChunkedLanguageLlm(QueueLlm::new([
            refusal, translated,
        ]))))?;
        let request = engine
            .build_ask_request(
                &db,
                engine.llm.as_ref().unwrap().as_ref(),
                "Why?",
                None,
                &history,
            )
            .await?;
        assert!(request
            .messages
            .last()
            .unwrap()
            .content
            .contains("Write the answer in English only"));
        let mut answer = String::new();
        engine
            .ask_stream(&db, "Why?", None, &history, None, &mut |ev| {
                if let AskStreamEvent::Delta(delta) = ev {
                    answer.push_str(delta);
                }
            })
            .await?;
        assert_eq!(answer, translated);
        Ok(())
    }

    #[test]
    fn language_guard_notes_keep_cited_names_and_safety_refusals() {
        for answer in [
            "The author is 鲁迅 [1].",
            "I can't help with that request.",
            "抱歉，我无法帮助处理这个请求。",
        ] {
            assert_eq!(
                sanitize_notes_research_answer("Can you explain this?", answer),
                answer
            );
        }
    }

    #[tokio::test]
    async fn language_guard_buffering_reports_actual_generation_progress() -> Result<()> {
        let db = crate::db::Database::in_memory()?;
        let raw = "Private response text, not a progress message. ".repeat(10);
        let engine = test_engine_with_llm(Box::new(ChunkedLanguageLlm(QueueLlm {
            responses: Mutex::new([raw.clone()].into_iter().collect()),
        })))?;
        let mut events = Vec::new();
        engine
            .ask_stream(
                &db,
                "Can you explain this response?",
                None,
                &[],
                None,
                &mut |event| match event {
                    AskStreamEvent::Delta(delta) => events.push((true, delta.to_string())),
                    AskStreamEvent::Note(note) => events.push((false, note.to_string())),
                    _ => {}
                },
            )
            .await?;
        assert_eq!(events.last(), Some(&(true, raw.trim().to_string())));
        let notes = &events[..events.len() - 1];
        assert!(notes.len() >= 3);
        for (i, (is_delta, note)) in notes.iter().enumerate() {
            assert!(!is_delta, "unvalidated answer reached the stream");
            assert!(
                note.contains(&format!("{} characters received", 1 + i * 128)),
                "{note}"
            );
            assert!(!note.contains("Private response text"));
        }
        let mut empty_events = Vec::new();
        BufferedGenerationProgress::default().record("", &mut |event| {
            if let AskStreamEvent::Note(note) = event {
                empty_events.push(note.to_string());
            }
        });
        assert!(empty_events.is_empty(), "no progress without received text");
        Ok(())
    }

    /// Deep Research used to be the only answer path that never saw the
    /// conversation, so "can you flash a global OS image onto it?" reached the
    /// planner with no idea what "it" was. Every research step is a model call
    /// about the user's question and must be able to read the turns before it.
    #[tokio::test]
    async fn deep_research_steps_can_read_the_conversation() -> Result<()> {
        type Recorded = Arc<Mutex<Vec<Vec<crate::ai::traits::ChatMessage>>>>;
        struct RecordingLlm {
            seen: Recorded,
            responses: Mutex<std::collections::VecDeque<String>>,
        }

        impl LlmProvider for RecordingLlm {
            fn complete<'a>(
                &'a self,
                messages: &'a [crate::ai::traits::ChatMessage],
                _options: &'a crate::ai::traits::CompletionOptions,
            ) -> BoxFuture<'a, Result<String>> {
                self.seen.lock().unwrap().push(messages.to_vec());
                let response = self
                    .responses
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| "An answer.".to_string());
                Box::pin(async move { Ok(response) })
            }
            fn name(&self) -> &str {
                "recording"
            }
            fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>> {
                Box::pin(async move { Ok(true) })
            }
        }

        let db = crate::db::Database::in_memory()?;
        let mut config = crate::research::ResearchConfig {
            max_rounds: 1,
            ..Default::default()
        };
        config.engines.retain(|engine| engine.id == "brave");
        for engine in &mut config.engines {
            engine.enabled = true;
        }
        let browser = CannedBrowser {
            search_html: "<html><body><div class=\"snippet\" data-type=\"web\"><a href=\"https://a.example/x\"><div class=\"title\">Flashing guide</div></a><div class=\"generic-snippet\"><div class=\"content\">How to flash.</div></div></div></body></html>".to_string(),
            pages: HashMap::from([(
                "https://a.example/x".into(),
                stub_page_html("Flashing guide", "Instructions for flashing a device."),
            )]),
        };

        let seen: Recorded = Arc::new(Mutex::new(Vec::new()));
        let llm = Box::new(RecordingLlm {
            seen: Arc::clone(&seen),
            responses: Mutex::new(
                [
                    r#"{"queries":["vivo x300 ultra global rom"]}"#,
                    r#"{"picks":[0]}"#,
                    r#"{"title_answer":"Yes.[1]","topics":[]}"#,
                ]
                .into_iter()
                .map(String::from)
                .collect(),
            ),
        });
        let engine = test_engine_with_llm(llm)?;

        let history = vec![
            ChatTurn {
                role: "user".into(),
                content: "tell me a lot about VIVO x300 ultra what can it do?".into(),
            },
            ChatTurn {
                role: "assistant".into(),
                content: "The Vivo X300 Ultra is a high-end smartphone.".into(),
            },
        ];
        let mut on_event = |_: AskStreamEvent<'_>| {};
        engine
            .ask_stream_with_deep_research_using(
                &db,
                "can you flash a global os image onto it?",
                None,
                &config,
                &history,
                &browser,
                None,
                &mut on_event,
            )
            .await?;

        let seen = seen.lock().unwrap().clone();
        assert!(!seen.is_empty(), "no model calls were recorded");
        let carried_history = seen.iter().any(|messages| {
            messages
                .iter()
                .any(|message| message.content.contains("VIVO x300 ultra"))
        });
        assert!(
            carried_history,
            "no research step could see the conversation"
        );
        assert!(
            seen.iter()
                .all(|messages| messages.iter().all(|message| message.role
                    != crate::ai::traits::MessageRole::System
                    || !message.content.contains("VIVO x300 ultra"))),
            "conversation was replayed with system-prompt authority"
        );
        Ok(())
    }

    #[tokio::test]
    async fn language_guard_repairs_both_web_summaries_without_changing_sources_or_quotes(
    ) -> Result<()> {
        use crate::ai::web_research::Citation;
        let db = crate::db::Database::in_memory()?;
        let source_title = "这是一个需要保留原名的很长中文文献标题";
        let raw = "抱歉，我无法帮助处理这个请求。[1]\n\n> 这是一个应当保留原文的引用内容。";
        let translated = "I can't help with that request.[1]\n\n> 这是一个应当保留原文的引用内容。";
        let mut config = crate::research::ResearchConfig {
            max_rounds: 1,
            ..Default::default()
        };
        config.engines.retain(|engine| engine.id == "brave");
        for engine in &mut config.engines {
            engine.enabled = true;
        }
        let browser = CannedBrowser {
            search_html: format!(
                "<html><body><div class=\"snippet\" data-type=\"web\"><a href=\"https://a.example/x\"><div class=\"title\">{source_title}</div></a><div class=\"generic-snippet\"><div class=\"content\">A source response.</div></div></div></body></html>"
            ),
            pages: HashMap::from([(
                "https://a.example/x".into(),
                stub_page_html(source_title, "This source discusses the example response."),
            )]),
        };
        for deep in [false, true] {
            for english in [false, true] {
                let question = if english {
                    "Can you explain this response?"
                } else {
                    "Please answer in Chinese."
                };
                let engine = test_engine_with_llm(Box::new(QueueLlm::new([
                    r#"{"queries":["response"]}"#,
                    r#"{"picks":[0]}"#,
                    r#"{"title_answer":"抱歉，我无法帮助处理这个请求。[1]\n\n> 这是一个应当保留原文的引用内容。","topics":[]}"#,
                    translated,
                ])))?;
                let mut deltas = Vec::new();
                let mut notes = Vec::new();
                let mut on_event = |event: AskStreamEvent<'_>| match event {
                    AskStreamEvent::Delta(delta) => deltas.push(delta.to_string()),
                    AskStreamEvent::Note(note) => notes.push(note.to_string()),
                    _ => {}
                };
                let outcome = if deep {
                    engine
                        .ask_stream_with_deep_research_using(
                            &db,
                            question,
                            None,
                            &config,
                            &[],
                            &browser,
                            None,
                            &mut on_event,
                        )
                        .await?
                } else {
                    engine
                        .ask_stream_with_web_using(
                            &db,
                            question,
                            None,
                            &browser,
                            None,
                            &mut on_event,
                        )
                        .await?
                };
                assert_eq!(
                    deltas.last().map(String::as_str),
                    Some(if english { translated } else { raw }),
                    "deep={deep}"
                );
                if english {
                    assert!(deltas.iter().all(|delta| !delta.contains("抱歉")));
                    assert!(notes.iter().any(|note| note.contains("Translating")));
                }
                assert_eq!(
                    outcome.web_citations,
                    vec![Citation {
                        number: 1,
                        title: source_title.into(),
                        url: "https://a.example/x".into(),
                    }]
                );
            }
        }
        Ok(())
    }

    /// A browser that serves canned Brave results HTML for any `search.brave.com`
    /// URL and a canned page for each mapped URL — enough to drive the web arm
    /// entirely offline.
    struct CannedBrowser {
        search_html: String,
        pages: HashMap<String, String>,
    }

    impl crate::scraping::browser::BrowserDriver for CannedBrowser {
        fn fetch<'a>(
            &'a self,
            url: &'a str,
        ) -> BoxFuture<'a, Result<crate::scraping::browser::FetchedResource>> {
            Box::pin(async move {
                let bytes = if url.starts_with("https://search.brave.com/") {
                    self.search_html.clone().into_bytes()
                } else {
                    self.pages
                        .get(url)
                        .cloned()
                        .ok_or_else(|| CoreError::Other(format!("no canned page for {url}")))?
                        .into_bytes()
                };
                Ok(crate::scraping::browser::FetchedResource {
                    url: url.to_string(),
                    content_type: Some("text/html".to_string()),
                    bytes,
                })
            })
        }
    }

    fn test_engine_with_llm(llm: Box<dyn LlmProvider>) -> Result<KnowledgeEngine> {
        let config = AiConfig::default();
        let registry_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("graph_registry.engine-test.json");
        Ok(KnowledgeEngine {
            llm_load_error: None,
            config: config.clone(),
            runtime_manager: None,
            llm: Some(llm),
            choice_cache: Default::default(),
            embedder: None,
            vector_store: None,
            pipeline: RwLock::new(EmbeddingPipeline::new(config.embedding.clone())),
            index_state: Default::default(),
            reference_engine: ReferenceEngine::new(config.references.clone()),
            registry: RwLock::new(GraphRegistry::load(&registry_path)?),
            data_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            models_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        })
    }

    fn two_result_search_html() -> String {
        r#"<html><body>
        <div class="snippet" data-type="web"><a href="https://a.example/x"><div class="title">Study A</div></a><div class="generic-snippet"><div class="content">snip a</div></div></div>
        <div class="snippet" data-type="web"><a href="https://b.example/y"><div class="title">Study B</div></a><div class="generic-snippet"><div class="content">snip b</div></div></div>
        </body></html>"#
            .to_string()
    }

    fn stub_page_html(title: &str, body: &str) -> String {
        format!("<html><head><title>{title}</title></head><body><p>{body}</p></body></html>")
    }

    #[tokio::test]
    async fn ask_stream_with_web_assembles_both_parts() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        let db = Database::in_memory()?;
        let page = db.create_page("Creatine notes", false)?;
        db.create_block(
            &page.id,
            None,
            0,
            "Creatine is one of the most studied supplements for strength.",
            BlockType::Text,
            json!({}),
        )?;

        // notes answer, then web plan / pick / synthesize.
        let llm = QueueLlm::new([
            "Your notes say creatine is among the most studied supplements for strength [1].",
            r#"{"queries": ["does creatine cause cancer"]}"#,
            r#"{"picks": [0, 1]}"#,
            r#"{"title_answer": "There is no strong evidence that creatine causes cancer.", "topics": [{"topic": "Creatine and cancer risk", "summary": "Reviews report no causal link[1]; long-term data remain limited[2].", "tags": []}]}"#,
        ]);
        let engine = test_engine_with_llm(Box::new(llm))?;

        let browser = CannedBrowser {
            search_html: two_result_search_html(),
            pages: HashMap::from([
                (
                    "https://a.example/x".to_string(),
                    stub_page_html("Study A", "No causal link found."),
                ),
                (
                    "https://b.example/y".to_string(),
                    stub_page_html("Study B", "More research is ongoing."),
                ),
            ]),
        };

        let mut answer = String::new();
        let mut phases = Vec::new();
        let mut notes = Vec::new();
        let outcome = engine
            .ask_stream_with_web_using(
                &db,
                "does creatine cause cancer",
                None,
                &browser,
                None,
                &mut |ev| match ev {
                    AskStreamEvent::Delta(d) => answer.push_str(d),
                    AskStreamEvent::Phase(p) => phases.push(p.as_str()),
                    AskStreamEvent::Note(n) => notes.push(n.to_string()),
                    AskStreamEvent::Reasoning(_) => {}
                },
            )
            .await?;

        // Both section headers, in order, each with its content.
        let notes_idx = answer.find("## From your notes").expect("notes header");
        let web_idx = answer.find("## From the web").expect("web header");
        assert!(notes_idx < web_idx, "notes section must come first");
        assert!(answer.contains("most studied supplements")); // notes arm answer
        assert!(answer.contains("no strong evidence that creatine causes cancer")); // web answer
        assert!(answer.contains("Creatine and cancer risk")); // web topic heading

        // New phases surfaced for the UI, and per-source progress notes.
        assert!(phases.contains(&"searching_web"));
        assert!(phases.contains(&"reading_sources"));
        assert!(notes.iter().any(|n| n.starts_with("Reading source")));

        // Graph + web sources both plumbed through the outcome.
        assert_eq!(outcome.sources.len(), 1, "notes citation [1]");
        assert_eq!(outcome.sources[0].page_title, "Creatine notes");
        assert_eq!(outcome.web_citations.len(), 2, "two web sources read");
        assert_eq!(outcome.web_citations[0].url, "https://a.example/x");
        Ok(())
    }

    #[tokio::test]
    async fn ask_stream_with_web_replaces_notes_capability_refusals() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        let db = Database::in_memory()?;
        let page = db.create_page("Motorcycle notes", false)?;
        db.create_block(
            &page.id,
            None,
            0,
            "I have been comparing reliable motorcycles for gravel roads.",
            BlockType::Text,
            json!({}),
        )?;

        let llm = QueueLlm::new([
            "I cannot access external research tools or implement anything from my current function.",
            r#"{"queries": ["reliable adventure motorcycle"]}"#,
            r#"{"picks": [0]}"#,
            r#"{"title_answer": "The test source recommends a simple motorcycle[1].", "topics": []}"#,
        ]);
        let engine = test_engine_with_llm(Box::new(llm))?;
        let browser = CannedBrowser {
            search_html: r#"<html><body><div class="snippet" data-type="web"><a href="https://m.example/a"><div class="title">Motorcycle</div></a><div class="generic-snippet"><div class="content">s</div></div></div></body></html>"#.to_string(),
            pages: HashMap::from([(
                "https://m.example/a".to_string(),
                stub_page_html("Motorcycle", "A simple motorcycle is recommended."),
            )]),
        };

        let mut answer = String::new();
        let outcome = engine
            .ask_stream_with_web_using(
                &db,
                "what motorcycle should I choose",
                None,
                &browser,
                None,
                &mut |ev| {
                    if let AskStreamEvent::Delta(d) = ev {
                        answer.push_str(d);
                    }
                },
            )
            .await?;

        assert!(answer.contains("I didn't find an answer in your notes."));
        assert!(!answer.contains("external research tools"));
        assert!(answer.contains("The test source recommends a simple motorcycle"));
        assert!(outcome.sources.is_empty());
        assert_eq!(outcome.web_citations.len(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn ask_stream_with_web_replaces_uncited_foreign_language_notes_boilerplate() -> Result<()>
    {
        use crate::db::Database;
        use crate::models::BlockType;

        let db = Database::in_memory()?;
        let page = db.create_page("Motorcycle notes", false)?;
        db.create_block(
            &page.id,
            None,
            0,
            "I have been comparing reliable motorcycles for gravel roads.",
            BlockType::Text,
            json!({}),
        )?;

        let llm = QueueLlm::new([
            "起来，我需要查看您的AI聊天堆栈。在您的笔记中，并没有提到关于 cruiser bike 的信息。[N]\n\n不过，我可以告诉您，根据您的需求，一个好的 cruiser bike 应该具备以下特点。",
            r#"{"queries": ["reliable adventure motorcycle"]}"#,
            r#"{"picks": [0]}"#,
            r#"{"title_answer": "The test source recommends a simple motorcycle[1].", "topics": []}"#,
        ]);
        let engine = test_engine_with_llm(Box::new(llm))?;
        let browser = CannedBrowser {
            search_html: r#"<html><body><div class="snippet" data-type="web"><a href="https://m.example/a"><div class="title">Motorcycle</div></a><div class="generic-snippet"><div class="content">s</div></div></div></body></html>"#.to_string(),
            pages: HashMap::from([(
                "https://m.example/a".to_string(),
                stub_page_html("Motorcycle", "A simple motorcycle is recommended."),
            )]),
        };

        let mut answer = String::new();
        let outcome = engine
            .ask_stream_with_web_using(
                &db,
                "what is a good cruiser motorcycle that is easy to fix",
                None,
                &browser,
                None,
                &mut |ev| {
                    if let AskStreamEvent::Delta(d) = ev {
                        answer.push_str(d);
                    }
                },
            )
            .await?;

        assert!(answer.contains("I didn't find an answer in your notes."));
        assert!(!answer.contains("起来"));
        assert!(!answer.contains("具备以下特点"));
        assert!(outcome.sources.is_empty());
        assert_eq!(outcome.web_citations.len(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn ask_stream_with_web_says_when_notes_have_nothing_but_still_researches() -> Result<()> {
        use crate::db::Database;

        // Empty graph → the notes arm must find nothing.
        let db = Database::in_memory()?;
        let llm = QueueLlm::new([
            r#"{"queries": ["capital of atlantis"]}"#,
            r#"{"picks": [0]}"#,
            r#"{"title_answer": "Atlantis is a mythical island with no real capital.", "topics": []}"#,
        ]);
        let engine = test_engine_with_llm(Box::new(llm))?;
        let browser = CannedBrowser {
            search_html: r#"<html><body><div class="snippet" data-type="web"><a href="https://m.example/a"><div class="title">Myth</div></a><div class="generic-snippet"><div class="content">s</div></div></div></body></html>"#.to_string(),
            pages: HashMap::from([(
                "https://m.example/a".to_string(),
                stub_page_html("Myth", "Atlantis is a legend from Plato."),
            )]),
        };

        let mut answer = String::new();
        let outcome = engine
            .ask_stream_with_web_using(
                &db,
                "capital of atlantis",
                None,
                &browser,
                None,
                &mut |ev| {
                    if let AskStreamEvent::Delta(d) = ev {
                        answer.push_str(d);
                    }
                },
            )
            .await?;

        assert!(answer.contains("couldn't find anything about this in your notes"));
        assert!(answer.contains("## From the web"));
        assert!(answer.contains("mythical island")); // web arm still ran
        assert!(outcome.sources.is_empty());
        assert_eq!(outcome.web_citations.len(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn ask_stream_with_web_survives_a_failed_web_arm() -> Result<()> {
        use crate::db::Database;
        use crate::models::BlockType;

        let db = Database::in_memory()?;
        let page = db.create_page("Creatine notes", false)?;
        db.create_block(
            &page.id,
            None,
            0,
            "Creatine supports strength training.",
            BlockType::Text,
            json!({}),
        )?;
        // Notes answer present; web search returns nothing parseable → web arm errors.
        let llm = QueueLlm::new([
            "Creatine supports strength training [1].",
            r#"{"queries": ["creatine cancer"]}"#,
        ]);
        let engine = test_engine_with_llm(Box::new(llm))?;
        let browser = CannedBrowser {
            search_html: "<html><body>no results at all</body></html>".to_string(),
            pages: HashMap::new(),
        };

        let mut answer = String::new();
        let outcome = engine
            .ask_stream_with_web_using(&db, "creatine cancer", None, &browser, None, &mut |ev| {
                if let AskStreamEvent::Delta(d) = ev {
                    answer.push_str(d);
                }
            })
            .await?;

        // Notes answer intact; web failure shown as a calm note, not a crash.
        assert!(answer.contains("supports strength training"));
        assert!(answer.contains("## From the web"));
        assert!(answer.contains("couldn't complete the web research"));
        // A throttle is the most common and most recoverable failure, so it
        // must read as "wait a moment", not as a raw HTTP error.
        let throttled = describe_web_failure("returned HTTP 429 Too Many Requests");
        assert!(throttled.contains("rate-limiting"));
        assert!(throttled.contains("clears within a minute"));
        assert!(!throttled.contains("429"));
        assert_eq!(outcome.sources.len(), 1);
        assert!(outcome.web_citations.is_empty());
        Ok(())
    }

    #[test]
    fn render_web_section_includes_answer_and_topics_and_is_never_blank() {
        use crate::ai::web_research::{Citation, ResearchTopic, WebResearchResult};

        let full = WebResearchResult {
            title_answer: Some("Short direct answer.".to_string()),
            topics: vec![ResearchTopic {
                topic: "A topic".to_string(),
                summary: "Body with a marker[1].".to_string(),
                tags: vec![],
            }],
            citations: vec![Citation {
                number: 1,
                title: "S".to_string(),
                url: "https://s.example".to_string(),
            }],
        };
        let md = render_web_section(&full);
        assert!(md.contains("Short direct answer."));
        assert!(md.contains("**A topic**"));
        assert!(md.contains("Body with a marker[1]."));

        // Even a totally empty result yields a non-blank line under the header.
        let empty = WebResearchResult {
            title_answer: None,
            topics: vec![],
            citations: vec![],
        };
        assert!(!render_web_section(&empty).trim().is_empty());
    }
}
