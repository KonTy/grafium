use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::Manager;

use super::super::{
    knowledge::KnowledgeState, library_index::LibraryIndexState, theme_native_tests::javascript,
};

async fn exercise(
    window: tauri::WebviewWindow,
    endpoint: String,
    model: String,
    local_path: Option<std::path::PathBuf>,
) -> Result<(), String> {
    let path = super::settings_path(window.app_handle())?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|error| error.to_string())?;
    let legacy = serde_json::to_vec(&serde_json::json!({
        "connections": [],
        "defaultModel": { "connectionId": "legacy", "modelId": "legacy" },
        "defaultLoadedConnectionId": "legacy",
    }))
    .unwrap();
    std::fs::write(&path, &legacy).map_err(|error| error.to_string())?;
    let loaded = super::load_settings(window.app_handle())?;
    if loaded.default_model.is_some()
        || loaded.default_loaded_connection_id.as_deref() != Some("legacy")
        || std::fs::read(&path).map_err(|error| error.to_string())? != legacy
    {
        return Err(
            "Reading a loaded default changed or activated the older app's fixed default".into(),
        );
    }
    let settings = serde_json::json!({
        "id": "synthetic-live-check", "name": "Synthetic live endpoint",
        "baseUrl": endpoint, "apiKey": null, "models": [],
    });
    let expected_reasoning = std::env::var("GRAFIUM_CHAT_TEST_REASONING").ok();
    let expected_assessment = std::env::var("GRAFIUM_CHAT_TEST_ASSESSMENT").ok();
    let script = format!(
        r#"
        window.__chatProbe = {{ done: false }};
        void (async () => {{
            const internals = window.__TAURI_INTERNALS__;
            const invoke = internals.invoke;
            const connection = {settings};
            const expectedReasoning = {expected_reasoning};
            const expectedAssessment = {expected_assessment};
            let selected;
            let outcome;
            let released = false;
            const releaseReservation = async () => {{
                if (selected?.owned_by !== "spark-model-gateway" || released) return;
                const release = [...document.querySelectorAll(".assistant-conversation button")]
                    .find(button => button.textContent.trim() === "Release reservation");
                if (!release || release.disabled) throw new Error("Native Chat release control is unavailable");
                release.click();
                const deadline = Date.now() + 20000;
                while (Date.now() < deadline &&
                    !document.querySelector(".assistant-conversation")?.textContent.includes("This conversation's reservation was released.")) {{
                    await new Promise(resolve => setTimeout(resolve, 100));
                }}
                if (!document.querySelector(".assistant-conversation")?.textContent.includes("This conversation's reservation was released.")) {{
                    throw new Error("The native conversation reservation was not released");
                }}
                released = true;
            }};
            try {{
            const catalog = await invoke("discover_chat_models", {{ connection }});
            selected = catalog.find(model => model.id === {model});
            if (!selected) throw new Error("Requested live model is not in the catalog");
            connection.models = catalog;
            await invoke("save_chat_model_settings", {{
                settings: {{ connections: [connection],
                    defaultLoadedConnectionId: selected.owned_by === "spark-model-gateway" ? connection.id : null,
                    defaultModel: selected.owned_by === "spark-model-gateway" ? null : {{ connectionId: connection.id, modelId: selected.id }} }}
            }});
            const waitFor = async (read, timeout = 20000) => {{
                const deadline = Date.now() + timeout;
                while (Date.now() < deadline) {{
                    const value = read();
                    if (value) return value;
                    await new Promise(resolve => setTimeout(resolve, 100));
                }}
                throw new Error("Native Chat UI did not reach its expected state: " +
                    document.querySelector(".assistant-conversation")?.textContent);
            }};
            await waitFor(() => document.querySelector(".sidebar"));
            window.dispatchEvent(new CustomEvent("navigate-page", {{ detail: "__chat__" }}));
            const picker = await waitFor(() => document.querySelector('select[aria-label="Chat model"]'));
            await waitFor(() => picker.value.includes(selected.id));
            const context = document.querySelector('select[aria-label="Context"]');
            if (!context) throw new Error("No native notes-context picker");
            context.value = "none";
            context.dispatchEvent(new Event("change", {{ bubbles: true }}));
            const input = document.querySelector('textarea[aria-label="Message"]');
            input.value = "Reply with exactly READY and nothing else.";
            input.dispatchEvent(new Event("input", {{ bubbles: true }}));
            const send = await waitFor(() => {{
                const button = document.querySelector('button[aria-label="Send"]');
                return button && !button.disabled ? button : null;
            }});
            send.click();
            await waitFor(() => document.querySelector(".assistant-conversation .msg"));
            if (expectedReasoning) {{
                const thinking = await waitFor(() => {{
                    const node = document.querySelector("details.model-reasoning");
                    return node?.textContent.includes(expectedReasoning) ? node : null;
                }});
                if (thinking.open) throw new Error("Thinking must start collapsed");
                thinking.querySelector("summary").click();
                if (!thinking.open) throw new Error("Thinking could not be expanded");
            }}
            await waitFor(() => document.querySelector('button[aria-label="Send"]'), 1220000);
            const messages = [...document.querySelectorAll(".assistant-conversation .msg")].map(node => node.textContent);
            const errors = [...document.querySelectorAll(".assistant-conversation [role=alert]")].map(node => node.textContent);
            let saved;
            const persistenceDeadline = Date.now() + 20000;
            while (!saved && Date.now() < persistenceDeadline) {{
                const threads = await invoke("list_chat_threads", {{}});
                saved = threads.find(thread => thread.modelSelectionJson);
                if (!saved) await new Promise(resolve => setTimeout(resolve, 100));
            }}
            if (!saved) throw new Error("Native chat did not persist its model selection");
            if (expectedReasoning) {{
                const thinking = document.querySelector("details.model-reasoning");
                if (!thinking || thinking.querySelector(".shimmer") ||
                    !thinking.querySelector("summary").textContent.includes("Model thinking")) {{
                    throw new Error("Native thinking activity did not settle");
                }}
                const stored = await invoke("load_chat_thread", {{ threadId: saved.id }});
                if (JSON.stringify(stored).includes(expectedReasoning)) {{
                    throw new Error("Model thinking leaked into saved Chat");
                }}
            }}
            outcome = {{ messages, errors, savedSelection: JSON.parse(saved.modelSelectionJson) }};
            if (expectedAssessment !== null) {{
                const rubric = "Assess independently and consider human alternatives. SYNTHETIC-ASSESSMENT-RUBRIC";
                await invoke("ai_set_config", {{ payload: {{
                    enabled: true, mode: "local", local_provider: "openai_compatible",
                    local_base_url: connection.baseUrl, llm_model: selected.id,
                    embedding_model: "synthetic-embedding", writing_analysis_prompt: rubric,
                }} }});
                const savedConfig = await invoke("ai_get_config");
                if (savedConfig.writing_analysis_prompt !== rubric) throw new Error("Assessment prompt did not persist");
                window.dispatchEvent(new CustomEvent("toggle-reference-panel"));
                const tab = await waitFor(() => [...document.querySelectorAll('[role="tab"]')]
                    .find(node => node.textContent.trim() === "Analysis"));
                tab.click();
                const panel = await waitFor(() => document.querySelector(".analysis-panel"));
                const method = panel.querySelector("select");
                method.value = "ai";
                method.dispatchEvent(new Event("change", {{ bubbles: true }}));
                const sample = document.createElement("p");
                sample.textContent = "We walked along the river and watched the birds settle on the water. " +
                    "The wind was cold but the sun warmed our hands as we stopped near the bridge. " +
                    "I took a photograph of the old boats and then we turned back toward the village.";
                document.body.append(sample);
                const range = document.createRange();
                range.selectNodeContents(sample);
                const selection = window.getSelection();
                selection.removeAllRanges();
                selection.addRange(range);
                document.dispatchEvent(new Event("selectionchange"));
                const analyze = [...panel.querySelectorAll("button")]
                    .find(node => node.textContent.trim() === "Selected text");
                analyze.click();
                await waitFor(() => panel.querySelector('[aria-label="LLM explanation"]'), 30000);
                const gauges = [...panel.querySelectorAll(".pair .gauge strong")].map(node => node.textContent);
                if (gauges.length !== 2 || gauges[1] !== expectedAssessment + "%") {{
                    throw new Error("Independent native estimates were not displayed: " + panel.textContent);
                }}
                if (!panel.querySelector("blockquote")?.textContent.includes("We walked along the river") ||
                    !panel.textContent.includes("Statistical watermark: not verified")) {{
                    throw new Error("Native assessment evidence or watermark limitation was missing");
                }}
                outcome.assessmentScore = gauges[1];
                sample.remove();
            }}
            const localPath = {local_path};
            if (localPath) {{
                await releaseReservation();
                const localOption = [...picker.options].find(option => {{
                    try {{ return JSON.parse(option.value).localModelPath === localPath; }} catch {{ return false; }}
                }});
                if (!localOption) throw new Error("The native GGUF catalog did not expose the model");
                picker.value = localOption.value;
                picker.dispatchEvent(new Event("change", {{ bubbles: true }}));
                const library = await invoke("library_chat_available", {{
                    modelSelection: {{ localModelPath: localPath }}, conversationId: saved.id,
                }});
                if (!library.available) throw new Error("The selected embedded model was rejected by the Library privacy gate");
                input.value = "Reply with exactly READY and nothing else.";
                input.dispatchEvent(new Event("input", {{ bubbles: true }}));
                (await waitFor(() => {{
                    const button = document.querySelector('button[aria-label="Send"]');
                    return button && !button.disabled ? button : null;
                }})).click();
                await waitFor(() => document.querySelectorAll(".assistant-conversation .msg").length >= 4);
                await waitFor(() => document.querySelector('button[aria-label="Send"]'), 180000);
                outcome.localMessages = [...document.querySelectorAll(".assistant-conversation .msg")].slice(2).map(node => node.textContent);
                outcome.errors.push(...[...document.querySelectorAll(".assistant-conversation [role=alert]")].map(node => node.textContent));
                let localSaved;
                const deadline = Date.now() + 20000;
                while (!localSaved && Date.now() < deadline) {{
                    localSaved = (await invoke("list_chat_threads", {{}})).find(thread => {{
                        try {{ return JSON.parse(thread.modelSelectionJson).localModelPath === localPath; }} catch {{ return false; }}
                    }});
                    if (!localSaved) await new Promise(resolve => setTimeout(resolve, 100));
                }}
                if (!localSaved) throw new Error("Native embedded selection was not persisted");
                outcome.localSavedSelection = JSON.parse(localSaved.modelSelectionJson);
            }}
            }} finally {{
                await releaseReservation();
            }}
            window.__chatProbe = {{ done: true, ...outcome }};
        }})().catch(error => {{ window.__chatProbe = {{ done: true, error: String(error) }}; }});
        "started";
    "#,
        model = serde_json::to_string(&model).unwrap(),
        local_path = serde_json::to_string(&local_path).unwrap(),
        expected_reasoning = serde_json::to_string(&expected_reasoning).unwrap(),
        expected_assessment = serde_json::to_string(&expected_assessment).unwrap(),
    );
    // Let the compiled application finish its ordinary startup before driving it.
    tokio::time::sleep(Duration::from_secs(3)).await;
    javascript(&window, &script).await?;
    for _ in 0..1270 {
        let value = javascript(&window, "JSON.stringify(window.__chatProbe || null)").await?;
        let result: serde_json::Value =
            serde_json::from_str(&value).map_err(|error| error.to_string())?;
        if result["done"] == true {
            if let Some(error) = result["error"].as_str() {
                return Err(error.into());
            }
            if expected_assessment.is_some() {
                let config_path = window
                    .app_handle()
                    .path()
                    .app_data_dir()
                    .map_err(|error| error.to_string())?
                    .join("knowledge/ai_config.json");
                let saved: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(config_path).map_err(|error| error.to_string())?,
                )
                .map_err(|error| error.to_string())?;
                if !saved["writing_analysis_prompt"]
                    .as_str()
                    .is_some_and(|prompt| prompt.contains("SYNTHETIC-ASSESSMENT-RUBRIC"))
                {
                    return Err(
                        "The assessment rubric was not saved to the isolated config file".into(),
                    );
                }
            }
            if result["errors"]
                .as_array()
                .is_none_or(|errors| !errors.is_empty())
            {
                return Err(format!("Native Chat errors: {}", result["errors"]));
            }
            if !result["messages"].as_array().is_some_and(|messages| {
                messages
                    .iter()
                    .any(|message| message.as_str().is_some_and(|text| text.contains("READY")))
            }) {
                return Err("The native Chat UI did not display the real endpoint answer".into());
            }
            if result["savedSelection"]["modelId"] != model {
                return Err("Native Chat saved a different model".into());
            }
            if local_path.is_some()
                && !result["localMessages"].as_array().is_some_and(|messages| {
                    messages
                        .iter()
                        .any(|message| message.as_str().is_some_and(|text| text.contains("READY")))
                })
            {
                return Err("Native Chat did not display the embedded model's answer".into());
            }
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Err("Native Chat live proof timed out".into())
}

#[test]
#[ignore = "requires a desktop display and an explicitly selected live endpoint; run alone"]
fn native_chat_model_endpoint() {
    let endpoint =
        std::env::var("GRAFIUM_CHAT_TEST_ENDPOINT").expect("Set GRAFIUM_CHAT_TEST_ENDPOINT");
    let model = std::env::var("GRAFIUM_CHAT_TEST_MODEL").expect("Set GRAFIUM_CHAT_TEST_MODEL");
    let model_file = std::env::var_os("GRAFIUM_CHAT_TEST_GGUF").map(std::path::PathBuf::from);
    let home = match model_file.as_ref() {
        Some(path) => tempfile::tempdir_in(path.parent().unwrap()).unwrap(),
        None => tempfile::tempdir().unwrap(),
    };
    for (name, directory) in [
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CACHE_HOME", "cache"),
    ] {
        let path = home.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::env::set_var(name, path);
    }
    let local_path = model_file.map(|source| {
        let directory = home.path().join("data/com.grafium.app/models");
        std::fs::create_dir_all(&directory).unwrap();
        let target = directory.join(source.file_name().unwrap());
        std::fs::hard_link(source, &target).unwrap();
        target
    });
    let native_enabled = local_path.is_some();
    if native_enabled {
        let executable = std::env::var_os("GRAFIUM_CHAT_TEST_WORKER")
            .expect("Set GRAFIUM_CHAT_TEST_WORKER to the built Grafium executable");
        let mut config = grafium_core::ai::worker::NativeHostConfig::new(
            executable.into(),
            grafium_core::ai::worker::WORKER_ARGUMENT,
        );
        config.force_cpu = true;
        config.inference_threads = Some(2);
        config.recovery_state_dir = Some(home.path().join("native-recovery"));
        grafium_core::model_runtime::native::configure_with_options(config).unwrap();
    }
    let graph = grafium_core::Graph::open(&home.path().join("graph")).unwrap();
    let knowledge_dir = home.path().join("data/com.grafium.app/knowledge");
    std::fs::create_dir_all(&knowledge_dir).unwrap();
    let engine = grafium_core::KnowledgeEngine::new(
        &knowledge_dir,
        grafium_core::ai::config::AiConfig {
            enabled: false,
            ..Default::default()
        },
    )
    .unwrap();
    crate::webkit_renderer::configure();
    gtk::glib::set_prgname(Some("grafium"));
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows[0].title = "Grafium isolated Chat endpoint proof".into();
    let outcome = Arc::new(Mutex::new(None));
    let result = outcome.clone();
    let app = tauri::Builder::default()
        .any_thread()
        .manage(super::super::startup::StartupWindow::default())
        .manage(crate::AppState {
            graph: Arc::new(Mutex::new(graph)),
            watcher: Mutex::new(None),
        })
        .manage(KnowledgeState {
            engine: Arc::new(tokio::sync::RwLock::new(Some(engine))),
            cancels: Default::default(),
        })
        .manage(LibraryIndexState::default())
        .manage(crate::private_reader::ReaderState::default())
        .invoke_handler(tauri::generate_handler![
            super::chat_model_settings,
            super::loaded_chat_model,
            super::chat_local_models,
            super::save_chat_model_settings,
            super::discover_chat_models,
            super::release_chat_model,
            super::super::assistant::assistant_chat,
            super::super::research::research_cancel,
            super::super::knowledge::ai_health_check,
            super::super::knowledge::ai_get_config,
            super::super::knowledge::ai_set_config,
            super::super::writing::ai_analyze_writing,
            super::super::writing::ai_cancel_writing,
            super::super::writing::ai_list_model_options,
            super::super::library_index::library_chat_available,
            super::super::library_index::library_index_status,
            super::super::chat::list_chat_threads,
            super::super::chat::load_chat_thread,
            super::super::chat::save_chat_thread,
            super::super::chat::chat_concurrency,
            super::super::theme::get_app_theme,
            super::super::theme::get_system_appearance,
            super::super::startup::reveal_startup_window,
            super::super::layout::get_layout_preferences,
            super::super::graph::get_graph_info,
            super::super::pages::get_page,
            super::super::pages::list_pages,
            super::super::pages::list_page_summaries,
            super::super::pages::count_pages,
            super::super::pages::get_parent_page,
            super::super::pages::get_child_pages,
            super::super::blocks::list_blocks,
            super::super::links::get_backlinks,
            super::super::favorites::list_favorites,
            super::super::favorites::record_page_open,
        ])
        .setup(move |app| {
            let window = app.get_webview_window("main").unwrap();
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let tested = exercise(window, endpoint, model, local_path).await;
                *result.lock().unwrap() = Some(tested);
                handle.exit(0);
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    assert_eq!(app.run_return(|_, _| {}), 0);
    if native_enabled {
        grafium_core::model_runtime::native::worker::shutdown().unwrap();
    }
    outcome
        .lock()
        .unwrap()
        .take()
        .expect("native proof did not finish")
        .unwrap();
}
