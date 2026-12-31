import { detectPitch, hzToMidi, loudness } from "./pitch";

export interface Microphone {
  /** The note being sung now as a MIDI number, and how loud it is from 0 to 1. */
  read: () => { midi: number | null; volume: number };
  close: () => void;
}
const WINDOW = 2048, FULL_VOLUME = 0.12;

/** Listens live and keeps nothing: each reading overwrites the one before. */
export async function openMicrophone(): Promise<Microphone> {
  if (!navigator.mediaDevices?.getUserMedia) throw new Error("This device does not offer a microphone to Grafium.");
  let stream: MediaStream;
  try {
    // Call processing is tuned for speech and wipes out held notes.
    stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } });
  } catch (error) {
    const name = error instanceof DOMException ? error.name : "";
    throw new Error(name === "NotAllowedError" ? "Grafium may not use the microphone. Allow it in the system settings for Grafium, then try again."
      : name === "NotFoundError" ? "No microphone was found. Connect one and try again." : "The microphone could not start. Another app may be using it.");
  }
  const context = new AudioContext(), source = context.createMediaStreamSource(stream), analyser = context.createAnalyser();
  analyser.fftSize = WINDOW;
  source.connect(analyser);
  const samples = new Float32Array(WINDOW);
  const close = () => {
    stream.getTracks().forEach(track => track.stop());
    source.disconnect();
    void context.close().catch(() => {});
  };
  try { await context.resume(); }
  catch (error) { close(); throw error; }
  return {
    read() {
      analyser.getFloatTimeDomainData(samples);
      const hz = detectPitch(samples, context.sampleRate);
      return { midi: hz === null ? null : hzToMidi(hz), volume: Math.min(1, loudness(samples) / FULL_VOLUME) };
    },
    close,
  };
}
