<script lang="ts" generics="T extends string">
  interface Tab { id: T; label: string }
  interface Props {
    tabs: readonly Tab[];
    value: T;
    label: string;
    onChange: (id: T) => void;
  }
  let { tabs, value, label, onChange }: Props = $props();
</script>

<div class="tab-bar" role="tablist" aria-label={label}>
  {#each tabs as t (t.id)}
    <button type="button" role="tab" class="tab-btn" class:active={value === t.id} aria-selected={value === t.id}
      onclick={() => onChange(t.id)}>{t.label}</button>
  {/each}
</div>

<style>
  .tab-bar { display: flex; gap: 6px; margin: 8px 0 4px; border-bottom: 1px solid var(--border); overflow-x: auto; scrollbar-width: none; }
  .tab-btn { flex: none; background: none; border: 1px solid transparent; border-bottom: 2px solid transparent; color: var(--text-secondary); padding: 8px 14px; cursor: pointer; font: inherit; white-space: nowrap; }
  .tab-btn.active { color: var(--text-primary); border-bottom-color: var(--accent); font-weight: 600; }
</style>
