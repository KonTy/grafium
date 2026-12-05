import { marked } from "marked";
import DOMPurify from "dompurify";

/** Markdown from the backend to sanitized HTML for the print root. */
export function manuscriptHtml(markdown: string): string {
  return DOMPurify.sanitize(marked.parse(markdown, { async: false }) as string);
}

/** Save through the browser's download path, which the webview routes to a save dialog. */
export function downloadText(filename: string, text: string, mime: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const link = Object.assign(document.createElement("a"), { href: url, download: filename });
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
