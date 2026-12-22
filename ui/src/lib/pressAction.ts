/**
 * Acts as soon as a finger lands. Android drops the click when a press drifts
 * past the touch slop, even where scrolling is disabled. Keyboard and assistive
 * activation still arrive as a click with no pointer detail.
 */
export function press(node: HTMLButtonElement, handler: () => void) {
  let current = handler;
  function down(event: PointerEvent) {
    if (event.button !== 0 || node.disabled) return;
    event.preventDefault();
    current();
  }
  function click(event: MouseEvent) {
    event.preventDefault();
    if (event.detail === 0) current();
  }
  node.addEventListener("pointerdown", down);
  node.addEventListener("click", click);
  return {
    update(next: () => void) { current = next; },
    destroy() {
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("click", click);
    },
  };
}
