/** Finds the note in a voice, on the device, without recording anything. */
const LOWEST_HZ = 65, HIGHEST_HZ = 1100, WORKING_RATE = 16_000;
const QUIET = 0.004, CLEAR = 0.8;

export const hzToMidi = (hz: number): number => 69 + 12 * Math.log2(hz / 440);
export const midiToHz = (midi: number): number => 440 * 2 ** ((midi - 69) / 12);
export const loudness = (samples: Float32Array): number => Math.sqrt(samples.reduce((sum, value) => sum + value * value, 0) / samples.length);

/** McLeod pitch method: the first strong peak of the normalised autocorrelation. Null for silence, breath and noise. */
export function detectPitch(samples: Float32Array, sampleRate: number): number | null {
  if (loudness(samples) < QUIET) return null;
  const step = Math.max(1, Math.floor(sampleRate / WORKING_RATE)), rate = sampleRate / step;
  const size = Math.floor(samples.length / step), signal = new Float32Array(size);
  let mean = 0;
  for (let i = 0; i < size; i++) {
    let sum = 0;
    for (let j = 0; j < step; j++) sum += samples[i * step + j];
    signal[i] = sum / step; mean += signal[i] / size;
  }
  for (let i = 0; i < size; i++) signal[i] -= mean;
  const longest = Math.min(Math.ceil(rate / LOWEST_HZ) + 1, size >> 1), shortest = Math.floor(rate / HIGHEST_HZ);
  const match = new Float32Array(longest + 1);
  for (let lag = 0; lag <= longest; lag++) {
    let product = 0, energy = 0;
    for (let i = 0; i + lag < size; i++) {
      product += signal[i] * signal[i + lag];
      energy += signal[i] * signal[i] + signal[i + lag] * signal[i + lag];
    }
    match[lag] = energy ? 2 * product / energy : 0;
  }
  // Skip the peak at zero lag, which every sound has.
  let lag = 1;
  while (lag < longest && match[lag] > 0) lag++;
  const peaks: number[] = [];
  for (lag = Math.max(lag, shortest, 1); lag < longest; lag++) {
    if (match[lag] > 0 && match[lag] >= match[lag - 1] && match[lag] > match[lag + 1]) peaks.push(lag);
  }
  const strongest = Math.max(0, ...peaks.map(peak => match[peak]));
  if (strongest < CLEAR) return null;
  // Later peaks are whole multiples of the period; the first strong one is the note.
  const best = peaks.find(peak => match[peak] >= strongest * 0.9)!;
  const before = match[best - 1], after = match[best + 1], bend = before - 2 * match[best] + after;
  return rate / (best + (bend ? (before - after) / (2 * bend) : 0));
}

/** Median of the last few readings, so one misheard frame cannot move the note. */
export function pitchSmoother(size = 5) {
  let recent: number[] = [];
  return {
    push(midi: number | null): number | null {
      if (midi === null) { recent.shift(); return null; }
      recent = [...recent, midi].slice(-size);
      return [...recent].sort((a, b) => a - b)[recent.length >> 1];
    },
    clear() { recent = []; },
  };
}
