<script lang="ts">
  import { onMount } from "svelte";
  import { INK_ALT } from "../lib/ink.svelte";

  // Touch and stylus have no reliable right-click, so tapping a drawing opens
  // the same action menu (Edit Drawing, Convert to Text, Delete) as a right-click.
  onMount(() => {
    const onClick = (event: MouseEvent) => {
      if (event.button !== 0 || !(event.target instanceof HTMLImageElement)) return;
      const img = event.target;
      if (!img.classList.contains("fc-img") || img.alt !== INK_ALT || !img.closest(".rendered-content")) return;
      event.preventDefault();
      event.stopPropagation();
      img.dispatchEvent(new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        clientX: event.clientX,
        clientY: event.clientY,
      }));
    };
    document.addEventListener("click", onClick, true);
    return () => document.removeEventListener("click", onClick, true);
  });
</script>
