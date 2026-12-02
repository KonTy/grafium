import { invoke } from "@tauri-apps/api/core";

/** Which chat model serves one request. `null` means the model chosen in Settings. */
export interface ModelChoice {
  kind: "embedded" | "server";
  model: string;
}

export interface ModelOption {
  choice: ModelChoice;
  label: string;
  detail: string;
  active: boolean;
}

export const CURRENT_MODEL = "";

export function listModelOptions(): Promise<ModelOption[]> {
  return invoke<ModelOption[]>("ai_list_model_options");
}

export function optionKey(choice: ModelChoice): string {
  return `${choice.kind}:${choice.model}`;
}

export function choiceFromKey(key: string, options: ModelOption[]): ModelChoice | null {
  return options.find((o) => optionKey(o.choice) === key)?.choice ?? null;
}

const storagePrefix = "grafium.modelChoice.";

/** The remembered choice for a feature, or the Settings model if none. */
export function loadChoiceKey(feature: string): string {
  try { return localStorage.getItem(storagePrefix + feature) ?? CURRENT_MODEL; } catch { return CURRENT_MODEL; }
}

export function saveChoiceKey(feature: string, key: string): void {
  try { localStorage.setItem(storagePrefix + feature, key); } catch { /* storage unavailable */ }
}
