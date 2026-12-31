import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mount, unmount } from "svelte";
const { openFile, tryModel } = vi.hoisted(() => ({ openFile: vi.fn(), tryModel: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: openFile }));
vi.mock("../lib/api", () => ({ mediaTrySpeechModel: tryModel }));
import SpeechModelCompare from "./SpeechModelCompare.svelte";

const cohere = "cohere-transcribe-2.0-nano-Q8_0.gguf";
let component: ReturnType<typeof mount>;
const onUse = vi.fn();
const button = (text: string) =>
  [...document.querySelectorAll("button")].find((b) => b.textContent?.includes(text))!;

beforeEach(() => {
  openFile.mockReset().mockResolvedValue("/audio/talk.mp3");
  tryModel.mockReset();
  onUse.mockReset();
  component = mount(SpeechModelCompare, {
    target: document.body,
    props: { models: ["ggml-base.en.bin", "ggml-small.bin", cohere], modelsDir: "/models", language: "en", onUse },
  });
});
afterEach(async () => {
  await unmount(component);
  document.body.replaceChildren();
});

describe("speech model comparison", () => {
  it("runs a Whisper and a Cohere model on the same file and shows both results", async () => {
    tryModel.mockResolvedValueOnce({ text: "whisper text", seconds: 5, audio_seconds: 60 });
    tryModel.mockResolvedValueOnce({ text: "cohere text", seconds: 10, audio_seconds: 60 });
    await vi.waitFor(() => expect(document.querySelectorAll("select")[1].value).toBe(cohere));
    button("Choose file").click();
    await vi.waitFor(() => expect(document.body.textContent).toContain("cohere text"));
    expect(tryModel.mock.calls).toEqual([
      ["/audio/talk.mp3", "ggml-base.en.bin", "/models", "en"],
      ["/audio/talk.mp3", cohere, "/models", "en"],
    ]);
    expect(document.body.textContent).toContain("12.0× real time");
    document.querySelector<HTMLButtonElement>(`section[aria-label="${cohere}"] button`)!.click();
    expect(onUse).toHaveBeenCalledWith(cohere);
  });

  it("still shows the other model when one fails", async () => {
    tryModel.mockRejectedValueOnce("does not support this language");
    tryModel.mockResolvedValueOnce({ text: "cohere text", seconds: 1, audio_seconds: 5 });
    button("Choose file").click();
    await vi.waitFor(() => expect(document.body.textContent).toContain("cohere text"));
    expect(document.body.textContent).toContain("does not support this language");
  });

  it("does nothing when no file is chosen", async () => {
    openFile.mockResolvedValueOnce(null);
    button("Choose file").click();
    await vi.waitFor(() => expect(openFile).toHaveBeenCalled());
    expect(tryModel).not.toHaveBeenCalled();
  });
});
