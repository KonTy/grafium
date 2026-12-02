import { invoke } from "@tauri-apps/api/core";

export type ChatModelSelection = { connectionId: string; modelId: string } | { localModelPath: string };
export interface LocalChatModel { localModelPath: string; name: string; sizeBytes: number }
export interface EndpointModel {
  id: string;
  name?: string | null;
  owned_by?: string | null;
  max_input_tokens?: number | null;
  max_output_tokens?: number | null;
}
export interface ChatConnection {
  id: string;
  name: string;
  baseUrl: string;
  apiKey?: string | null;
  models: EndpointModel[];
}
export interface ChatModelSettings {
  connections: ChatConnection[];
  defaultModel: ChatModelSelection | null;
  defaultLoadedConnectionId?: string | null;
}

export function chatModelSettings(): Promise<ChatModelSettings> {
  return invoke("chat_model_settings");
}
export async function saveChatModelSettings(settings: ChatModelSettings): Promise<void> {
  await invoke("save_chat_model_settings", { settings });
  window.dispatchEvent(new Event("chat-models-changed"));
}
export function discoverChatModels(connection: ChatConnection): Promise<EndpointModel[]> {
  return invoke("discover_chat_models", { connection });
}
export function chatLocalModels(): Promise<LocalChatModel[]> { return invoke("chat_local_models"); }
export async function defaultChatModel(settings: ChatModelSettings): Promise<ChatModelSelection | null> {
  return settings.defaultLoadedConnectionId
    ? invoke("loaded_chat_model", { connectionId: settings.defaultLoadedConnectionId })
    : settings.defaultModel ? { ...settings.defaultModel } : null;
}
export function isEmbeddedSelection(selection: ChatModelSelection | null | undefined): selection is { localModelPath: string } {
  return !!selection && "localModelPath" in selection;
}
export function releaseChatModel(selection: ChatModelSelection, conversationId: string): Promise<void> {
  return invoke("release_chat_model", { selection, conversationId });
}
export function modelSelectionValue(selection: ChatModelSelection | null | undefined): string {
  return selection ? JSON.stringify(selection) : "";
}
export function parseModelSelection(value: string | null | undefined): ChatModelSelection | null {
  if (!value) return null;
  const parsed: unknown = JSON.parse(value);
  if (parsed && typeof parsed === "object" && "localModelPath" in parsed) {
    if (typeof parsed.localModelPath !== "string" || !parsed.localModelPath.trim()) throw new Error("Invalid saved local Chat model.");
    return { localModelPath: parsed.localModelPath };
  }
  if (!parsed || typeof parsed !== "object" || !("connectionId" in parsed) || !("modelId" in parsed)
    || typeof parsed.connectionId !== "string" || typeof parsed.modelId !== "string"
    || !parsed.connectionId.trim() || !parsed.modelId.trim()) throw new Error("Invalid saved Chat model selection.");
  return { connectionId: parsed.connectionId, modelId: parsed.modelId };
}
export function selectedEndpointModel(settings: ChatModelSettings, selection: ChatModelSelection | null | undefined) {
  if (!selection || isEmbeddedSelection(selection)) return null;
  const connection = settings.connections.find(value => value.id === selection.connectionId);
  const model = connection?.models.find(value => value.id === selection.modelId);
  return connection && model ? { connection, model } : null;
}
