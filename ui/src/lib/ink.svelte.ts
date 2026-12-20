import { activeEditorView, dispatchEditPageEnd, insertAtCursor } from "./editorInsert";

export const INK_ALT = "handwriting";

export type InkRequest = {
  pageId?: string;
  pageTitle?: string;
  /** Reopens an existing drawing; saving hands back the new file instead of inserting a new image. */
  edit?: { path: string; onSaved: (newPath: string) => void | Promise<void> };
};

export const inkState = $state<{ request: InkRequest | null }>({ request: null });

export function openInk(request: InkRequest = {}): void {
  inkState.request = { ...request };
}

export function closeInk(): void {
  inkState.request = null;
}

export function inkMarkdown(path: string): string {
  return `![${INK_ALT}](${path})`;
}

/**
 * Puts a saved drawing where the writer was: at the caret when an editor is
 * active, otherwise at the end of the page. The caret lands on the line below.
 */
export function insertInkImage(request: InkRequest, path: string): void {
  const markdown = `${inkMarkdown(path)}\n`;
  const view = activeEditorView();
  if (view) {
    insertAtCursor(view, markdown);
    return;
  }
  dispatchEditPageEnd({ pageId: request.pageId, pageTitle: request.pageTitle, insert: markdown });
}

/** Places recognized text on the line below the drawing it was read from. */
export function insertInkText(request: InkRequest, text: string, path?: string): void {
  const body = `${text.trim()}\n`;
  const view = activeEditorView();
  if (view) {
    const name = path?.split("/").pop();
    const doc = view.state.doc;
    const at = name ? doc.toString().indexOf(name) : -1;
    if (at >= 0) {
      const line = doc.lineAt(at);
      view.dispatch({ changes: { from: line.to, insert: `\n${body}` } });
      return;
    }
    insertAtCursor(view, body);
    return;
  }
  dispatchEditPageEnd({ pageId: request.pageId, pageTitle: request.pageTitle, insert: body });
}

export type InkPoint = { x: number; y: number; pressure: number };
export type InkTool = "pen" | "eraser";
export type InkStroke = { tool: InkTool; color: string; width: number; points: InkPoint[] };

/** Pen pressure maps to 55%..130% of the base width; mice and fingers report 0 or 0.5. */
export function strokeWidthAt(base: number, pressure: number): number {
  const p = pressure > 0 && pressure !== 0.5 ? pressure : 0.5;
  return base * (0.55 + Math.min(1, p) * 0.75);
}

/** The lowest y a drawing reaches, plus padding, so exported images drop the empty page below. */
export function inkContentHeight(strokes: InkStroke[], full: number, padding = 32): number {
  let bottom = 0;
  for (const stroke of strokes) {
    if (stroke.tool === "eraser") continue;
    for (const point of stroke.points) bottom = Math.max(bottom, point.y + stroke.width);
  }
  return bottom === 0 ? full : Math.min(full, Math.ceil(bottom + padding));
}

export function editInk(edit: NonNullable<InkRequest["edit"]>, pageId?: string): void {
  openInk({ pageId, edit });
}
