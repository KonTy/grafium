<script lang="ts">
  import { onMount } from "svelte";

  // The pencil handles on a saved drawing ask its editor to reopen it. Claimed
  // in the capture phase so the click never drops the block into text-edit mode.
  onMount(() => {
    const open = (event: Event, target: EventTarget | null) => {
      if (!(target instanceof Element)) return false;
      const handle = target.closest(".fc-ink-edit");
      const img = handle?.closest(".fc-ink")?.querySelector("img.fc-img");
      if (!handle || !img) return false;
      event.preventDefault();
      event.stopPropagation();
      const action = (handle as HTMLElement).dataset.inkAction === "convert" ? "ink-convert" : "ink-edit";
      img.dispatchEvent(new CustomEvent(action, { bubbles: true }));
      return true;
    };
    const onClick = (event: MouseEvent) => {
      open(event, event.target);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Enter" || event.key === " ") open(event, event.target);
    };
    document.addEventListener("click", onClick, true);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("click", onClick, true);
      document.removeEventListener("keydown", onKey, true);
    };
  });
</script>

<style>
  :global(.fc-ink) {
    position: relative;
    display: block;
    width: fit-content;
    max-width: 100%;
  }
  :global(.fc-ink .fc-img) {
    margin: 4px 0;
  }
  /* Saved drawings are dark ink on white; dark themes show them as light ink on the page. */
  :global(:root[data-theme-mode="dark"] .fc-img[alt="handwriting"]) {
    filter: invert(1) hue-rotate(180deg);
    mix-blend-mode: screen;
  }
  :global(.fc-ink-bar) {
    position: absolute;
    right: 8px;
    display: flex;
    gap: 8px;
  }
  :global(.fc-ink-edit) {
    width: 40px;
    height: 40px;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    background: var(--btn-primary-bg, #2563eb);
    color: var(--btn-primary-fg, #fff);
    border: 1px solid var(--border-color, rgba(255, 255, 255, 0.3));
    font-size: 18px;
    line-height: 1;
    cursor: pointer;
    opacity: 0.9;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.4);
    user-select: none;
  }
  :global(.fc-ink-bar.top) {
    top: 12px;
  }
  :global(.fc-ink-bar.bottom) {
    bottom: 12px;
  }
  :global(.fc-ink-edit:hover),
  :global(.fc-ink-edit:focus-visible) {
    opacity: 1;
    outline: 2px solid var(--accent-primary, #fff);
  }
</style>
