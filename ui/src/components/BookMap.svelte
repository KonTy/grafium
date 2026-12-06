<script lang="ts">
  import { bookMap, checks, kindColor, meetings, neighbours, type BookMap, type MapMode } from "../lib/bookMap";
  import type { PageNavigationTarget } from "../lib/navigation";

  let { bookId, onNavigate }: { bookId: string; onNavigate: (target: PageNavigationTarget) => void } = $props();

  const MODES: { id: MapMode; label: string }[] = [
    { id: "timeline", label: "Timeline" },
    { id: "meetings", label: "Who meets" },
    { id: "universe", label: "Universe" },
    { id: "checks", label: "Checks" },
  ];
  let map = $state<BookMap | null>(null);
  let mode = $state<MapMode>("timeline");
  let selected = $state<string | null>(null);
  let error = $state("");

  $effect(() => {
    const id = bookId;
    bookMap(id).then((m) => { map = m; error = ""; }).catch((e) => { error = String(e); });
  });

  const near = $derived(map && selected ? neighbours(map, selected) : new Set<string>());
  const dim = (id: string) => selected !== null && id !== selected && !near.has(id);
  const pairs = $derived(map ? meetings(map) : []);
  const findings = $derived(map ? checks(map) : []);
  const toggle = (id: string) => { selected = selected === id ? null : id; };

  // Universe: entries on a ring, scenes on an inner ring, a line wherever an entry appears in a scene.
  const SIZE = 420;
  const ring = (i: number, n: number, r: number) => {
    const a = (i / Math.max(n, 1)) * Math.PI * 2 - Math.PI / 2;
    return { x: SIZE / 2 + Math.cos(a) * r, y: SIZE / 2 + Math.sin(a) * r };
  };
</script>

<div class="map" role="region" aria-label="Story map">
  <div class="modes" role="tablist">
    {#each MODES as m (m.id)}
      <button type="button" role="tab" aria-selected={mode === m.id} class:active={mode === m.id} onclick={() => (mode = m.id)}>{m.label}</button>
    {/each}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if map}
    {#if map.scenes.length === 0 || map.entities.length === 0}
      <p class="muted">Add Codex entries and scenes first. The map shows where each character, place or idea appears, matched by name.</p>
    {:else if mode === "timeline"}
      <div class="scroll">
        <table>
          <thead><tr><th></th>{#each map.scenes as s, i (s.id)}<th title={s.name}><button type="button" class="link" onclick={() => onNavigate(s.title)}>{i + 1}</button></th>{/each}</tr></thead>
          <tbody>
            {#each map.entities as e (e.id)}
              <tr class:dim={dim(e.id)}>
                <th scope="row"><button type="button" class="link" class:sel={selected === e.id} onclick={() => toggle(e.id)}><span class="dot" style:background={kindColor(e.kind)}></span>{e.name}</button></th>
                {#each map.scenes as s, i (s.id)}<td>{#if e.scenes.includes(i)}<span class="dot big" style:background={kindColor(e.kind)} title="{e.name} in {s.name}"></span>{/if}</td>{/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if mode === "meetings"}
      {#if pairs.length === 0}<p class="muted">No two characters share a scene yet.</p>{/if}
      <ul class="list">
        {#each pairs as p (p.a.id + p.b.id)}
          <li><strong>{p.a.name}</strong> and <strong>{p.b.name}</strong>: {p.scenes.length} scene{p.scenes.length === 1 ? "" : "s"}
            {#each p.scenes as i (i)}<button type="button" class="link" onclick={() => onNavigate(map!.scenes[i].title)}>{map!.scenes[i].name}</button>{/each}
          </li>
        {/each}
      </ul>
    {:else if mode === "universe"}
      <svg viewBox="0 0 {SIZE} {SIZE}" role="img" aria-label="Entries around a ring, scenes inside">
        {#each map.entities as e, i (e.id)}
          {#each e.scenes as s (s)}
            {@const a = ring(i, map.entities.length, SIZE / 2 - 30)}
            {@const b = ring(s, map.scenes.length, SIZE / 4)}
            <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} class:dim={dim(e.id)} class:hot={selected === e.id} />
          {/each}
        {/each}
        {#each map.scenes as s, i (s.id)}
          {@const p = ring(i, map.scenes.length, SIZE / 4)}
          <circle cx={p.x} cy={p.y} r="4" class="scene"><title>{s.name}</title></circle>
        {/each}
        {#each map.entities as e, i (e.id)}
          {@const p = ring(i, map.entities.length, SIZE / 2 - 30)}
          <g class:dim={dim(e.id)} role="button" tabindex="0" aria-label={e.name} onclick={() => toggle(e.id)} onkeydown={(ev) => { if (ev.key === "Enter" || ev.key === " ") toggle(e.id); }}>
            <circle cx={p.x} cy={p.y} r="8" fill={kindColor(e.kind)} />
            <text x={p.x} y={p.y - 12} text-anchor="middle">{e.name}</text>
          </g>
        {/each}
      </svg>
      <p class="muted">Click a name to highlight what it touches.</p>
    {:else}
      {#if findings.length === 0}<p class="muted">No structural problems found.</p>{/if}
      <ul class="list">{#each findings as f (f.entity.id + f.message)}<li><button type="button" class="link" onclick={() => onNavigate(f.entity.title)}>{f.entity.name}</button> {f.message}</li>{/each}</ul>
    {/if}
  {/if}
</div>

<style>
  .modes { display: flex; gap: 6px; margin-bottom: 10px; }
  .modes button { border: 1px solid var(--border); background: var(--bg-secondary); color: var(--text-primary); border-radius: 6px; padding: 4px 10px; cursor: pointer; }
  .modes button.active { background: var(--btn-primary-bg); color: var(--btn-primary-fg); border-color: var(--btn-primary-bg); }
  .scroll { overflow: auto; }
  table { border-collapse: collapse; font-size: 0.85rem; }
  th, td { padding: 3px 6px; text-align: center; border-bottom: 1px solid var(--border); }
  th[scope="row"] { text-align: left; white-space: nowrap; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-right: 5px; }
  .dot.big { width: 12px; height: 12px; margin: 0; }
  .dim { opacity: 0.25; }
  .sel { font-weight: 600; }
  .link { background: none; border: none; color: var(--accent); cursor: pointer; padding: 0 4px; font: inherit; }
  .list { padding-left: 18px; display: grid; gap: 6px; }
  .muted { color: var(--text-secondary); }
  .error { color: var(--warning-color); }
  svg { width: 100%; max-width: 520px; }
  line { stroke: var(--border); stroke-width: 1; }
  line.hot { stroke: var(--accent); stroke-width: 2; }
  circle.scene { fill: var(--text-secondary); }
  text { fill: var(--text-primary); font-size: 10px; }
  g { cursor: pointer; }
</style>
