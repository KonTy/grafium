import { writable, type Writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";

export const TARGET_LUFS = -16;
const KEY = "grafium.library.normalizeVolume";

export interface LoudnessInfo { integratedLufs: number; truePeakDb: number; durationSecs: number; gainDb: number; targetLufs: number }
export type LoudnessTarget =
  | { kind: "asset"; path: string; graphPath: string }
  | { kind: "library"; bookId: string; trackId: string };

function initial(): boolean {
  try { return localStorage.getItem(KEY) !== "off"; } catch { return true; }
}
export const normalizeVolume: Writable<boolean> = writable(initial());
export function setNormalizeVolume(on: boolean): void {
  normalizeVolume.set(on);
  try { localStorage.setItem(KEY, on ? "on" : "off"); } catch { /* applies for this session only */ }
}

export function gainFactor(gainDb: number): number {
  return Number.isFinite(gainDb) ? 10 ** (gainDb / 20) : 1;
}

export function loudnessStatus(target: LoudnessTarget): Promise<LoudnessInfo | null> {
  return target.kind === "asset"
    ? invoke("loudness_asset_status", { path: target.path, graphPath: target.graphPath })
    : invoke("loudness_library_status", { bookId: target.bookId, trackId: target.trackId });
}
export function analyzeLoudness(target: LoudnessTarget): Promise<LoudnessInfo> {
  return target.kind === "asset"
    ? invoke("loudness_analyze_asset", { path: target.path, graphPath: target.graphPath })
    : invoke("loudness_analyze_library", { bookId: target.bookId, trackId: target.trackId });
}
export function applyLoudnessToFile(target: Extract<LoudnessTarget, { kind: "asset" }>): Promise<LoudnessInfo> {
  return invoke("loudness_apply_asset", { path: target.path, graphPath: target.graphPath });
}

interface Chain { context: AudioContext; gain: GainNode }
const chains = new WeakMap<HTMLMediaElement, Chain>();

/**
 * Routes the element through a gain stage and a limiter. A media element can be
 * wired only once, so later calls just change the gain. Returns false when Web
 * Audio is unavailable or the source cannot be routed.
 */
export function applyGain(media: HTMLMediaElement, gainDb: number): boolean {
  try {
    let chain = chains.get(media);
    if (!chain) {
      if (gainDb === 0) return true;
      const context = new AudioContext();
      const gain = context.createGain();
      const limiter = context.createDynamicsCompressor();
      limiter.threshold.value = -1; limiter.knee.value = 0; limiter.ratio.value = 20;
      limiter.attack.value = 0.003; limiter.release.value = 0.1;
      context.createMediaElementSource(media).connect(gain).connect(limiter).connect(context.destination);
      chain = { context, gain };
      chains.set(media, chain);
    }
    chain.gain.gain.value = gainFactor(gainDb);
    if (chain.context.state === "suspended") void chain.context.resume();
    return true;
  } catch (cause) {
    console.warn("Volume normalization unavailable", cause);
    return false;
  }
}
