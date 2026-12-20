export type HandwritingRequest = {
  /** Graph-relative path of the drawing. */
  path: string;
  /** Receives the reviewed text to place after the drawing. */
  onAccept: (text: string) => void | Promise<void>;
  /** Optional: inserts the reviewed text and deletes the drawing asset. */
  onAcceptAndDelete?: (text: string) => void | Promise<void>;
  /** Optional: DOM element of the drawing so the review panel mounts inline below it. */
  anchorEl?: HTMLElement | null;
};

export const handwritingState = $state<{
  request: HandwritingRequest | null;
  trainingOpen: boolean;
}>({ request: null, trainingOpen: false });

export function convertHandwriting(request: HandwritingRequest): void {
  handwritingState.request = request;
}

export function closeHandwriting(): void {
  handwritingState.request = null;
}

export function openHandwritingTraining(): void {
  handwritingState.trainingOpen = true;
}

export function closeHandwritingTraining(): void {
  handwritingState.trainingOpen = false;
}
