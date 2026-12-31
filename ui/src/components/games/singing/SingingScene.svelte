<script module lang="ts">
  export type SingingAction = "cue" | "listen" | "leap" | "fall" | "climb";
  export interface Stem { note: number; hidden: boolean }
</script>
<script lang="ts">
  import Grasshopper, { type GrasshopperPose } from "./Grasshopper.svelte";
  import { noteName, type SingingLevel } from "./singing";
  let { path, at, action, progress, camera, voice, volume, rules, offBy, held }: {
    /** Every stem so far, and the ones to come. The grasshopper stands on `at`. */
    path: readonly Stem[]; at: number; action: SingingAction;
    /** How far through a leap or fall, from 0 to 1. */
    progress: number;
    /** The stem in view on the left; moves smoothly between whole numbers. */
    camera: number;
    voice: number | null; volume: number; rules: SingingLevel; offBy: number | null;
    /** How much of the hold is done, from 0 to 1. */
    held: number;
  } = $props();
  const WIDTH = 360, HEIGHT = 330, GAP = 150, STAND = 82, GROUND = 285, DO_Y = 240, NOTE_Y = 9;
  const noteY = (note: number) => DO_Y - note * NOTE_Y;
  /** Keeps a wild note on the picture. */
  const clampNote = (note: number) => Math.max(-4, Math.min(16, note));
  const target = $derived(path[at + 1]);
  const visible = $derived(path.slice(Math.max(0, at - 1), at + 3).map((stem, i) => ({ ...stem, i: Math.max(0, at - 1) + i })));
  const onNote = $derived(action === "listen" && offBy !== null && Math.abs(offBy) <= rules.tolerance);
  const pose = $derived<GrasshopperPose>(action === "leap" ? "leap" : action === "fall" ? "fall" : action === "climb" ? "grumpy" : held > 0 ? "crouch" : "stand");
  /** He watches the stem he has to reach, unless its height is a secret. */
  const gaze = $derived(target && !target.hidden ? Math.max(-1, Math.min(1, (path[at].note - target.note) / 6)) : 0);
  const place = $derived.by(() => {
    const x = at * GAP, y = noteY(path[at].note);
    if (action === "leap") {
      const end = noteY(target.note), peak = Math.min(y, end) - 46, t = progress;
      return { x: x + GAP * t, y: (1 - t) ** 2 * y + 2 * t * (1 - t) * (2 * peak - (y + end) / 2) + t * t * end };
    }
    if (action === "fall") return { x: x + GAP * Math.min(0.5, progress), y: y - Math.sin(progress * Math.PI) * 30 + progress ** 2 * (HEIGHT + 90 - y) };
    return { x, y };
  });
  const landing = $derived(action === "listen" && voice !== null ? { x: (at + 1) * GAP, y: noteY(clampNote(voice)) } : null);
  const arc = $derived.by(() => {
    if (!landing) return "";
    const { x, y } = place;
    return `M${x + 14} ${y - 40}Q${x + GAP / 2} ${Math.min(y, landing.y) - 90} ${landing.x} ${landing.y}`;
  });
</script>

<svg class="singing-scene" viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label="A grasshopper hopping between grass stems">
  <defs><linearGradient id="singing-sky" x2="0" y2="1"><stop stop-color="#0d3a4c" /><stop offset=".65" stop-color="#2f8a5a" /><stop offset="1" stop-color="#a5b94a" /></linearGradient></defs>
  <rect width={WIDTH} height={HEIGHT} fill="url(#singing-sky)" />
  <circle cx="300" cy="46" r="22" fill="#fff6c9" opacity=".85" />
  <g transform={`translate(${-(camera * GAP * 0.3) % 240} 0)`}>
    {#each [0, 1, 2, 3, 4, 5] as tree}<ellipse cx={tree * 120} cy="272" rx="84" ry={tree % 2 ? 58 : 84} fill={tree % 2 ? "#23694a" : "#1b5a42"} opacity=".6" />{/each}
  </g>
  {#if rules.cue === "note"}
    {#each rules.notes as note}<g opacity={target?.note === note ? 0.95 : 0.35}><path d={`M34 ${noteY(note)}H${WIDTH}`} stroke="#fff" stroke-width=".8" stroke-dasharray="3 5" />{#if rules.notes.length < 9 || target?.note === note}<text x="4" y={noteY(note) + 3} fill="#fff" font-size="9" font-weight="700">{noteName(note)}</text>{/if}</g>{/each}
  {/if}
  <g transform={`translate(${STAND - camera * GAP} 0)`}>
    {#each visible as stem (stem.i)}
      {@const i = stem.i}{@const x = i * GAP}{@const y = noteY(stem.note)}{@const next = i === at + 1 && action !== "climb"}
      <path d={`M${x - 46} ${HEIGHT}V${GROUND + 8}Q${x - 44} ${GROUND} ${x - 34} ${GROUND}H${x + 34}Q${x + 44} ${GROUND} ${x + 46} ${GROUND + 8}V${HEIGHT}Z`} fill="#9a5b28" />
      <path d={`M${x - 46} ${GROUND + 9}Q${x - 44} ${GROUND - 2} ${x - 34} ${GROUND - 2}H${x + 34}Q${x + 44} ${GROUND - 2} ${x + 46} ${GROUND + 9}Q${x} ${GROUND + 4} ${x - 46} ${GROUND + 9}Z`} fill="#8ccb42" />
      {#if !stem.hidden || i <= at}
        <path d={`M${x} ${GROUND}Q${x - 9} ${(y + GROUND) / 2} ${x} ${y}`} stroke="#2f7f35" stroke-width="6" fill="none" stroke-linecap="round" />
        <path d={`M${x - 28} ${y + 1}Q${x} ${y - 4} ${x + 28} ${y + 1}Q${x} ${y + 12} ${x - 28} ${y + 1}Z`} fill={next && onNote ? "#ffe13b" : next ? "#d3f26a" : "#6cbf3f"} />
      {/if}
      {#if next || i === at + 2}<text {x} y={stem.hidden ? 150 : y + 30} text-anchor="middle" fill="#fff" stroke="#123" stroke-width="4" paint-order="stroke" font-size={next ? 20 : 14} font-weight="800" opacity={next ? 1 : 0.6}>{stem.hidden ? "?" : noteName(stem.note)}</text>{/if}
    {/each}
    {#if landing}
      <path d={arc} fill="none" stroke={onNote ? "#ffe13b" : "#fff"} stroke-width="2.5" stroke-dasharray="2 7" stroke-linecap="round" />
      <circle cx={landing.x} cy={landing.y} r="7" fill="#fff" stroke={onNote ? "#ffe13b" : "#38bdf8"} stroke-width="3" />
      {#if held > 0}<circle cx={landing.x} cy={landing.y} r="13" fill="none" stroke="#ffe13b" stroke-width="4" pathLength="100" stroke-dasharray={`${held * 100} 100`} />{/if}
    {/if}
    <g transform={`translate(${place.x} ${place.y}) rotate(${action === "fall" ? progress * 200 : 0} 0 -45) scale(.78)`}><Grasshopper {pose} mouth={voice !== null ? Math.max(0.3, volume) : 0} look={gaze} /></g>
  </g>
</svg>
