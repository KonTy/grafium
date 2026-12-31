# AI Setup And Privacy

AI is optional. Grafium's editor, journal, links, graph, tasks, flashcards,
search, imports, and sync work without an AI provider.

The **private reader** uses external books without adding their text or automatic
bookmarks to graph search, graph AI indexing, or Chat by default. Its offline speech path must not
fall back to cloud or system-default speech. Explicit voice downloads are separate
from synthesis and do not require book text. Manually writing a quotation or
`[[Book title]]` note in a journal does put that text into the normal graph and
its configured sync/AI scope. Library inside-search keeps its own index in app data. It uses on-device
embeddings only, local Whisper for transcripts, and title-only indexing for
network links. Library excerpts are sent only to a chat model running on this computer, and only when you choose
Chat's **Library** context for that request. See [[Help - Private Reader]] and
[[Help - Library]].

## Set up AI

**Settings → AI / Knowledge Engine** has four tabs, one per job:

- **Chat** — the models that write, summarize and answer. Choose where they
  come from: **Local (this computer)**, **Network** (a server such as Spark,
  vLLM, LM Studio or Ollama, with its connections and model list) or **Cloud**.
  The model picker beside Chat's prompt lists them
  together, each labelled **Local**, **Network** or **Cloud**.
- **Search** — the embedding model that finds related notes by meaning, and the
  index controls. It never writes text.
- **Transcription** — the Whisper or Cohere Transcribe model for audio and video
  import, with a download button. Whisper knows about 100 languages; Cohere
  Transcribe 2 Nano is small and accurate but knows only 14. With two or more
  models downloaded, **Compare two models** runs both on a file you choose.
- **Scanned PDFs** — shows whether Tesseract and poppler are installed for
  reading PDFs that have no text layer.

For additional Chat-only server models, open **Chat → Network**, where
**Chat model connections** lives. Add an OpenAI-compatible base URL ending in `/v1`, an optional API
key, and select **Find all models**. Discovery reads `GET /models` without
inference or note text. Enable the returned models, choose a default for new
chats, and **Save Chat models**. Each conversation has its own model picker.
Existing conversations keep their previous choice. Indexing, embedding,
transcription, and other AI defaults below are not replaced.

Below the connections, **Server for notes AI** is chosen from those same connections
(server and model); writing analysis and indexing use it. **Save Configuration** applies it
separately. Spark imports default new chats to **Use
currently loaded model**: readiness is read once per new conversation, never polled
per token. No ready or enabled loaded model means an actionable error, not a switch.

Chat's **On this computer** choices list GGUFs from the configured and default model
folders. Browse a specific file on another disk with **Choose GGUF file**, or refresh
after adding files. Grafium does not search the whole drive, import a duplicate, or
load weights during discovery. Each conversation pins its local path and reuses the
shared native worker with existing resource and acceleration settings. Missing or
unusable files are reported; there is no fallback to an endpoint.

Connections and keys are stored in the app configuration, outside graphs and
graph sync; keys are not encrypted at rest. Protect your device account and
configuration backups. Server requests include the explicit notes context,
question, and permitted conversation history. A LAN or VPN server is still
off-device and cannot receive private Library context. There is no automatic
cloud fallback. Use HTTPS or a trusted encrypted VPN for remote endpoints.
Spark reservations persist until you explicitly release that conversation
beside its prompt; Grafium never releases another conversation's reservation.

1. Open **Settings → AI / Knowledge Engine**.
2. Choose how the model runs:
   - **Embedded local model:** select compatible GGUF model files. Inference
     stays on this computer after the model is available, but model downloads
     still use the network.
   - **Ollama or another local server:** start the server, select its endpoint,
     and choose an exposed model.
   - **OpenAI-compatible endpoint:** enter an endpoint and credentials for a
     service you control or trust.
   - **Cloud provider:** configure the provider and API key, then select a
     generation model.
3. Test the connection before asking Chat to use it.
4. Configure **generation** and **embedding** models separately when available.
   Chat can work with keyword retrieval before embeddings are ready.
5. Index only graph content you intend to make available to AI.

**AI writing assessment prompt** has its own editable rubric and reset control.
Save Configuration applies it to Analysis and Writing assistance, not procedural
scoring, Chat, or concept linking. The backend retains the JSON/evidence contract.
The LLM estimate is uncalibrated and cannot prove authorship or verify a statistical
watermark. See [[Help - AI Analysis]] for research, coverage, and classroom limitations.

Model settings are validated by Grafium's shared model manager. The current
settings dialog stays the same; existing model paths and provider choices are
retained. A valid configuration can still be unavailable (for example, a model
file is missing or a server is offline); Grafium reports that rather than
silently selecting a different provider. If preparing or saving new settings
fails, your previous configuration stays active.

The shared library also supplies a settings schema for other frontends. Apps
choose their own storage, credentials and permitted providers; a common schema
does not mean their privacy policies are interchangeable. Managed model-file
removal is explicit and reversible; borrowed external model files are not deleted.

Local model setup may require substantial disk space, RAM, and GPU support.
Vulkan acceleration is optional but can make local inference much faster.
Grafium runs embedded models in a supervised worker. Closing the app stops
queued and active native work, requests shutdown, and terminates an unresponsive
worker after a grace period. Idle models and models replaced by another workload
are evicted rather than kept resident indefinitely.
Changing provider configuration releases an idle native model immediately.
An active transcription or other native job is left to finish; it is not
interrupted just because you changed the Chat provider.

Chat, embeddings, and transcription check memory before loading. Native device
queries run inside the supervised worker, not the editor process. Grafium selects
a specific dedicated GPU with a measured backend budget, including systems with
multiple GPUs, and binds the model to that device. A reported total heap is not
treated as free memory without a measured budget or matching vendor counters.
Integrated/shared-memory GPUs and unknown budgets conservatively use CPU.

For GGUF models, native fitting accounts for model tensors, KV cache, and compute
buffers. It may reduce GPU offload, but does not silently shorten the requested
context. Smaller decoding batches reduce peak memory. Host RAM estimates also use
available architecture metadata, with a conservative fallback for other models.
If GPU headroom is insufficient or cannot be measured, Grafium uses CPU and
displays a runtime warning, provided RAM is sufficient.
When the whole model fits, Grafium keeps full GPU offload; it does not treat
the runtime's "all layers" result as a CPU-only fit. A large model on CPU can
take minutes. Check the status menu's actual CPU/GPU result after a request,
not just whether the computer has a graphics card.

Active requests monitor RAM and the selected GPU's remaining headroom. On systems
with delegated Linux cgroup v2 memory controls, native workers receive their own
RAM/swap limits; supported Windows builds use Job Object memory limits. If hard
containment is unavailable, the app says so instead of claiming it is enforced.
Admission and pressure monitoring still apply. Hard RAM limits do not cap VRAM
or isolate the GPU driver from the OS.

## Automatic model recovery

No approval is needed for normal recovery. After an unexpected GPU worker exit,
Grafium allows one automatic recovery attempt when you next use that model.
It does not start inference just because you opened the status menu.
If recovery fails, Grafium remembers slower mode across restarts instead of
repeatedly retrying the failing setup. Slower mode keeps using the same local
model on CPU when enough RAM is available; it never switches to a cloud model.

Open the **Model & index status** icon beside Send for short status messages:

- **Automatic recovery is ready:** send your next request normally.
- **Trying faster mode:** no action is needed while that attempt runs.
- **Slower mode:** you can continue, or press **Try faster mode** for one more
  attempt. **Keep slower mode** skips a pending retry and remembers your choice.
- **Change model:** opens the AI section of Settings directly. Choose another
  model if this one still cannot run, then save.

Memory checks still apply to every attempt. Changing speed does not retry a
partially generated answer behind your back. If a request failed, its error and
any partial answer remain visible so you decide whether to send again.

### Technical details

Before a GPU attempt, Grafium durably records a recovery lease in its application
state, outside your graphs. It clears that lease only after observing the native
worker exit. A crash, reboot, timeout, or unconfirmed exit can therefore trigger
recovery on the next run. This is conservative:
an unconfirmed exit does not prove that the GPU caused it.

The automatic retry allowance is durably consumed before starting the worker,
not replenished by restarting Grafium or repeatedly checking status. An active
recovery record can remain visible until the worker exits cleanly; its presence
alone does not mean another retry is needed. Settings also has **Model recovery**
with the same per-model controls and expandable **Technical details**.
**Memory protection is limited on this computer** means the OS has not supplied
hard per-worker RAM containment. It is a separate system-configuration issue,
not a request to approve a model. Monitoring is not a substitute for a hard cap.
Do not delete recovery files to bypass a damaged journal; use CPU or a network
server and inspect the reported error instead.

Process isolation contains native application crashes, **not GPU driver or
kernel failures**. Memory checks are conservative estimates, not a guarantee
against an OS freeze. On an unstable driver, use CPU or an inference server on
another machine. Grafium never shuts down an independently managed Ollama or
OpenAI-compatible server when it closes.

## Choose context deliberately

- **Local graph** searches your notes; it does not mean a cloud provider will
  not receive the selected prompt and retrieved excerpts.
- **Internet** enables web search and Research. It is separate from where the
  model runs.
- Page, block, journal, graph, and Library scopes limit retrieval; they do not
  override the provider's handling after data is sent.

Never paste passwords, private keys, health records, or confidential material
into a cloud prompt unless you have decided that provider is appropriate.
Review citations and generated edits before saving them.

## Troubleshooting

- No answer: check the provider, model, endpoint, and API key in Settings.
- Local model is slow: check model size, memory, and GPU/Vulkan support.
- Slower mode: continue normally, or use **Change model** in Chat's status menu
  to select a smaller model. Diagnostic wording is under **Technical details**.
- Repeated native crashes: automatic retries stop. Choose a smaller model or
  CPU/network inference. **Try faster mode** requests one more attempt.
- No semantic results: configure an embedding model and run the graph index.
- Web research unavailable: switch source scope to **Internet**.

See [[Chat And Research]] for examples and [[Your Files]] for what stays on disk.
