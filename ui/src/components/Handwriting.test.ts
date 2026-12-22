import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushSync, mount, unmount, type Component } from "svelte";
const mocks = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: mocks.listen }));
import HandwritingConvert from "./HandwritingConvert.svelte";
import HandwritingTrain from "./HandwritingTrain.svelte";
import InkOverlay from "./InkOverlay.svelte";
import { closeHandwriting, closeHandwritingTraining, convertHandwriting, handwritingState, openHandwritingTraining } from "../lib/handwriting.svelte";
import { closeInk, inkState, openInk } from "../lib/ink.svelte";

const components: ReturnType<typeof mount>[] = [];
const show = (component: Component<Record<string, never>>) => { components.push(mount(component, { target: document.body })); };
const settle = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); flushSync(); };
const button = (name: string) => [...document.querySelectorAll("button")].find(b => b.textContent?.trim().startsWith(name))!;
let unlisten: ReturnType<typeof vi.fn>;

function pointer(target: Element, type: string, x: number, pointerType = "pen", pointerId = 1) {
  const event = new MouseEvent(type, { clientX: x, clientY: 20, bubbles: true, cancelable: true });
  Object.defineProperties(event, { pointerId: { value: pointerId }, pointerType: { value: pointerType }, pressure: { value: 0.5 } });
  target.dispatchEvent(event); flushSync();
}

beforeEach(() => {
  unlisten = vi.fn();
  mocks.listen.mockResolvedValue(unlisten);
  mocks.invoke.mockImplementation(async (command: string) => {
    if (command === "recognize_handwriting") return { text: "hello there", lines: [{ text: "hello there", top: 0, bottom: 9 }] };
    if (command === "save_clipboard_image") return "../assets/ink.png";
    if (command === "get_page") return { id: "p1", file_path: "pages/Note.md" };
    if (command === "handwriting_training_stats") return { sampleCount: 0, calibrationCount: 0, correctionCount: 0, learnedWords: 0, datasetDir: "" };
    return {};
  });
  Element.prototype.scrollIntoView = vi.fn();
  HTMLCanvasElement.prototype.setPointerCapture = vi.fn();
  const context = new Proxy({}, { get: () => () => {}, set: () => true });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as never);
  vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation(done => done({ arrayBuffer: async () => new ArrayBuffer(1) } as Blob));
  vi.spyOn(HTMLCanvasElement.prototype, "toDataURL").mockReturnValue("data:image/png;base64,AA==");
});
afterEach(async () => {
  closeInk(); closeHandwriting(); closeHandwritingTraining();
  for (const component of components.splice(0)) await unmount(component);
  document.body.replaceChildren(); vi.restoreAllMocks();
});

describe("handwriting surfaces", () => {
  it("turns a new drawing into text for the page it was drawn on", async () => {
    show(InkOverlay);
    openInk({ pageId: "p1", pageTitle: "Note" }); await settle();
    const canvas = document.querySelector("canvas")!;
    pointer(canvas, "pointerdown", 10); pointer(canvas, "pointermove", 40); pointer(canvas, "pointerup", 40);
    button("Turn to text").click();
    await vi.waitFor(() => expect(handwritingState.request?.path).toBe("assets/ink.png"));
    expect(inkState.request).toBeNull();
  });

  it("leaves the drawing alone while the training dialog is on top", async () => {
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    show(InkOverlay); show(HandwritingTrain);
    openInk({ pageId: "p1" }); openHandwritingTraining(); await settle();
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })); await settle();
    expect(handwritingState.trainingOpen).toBe(false);
    expect(inkState.request).not.toBeNull();
    expect(confirm).not.toHaveBeenCalled();
  });

  it("does not let an existing drawing be saved before it has loaded", async () => {
    let load!: (url: string) => void;
    mocks.invoke.mockImplementation(() => new Promise(resolve => { load = resolve; }));
    show(InkOverlay);
    openInk({ pageId: "p1", edit: { path: "assets/old.png", onSaved: vi.fn() } }); await settle();
    expect(load).toBeDefined();
    const canvas = document.querySelector("canvas")!;
    pointer(canvas, "pointerdown", 10); pointer(canvas, "pointerup", 10);
    expect(button("Save").disabled).toBe(true);
  });

  it("reviews text outside the block so tapping it does not start editing", async () => {
    document.body.innerHTML = '<div class="block-item"><div class="block-content"><span class="fc-ink"><img src="x/ink.png"></span></div></div>';
    const edit = vi.fn();
    document.querySelector(".block-content")!.addEventListener("click", edit);
    show(HandwritingConvert);
    convertHandwriting({ path: "assets/ink.png", onAccept: vi.fn() }); await settle();
    await vi.waitFor(() => expect(document.querySelector("textarea")?.value).toBe("hello there"));
    document.querySelector("textarea")!.click();
    expect(edit).not.toHaveBeenCalled();
    expect(document.querySelector(".block-item")!.nextElementSibling?.className).toContain("hw-panel");
  });

  it("stops listening and cancels the model when closed early", async () => {
    let listening!: (stop: () => void) => void;
    mocks.listen.mockReturnValue(new Promise(resolve => { listening = resolve; }));
    show(HandwritingConvert);
    convertHandwriting({ path: "assets/ink.png", onAccept: vi.fn() }); await settle();
    button("Close").click(); await settle();
    listening(unlisten); await settle();
    expect(unlisten).toHaveBeenCalledOnce();
    expect(mocks.invoke).toHaveBeenCalledWith("cancel_handwriting");
    expect(mocks.invoke).not.toHaveBeenCalledWith("recognize_handwriting", expect.anything());
  });

  it("drops a palm stroke when the pen arrives", async () => {
    show(HandwritingTrain);
    openHandwritingTraining(); await settle();
    const canvas = document.querySelector("canvas")!;
    pointer(canvas, "pointerdown", 200, "touch", 1);
    pointer(canvas, "pointerdown", 10, "pen", 2); pointer(canvas, "pointerup", 10, "pen", 2);
    pointer(canvas, "pointerdown", 200, "touch", 3); pointer(canvas, "pointerup", 200, "touch", 3);
    button("Save & Next").click();
    await vi.waitFor(() => expect(mocks.invoke).toHaveBeenCalledWith("save_handwriting_calibration", expect.anything()));
    const { strokesJson } = mocks.invoke.mock.calls.find(([command]) => command === "save_handwriting_calibration")![1];
    expect(JSON.parse(strokesJson)).toHaveLength(1);
  });
});
