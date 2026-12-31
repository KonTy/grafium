/** Names and drawing for Practice, the live view of a voice. */
import { NOTE_NAMES, noteName } from "./singing";

const LETTERS = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
/** The name on a piano, such as F♯4. */
export const letterName = (midi: number): string => `${LETTERS[((midi % 12) + 12) % 12]}${Math.floor(midi / 12) - 1}`;
/** Do, Re, Mi in any octave. */
export const scaleName = (note: number): string => note === 12 ? noteName(12) : NOTE_NAMES[((note % 12) + 12) % 12];
export const INTERVALS = ["Minor second", "Major second", "Minor third", "Major third", "Fourth", "Tritone", "Fifth", "Minor sixth", "Major sixth", "Minor seventh", "Major seventh", "Octave"] as const;
export const intervalName = (semitones: number): string => INTERVALS[semitones - 1];

export const LOWEST = -5, HIGHEST = 14, SECONDS = 6;
export interface Reading { at: number; note: number | null }
interface View { width: number; height: number; now: number; home: number; readings: readonly Reading[]; targets: readonly number[]; active: number | null; inTune: boolean }

const LEFT = 78;
export const rowAt = (y: number, height: number): number => HIGHEST - Math.floor(y / (height / (HIGHEST - LOWEST + 1)));
export function drawVoice(context: CanvasRenderingContext2D, { width, height, now, home, readings, targets, active, inTune }: View): void {
  const row = height / (HIGHEST - LOWEST + 1);
  const y = (note: number) => (HIGHEST - Math.max(LOWEST - 0.4, Math.min(HIGHEST + 0.4, note)) + 0.5) * row;
  const x = (at: number) => width - 14 - (now - at) / (SECONDS * 1000) * (width - 14 - LEFT);
  context.fillStyle = "#0b1428"; context.fillRect(0, 0, width, height);
  context.textBaseline = "middle"; context.lineWidth = 1;
  for (let note = LOWEST; note <= HIGHEST; note++) {
    const natural = [0, 2, 4, 5, 7, 9, 11].includes(((note % 12) + 12) % 12), wanted = targets.includes(note);
    if (wanted) { context.fillStyle = note === active ? "#ffe13b44" : "#84d23c2e"; context.fillRect(0, y(note) - row / 2, width, row); }
    context.strokeStyle = note === 0 || note === 12 ? "#ffffff48" : "#ffffff16";
    context.beginPath(); context.moveTo(LEFT, y(note)); context.lineTo(width, y(note)); context.stroke();
    context.fillStyle = wanted ? "#ffe13b" : natural ? "#edf2ff" : "#7f8cb0";
    context.font = `${wanted || natural ? 700 : 400} ${Math.min(12, row * 0.8)}px sans-serif`;
    context.fillText(scaleName(note).replace("High Do", "Do"), 6, y(note));
    context.fillStyle = "#7f8cb0"; context.font = `${Math.min(10, row * 0.7)}px sans-serif`;
    context.fillText(letterName(home + note), 42, y(note));
  }
  context.strokeStyle = inTune ? "#ffe13b" : "#3ee6a0"; context.lineWidth = 3; context.lineJoin = "round"; context.lineCap = "round";
  context.beginPath();
  let drawing = false;
  for (const { at, note } of readings) {
    if (note === null) { drawing = false; continue; }
    if (drawing) context.lineTo(x(at), y(note)); else context.moveTo(x(at), y(note));
    drawing = true;
  }
  context.stroke();
  const last = readings.at(-1);
  if (last && last.note !== null) { context.fillStyle = context.strokeStyle; context.beginPath(); context.arc(x(last.at), y(last.note), 6, 0, Math.PI * 2); context.fill(); }
}
