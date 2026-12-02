//! Core AI traits — all providers implement these.
//! Designed for zero-cost abstraction: use `Box<dyn LlmProvider>` for runtime dispatch,
//! or generics for compile-time monomorphization in hot paths.

use serde::{Deserialize, Serialize};

use crate::error::Result;

pub use model_runtime::types::{
    AcceleratorStatus, BoxFuture, ChatMessage, CompletionDelta, CompletionOptions, Concurrency,
    MessageRole, TokenScores,
};

/// Result from a vector similarity search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    /// Unique identifier of the stored chunk.
    pub chunk_id: String,
    /// The graph this chunk belongs to.
    pub graph_id: String,
    /// Page ID within the graph.
    pub page_id: String,
    /// Block ID (if block-level granularity).
    pub block_id: Option<String>,
    /// Page title for display.
    pub page_title: String,
    /// The actual text content of the chunk.
    pub content: String,
    /// Cosine similarity score (0.0 - 1.0).
    pub score: f32,
    /// Additional metadata.
    pub metadata: serde_json::Value,
}

/// A chunk with its embedding, ready for storage.
#[derive(Debug, Clone)]
pub struct ChunkEmbedding {
    pub chunk_id: String,
    pub graph_id: String,
    pub page_id: String,
    pub block_id: Option<String>,
    pub page_title: String,
    pub content: String,
    pub embedding: Vec<f32>,
    pub metadata: serde_json::Value,
}

/// LLM provider trait — abstracts over Ollama, OpenAI, Anthropic, etc.
pub trait LlmProvider: Send + Sync {
    /// Generate a completion from a prompt.
    fn complete<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
    ) -> BoxFuture<'a, Result<String>>;

    /// Provider name for logging/config.
    fn name(&self) -> &str;

    /// Host identity for explicit native recovery; never included in prompts.
    fn native_model_path(&self) -> Option<&std::path::Path> {
        None
    }

    /// Check if the provider is available (connection test).
    fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>>;

    /// The model's context window in tokens, if the provider can report it.
    ///
    /// Used by the knowledge engine to size the retrieved-context budget so
    /// the assembled prompt cannot overflow the model's window (embedded
    /// llama.cpp hard-errors when the prompt token count reaches `n_ctx`).
    /// Remote providers that don't expose this cheaply return `None`, and
    /// callers fall back to a conservative default.
    fn context_window(&self) -> Option<usize> {
        None
    }

    /// Count the exact rendered prompt, including template and special tokens,
    /// without generating an answer. `None` means no tokenizer is available;
    /// tokenizer, transport, and cancellation errors must not become `None`.
    fn count_prompt_tokens<'a>(
        &'a self,
        _messages: &'a [ChatMessage],
        _options: &'a CompletionOptions,
    ) -> BoxFuture<'a, Result<Option<usize>>> {
        Box::pin(async { Ok(None) })
    }

    /// Per-token probabilities of `text` under this model, for authorship
    /// analysis. `None` when the provider cannot expose them.
    fn score_text<'a>(
        &'a self,
        _text: &'a str,
        _options: &'a CompletionOptions,
    ) -> BoxFuture<'a, Result<Option<TokenScores>>> {
        Box::pin(async { Ok(None) })
    }

    /// Whether this provider's model is a "reasoning" model that emits a
    /// `<think>…</think>` chain-of-thought before answering. Callers use this
    /// to request non-thinking mode where possible and to size the output
    /// token budget so the model still has room to answer *after* it thinks.
    /// Defaults to `false`; only the local llama.cpp provider inspects the
    /// model's chat template to detect it.
    fn supports_thinking(&self) -> bool {
        false
    }

    /// How many requests this provider can genuinely serve at once.
    ///
    /// The split is *transport*, not local-vs-cloud. Anything reached over
    /// HTTP — a cloud API, an Ollama box, a vLLM server, a DGX Spark on the
    /// LAN — handles its own batching, so several chats can run in parallel.
    /// The embedded llama.cpp path is different: one worker child, one model
    /// in VRAM, one request at a time. Asking it for two answers at once
    /// doesn't fail, it silently blocks, which looks exactly like a hang.
    ///
    /// Defaults to `Parallel` because that's true of every provider except
    /// the embedded one, which overrides it.
    fn concurrency(&self) -> Concurrency {
        Concurrency::Parallel
    }

    /// Same as `complete`, but reports incremental output through `on_token`
    /// as it's produced, for callers that want to show the model "thinking"
    /// live instead of a silent wait. Still returns the full text at the
    /// end, same as `complete`.
    ///
    /// Providers that can't stream (e.g. a plain non-SSE HTTP JSON API) can
    /// rely on this default: wait for the full response, then invoke
    /// `on_token` once with it — callers should treat "one big chunk" and
    /// "many small chunks" as equally valid. HTTP transports and `LocalLlm`
    /// override this with incremental streaming. Deltas remain provisional
    /// until the future succeeds; transport errors and cancellation are errors,
    /// not successful partial answers.
    fn complete_stream<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
        on_token: &'a mut (dyn FnMut(&str) + Send),
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            let text = self.complete(messages, options).await?;
            on_token(&text);
            Ok(text)
        })
    }

    /// Reasoning is a separate, transient display channel, not answer/history text.
    fn complete_stream_events<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
        on_delta: &'a mut (dyn FnMut(CompletionDelta<'_>) + Send),
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            self.complete_stream(messages, options, &mut |text| {
                on_delta(CompletionDelta::Text(text))
            })
            .await
        })
    }

    /// Reports whether this provider is actually using GPU acceleration, so
    /// the UI can warn about a silent CPU fallback. Only the embedded local
    /// provider knows this; all others return `None` (not applicable).
    fn accelerator_status(&self) -> Option<AcceleratorStatus> {
        None
    }
    /// Human-readable one-liner describing which compute backend this
    /// provider is running on (e.g. "Local LLM loaded on Vulkan GPU (AMD
    /// Radeon RX 7900 XTX) in 8.4s.", or a "⚠ falling back to CPU"
    /// warning). Optional — cloud providers have no meaningful backend
    /// to report, so their default is `None` and callers just skip
    /// showing the message. Native adapters report confirmed worker state.
    fn backend_summary(&self) -> Option<String> {
        None
    }

    /// Best-effort abort of any in-flight completion request. Default is
    /// a no-op: for cloud providers, dropping the completion future is
    /// sufficient — the HTTP client closes the socket and the request
    /// terminates on the wire. Native requests also carry cooperative flags
    /// watched by the shared worker supervisor, which can terminate a child
    /// when native code does not return. Providers may override this shortcut.
    fn abort_in_flight(&self) {}
}

/// Embedding model trait — separate from LLM because embedding models are different.
pub trait Embedder: Send + Sync {
    /// Generate embeddings for a batch of texts.
    /// Returns one vector per input text.
    fn embed<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Vec<Vec<f32>>>>;

    /// Embed a batch of *documents* (the indexed side of retrieval).
    ///
    /// Asymmetric embedding models (e.g. Nomic's `search_document:` /
    /// `search_query:` convention, or E5's `passage:` / `query:`) need the
    /// document and query sides prefixed differently or retrieval quality
    /// drops materially. The default delegates to [`embed`] for models that
    /// don't distinguish the two; providers that do should override both this
    /// and [`embed_query`].
    fn embed_documents<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Vec<Vec<f32>>>> {
        self.embed(texts)
    }

    /// Embed a single search *query* (the lookup side of retrieval). See
    /// [`embed_documents`] for why query and document sides differ.
    fn embed_query<'a>(&'a self, text: &'a str) -> BoxFuture<'a, Result<Vec<f32>>> {
        Box::pin(async move {
            let texts = [text.to_string()];
            let mut out = self.embed_queries(&texts).await?;
            out.pop().ok_or_else(|| {
                crate::error::CoreError::Other("embedder returned no vector for query".into())
            })
        })
    }

    /// Embed a batch of search *queries* (the lookup side of retrieval).
    /// Same asymmetry rationale as [`embed_documents`]; the default delegates
    /// to [`embed`].
    fn embed_queries<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Vec<Vec<f32>>>> {
        self.embed(texts)
    }

    /// Embedding dimension (needed for vector store initialization).
    fn dimension(&self) -> usize;

    /// Model name for logging.
    fn model_name(&self) -> &str;

    /// Stable identifier for anything that affects the *stored vector* but is
    /// not part of the hashed chunk text — chiefly the asymmetric document
    /// prefix this model family applies. It is folded into the content hash so
    /// that changing the prefix scheme (or switching to a family with a
    /// different one) invalidates previously-embedded chunks and forces a
    /// rewrite, rather than silently running prefixed queries against
    /// unprefixed documents. Default: empty (no prefix).
    fn embedding_scheme_id(&self) -> String {
        String::new()
    }
}

/// Vector store trait — abstracts over LanceDB, Qdrant, SQLite-vec, etc.
pub trait VectorStore: Send + Sync {
    /// Insert or update embeddings. Identity is (graph_id, chunk_id).
    fn upsert<'a>(&'a self, chunks: &'a [ChunkEmbedding]) -> BoxFuture<'a, Result<()>>;

    /// Find the top-k most similar chunks to the query embedding.
    /// `filter_graph_id`: optionally restrict to a specific graph.
    fn search<'a>(
        &'a self,
        query_embedding: &'a [f32],
        top_k: usize,
        filter_graph_id: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Vec<SearchResult>>>;

    /// Delete all chunks belonging to a specific page.
    fn delete_by_page<'a>(
        &'a self,
        graph_id: &'a str,
        page_id: &'a str,
    ) -> BoxFuture<'a, Result<()>>;

    /// Delete a specific set of chunks within a graph.
    fn delete_chunks<'a>(
        &'a self,
        graph_id: &'a str,
        chunk_ids: &'a [String],
    ) -> BoxFuture<'a, Result<()>>;

    /// Delete all chunks belonging to a specific graph.
    fn delete_by_graph<'a>(&'a self, graph_id: &'a str) -> BoxFuture<'a, Result<()>>;

    /// Total number of stored vectors.
    fn count<'a>(&'a self) -> BoxFuture<'a, Result<usize>>;

    /// Number of stored vectors belonging to a specific graph.
    fn count_for_graph<'a>(&'a self, graph_id: &'a str) -> BoxFuture<'a, Result<usize>>;

    fn list_page_ids<'a>(&'a self, graph_id: &'a str) -> BoxFuture<'a, Result<Vec<String>>> {
        let _ = graph_id;
        Box::pin(async {
            Err(crate::error::CoreError::Other(
                "Vector store does not support source reconciliation".into(),
            ))
        })
    }

    /// List `(chunk_id, content_hash)` for every stored chunk in a graph, so a
    /// fresh process can rebuild its in-memory hash cache from vectors that
    /// already exist on disk and avoid needlessly re-embedding unchanged
    /// content after a restart. Default: empty (no restore available).
    fn list_content_hashes<'a>(
        &'a self,
        graph_id: &'a str,
    ) -> BoxFuture<'a, Result<Vec<(String, String)>>> {
        let _ = graph_id;
        Box::pin(async move { Ok(Vec::new()) })
    }

    /// Every graph that has stored vectors. Default: none known.
    fn list_graph_ids<'a>(&'a self) -> BoxFuture<'a, Result<Vec<String>>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Return space freed by deletions to the filesystem. Default: no-op.
    fn compact<'a>(&'a self) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

#[cfg(test)]
mod prompt_count_tests {
    use super::*;

    struct ProviderWithoutTokenizer;

    impl LlmProvider for ProviderWithoutTokenizer {
        fn complete<'a>(
            &'a self,
            _messages: &'a [ChatMessage],
            _options: &'a CompletionOptions,
        ) -> BoxFuture<'a, Result<String>> {
            Box::pin(async { panic!("counting must not generate") })
        }

        fn name(&self) -> &str {
            "synthetic"
        }

        fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>> {
            Box::pin(async { panic!("counting must not probe a remote provider") })
        }
    }

    #[tokio::test]
    async fn provider_without_tokenizer_reports_none() {
        let provider: &dyn LlmProvider = &ProviderWithoutTokenizer;
        assert_eq!(
            provider
                .count_prompt_tokens(&[], &CompletionOptions::default())
                .await
                .unwrap(),
            None
        );
    }
}
