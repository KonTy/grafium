<script lang="ts">
  import { nextStage, tabHint, type Family, type Stage, type StageTab } from "../lib/bookStages";

  let { stages, tab, family, onGo }: {
    stages: Stage[];
    tab: string;
    family: Family;
    onGo: (tab: StageTab) => void;
  } = $props();

  const next = $derived(nextStage(stages));
  const hint = $derived(tabHint(tab, family));
  const here = $derived(stages.find((s) => s.tab === tab && !s.done) ?? stages.find((s) => s.tab === tab));
  const showNext = $derived(next.tab !== tab && stages.some((s) => s.done));
</script>

<div class="guide">
  <ol class="stages" aria-label="Writing stages">
    {#each stages as s (s.id)}
      <li class:done={s.done} class:next={s.id === next.id} class:here={s.id === here?.id}>
        <button type="button" onclick={() => onGo(s.tab)} aria-current={s.id === next.id ? "step" : undefined}>
          <span class="mark" aria-hidden="true">{s.done ? "✓" : ""}</span>{s.label}
        </button>
      </li>
    {/each}
  </ol>
  {#if hint}
    <p class="hint">
      {hint}
      {#if showNext}<button type="button" class="go" onclick={() => onGo(next.tab)}>Next: {next.label} →</button>{/if}
    </p>
  {/if}
</div>

<style>
  .guide { margin: 6px 0 10px; }
  .stages { display: flex; flex-wrap: wrap; gap: 6px; list-style: none; margin: 0; padding: 0; }
  .stages button { display: flex; align-items: center; gap: 4px; padding: 3px 10px; border: 1px solid var(--border); border-radius: 12px; background: var(--bg-primary); color: var(--text-secondary); font: inherit; font-size: 0.85em; cursor: pointer; }
  .mark { width: 1em; color: var(--accent-green, var(--accent)); }
  .done button { color: var(--text-primary); }
  .next button { border-color: var(--accent); color: var(--text-primary); font-weight: 600; }
  .here button { background: var(--bg-secondary); }
  .hint { margin: 8px 0 0; color: var(--text-secondary); font-size: 0.9em; }
  .go { margin-left: 6px; padding: 2px 10px; border: 0; border-radius: 6px; background: var(--btn-primary-bg); color: var(--btn-primary-fg); font: inherit; cursor: pointer; }
</style>
