<script lang="ts">
  let { adventure = $bindable(), classicLabel = "Classic", disabled = false }: {
    adventure: boolean; classicLabel?: string; disabled?: boolean;
  } = $props();
</script>

<div class="game-mode-picker" role="group" aria-label="Game mode">
  <button class:active={adventure} class="arcade-button subtle" aria-pressed={adventure} {disabled} onclick={() => { adventure = true; }}>Adventure · endless</button>
  <button class:active={!adventure} class="arcade-button subtle" aria-pressed={!adventure} {disabled} onclick={() => { adventure = false; }}>{classicLabel}</button>
</div>
