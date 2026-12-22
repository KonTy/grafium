import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushSync, mount, unmount } from "svelte";
import Games from "./Games.svelte";
import { nBackTrials, patternQuestion } from "../lib/memoryGames";
import type { GameRecords } from "../lib/games";

const api = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: api.invoke }));
let component: ReturnType<typeof mount> | undefined;
let saved: GameRecords;
function button(text: string): HTMLButtonElement {
  const found = [...document.querySelectorAll("button")].find(b => b.textContent?.includes(text));
  if (!found) throw new Error(`Missing button: ${text}`);
  return found;
}
function click(text: string) { button(text).click(); flushSync(); }
async function open(game?: string) {
  component = mount(Games, { target: document.body });
  await vi.waitFor(() => expect(document.querySelectorAll(".game-cover")).toHaveLength(5));
  if (game) {
    click(game);
    await vi.waitFor(() => expect(document.querySelector(".arcade-panel")).not.toBeNull());
  }
}
function tick(ms: number) { vi.advanceTimersByTime(ms); flushSync(); }
function answer(value: string) {
  for (const digit of value) {
    document.querySelector<HTMLButtonElement>(`button[aria-label="${digit}"]`)!.click(); flushSync();
  }
  document.querySelector("form")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })); flushSync();
}
const silence = { setValueAtTime: vi.fn(), linearRampToValueAtTime: vi.fn() };
class TestAudio {
  state = "running"; currentTime = 0; destination = {};
  resume = vi.fn().mockResolvedValue(undefined);
  close = vi.fn().mockResolvedValue(undefined);
  createOscillator() { return { type: "sine", frequency: { value: 0 }, connect: vi.fn(), disconnect: vi.fn(), start: vi.fn(), stop: vi.fn(), onended: null }; }
  createGain() { return { gain: silence, connect: vi.fn(), disconnect: vi.fn() }; }
}
beforeEach(() => {
  saved = {};
  const storage = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => storage.set(key, value),
    removeItem: (key: string) => storage.delete(key),
  });
  api.invoke.mockImplementation(async (command: string, args?: { game: string; score: number }) => {
    if (command === "games_get_records") return { ...saved };
    if (command !== "games_save_record" || !args) throw new Error(`Unexpected command ${command}`);
    saved[args.game] = Math.max(saved[args.game] ?? 0, args.score);
    return { ...saved };
  });
  vi.spyOn(Math, "random").mockReturnValue(0);
});
afterEach(async () => {
  if (component) await unmount(component);
  component = undefined;
  document.body.replaceChildren();
  vi.restoreAllMocks(); vi.unstubAllGlobals(); vi.clearAllMocks(); vi.useRealTimers();
});

describe("Games catalog integrated flows", () => {
  it("reports load failure and retries before allowing play", async () => {
    api.invoke.mockRejectedValueOnce(new Error("unreadable records"));
    vi.spyOn(console, "error").mockImplementation(() => {});
    component = mount(Games, { target: document.body });
    await vi.waitFor(() => expect(document.querySelector("[role=alert]")?.textContent).toContain("unreadable records"));
    expect(document.querySelector(".game-cover")).toBeNull();
    click("Retry loading");
    await vi.waitFor(() => expect(document.querySelectorAll(".game-cover")).toHaveLength(5));
  });

  it("levels arithmetic, pauses the active clock, finishes and retains records after remount", async () => {
    await open("Number Rush");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "performance"] });
    click("Sprint");
    click("Start 90-second");
    for (let i = 0; i < 5; i++) answer("2");
    expect(document.querySelector(".level-caption")?.textContent).toContain("Subtraction");
    expect(document.body.textContent).toContain("Level 2 unlocked");
    tick(2000);
    window.dispatchEvent(new Event("blur")); flushSync();
    tick(90000);
    expect(document.body.textContent).toContain("Your timer is paused");
    click("Resume");
    tick(90000);
    expect(document.body.textContent).toContain("RUN COMPLETE");
    expect(document.body.textContent).toContain("5 correct");
    await Promise.resolve(); await Promise.resolve(); flushSync();
    expect(saved.arithmetic).toBe(80);
    click("Play again");
    expect(document.querySelector(".best-badge")?.textContent).toContain("80");
    await unmount(component!); component = undefined;
    vi.useRealTimers();
    await open("Number Rush");
    expect(document.querySelector(".best-badge")?.textContent).toContain("80");
  });

  it("advances Number Rush immediately when confirmation is off", async () => {
    localStorage.setItem("grafium.games.numberRush.confirm", "off");
    await open("Number Rush");
    click("Sprint");
    click("Start 90-second");
    document.querySelector<HTMLButtonElement>('[aria-label="2"]')!.click(); flushSync();
    expect(document.body.textContent).toContain("1 in a row");
    expect(document.querySelector<HTMLInputElement>("#math-answer")?.value).toBe("");
    expect(document.querySelector("form .auto-answer-hint")?.textContent).toBe("Auto-check on");
  });

  it("keeps a wrong Number Rush answer editable and penalizes only the second try", async () => {
    localStorage.setItem("grafium.games.numberRush.confirm", "on");
    await open("Number Rush");
    click("Sprint");
    click("Start 90-second");
    answer("9");
    expect(document.querySelector<HTMLInputElement>("#math-answer")?.disabled).toBe(false);
    expect(document.body.textContent).toContain("Not quite");
    answer("9");
    expect(document.body.textContent).toContain("−5 points");
    expect(document.querySelector(".game-stats")?.textContent).toContain("Mistakes2");
    answer("2");
    expect(document.body.textContent).toContain("1 in a row");
  });

  it("runs Number Rush Adventure endlessly and eases difficulty after mistakes", async () => {
    vi.useFakeTimers({ toFake: ["performance"] });
    await open("Number Rush");
    click("Start Adventure");
    expect(document.querySelector(".time-track")).toBeNull();
    expect(document.body.textContent).toContain("Difficulty 1.0");
    document.querySelector<HTMLButtonElement>('[aria-label="9"]')!.click(); flushSync();
    document.querySelector<HTMLFormElement>("form")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })); flushSync();
    expect(document.body.textContent).toContain("Not quite");
    expect(document.body.textContent).toContain("Reviews1");
    document.querySelector<HTMLButtonElement>('[aria-label="Backspace"]')!.click(); flushSync();
    document.querySelector<HTMLButtonElement>('[aria-label="4"]')!.click(); flushSync();
    expect(document.body.textContent).toContain("1 in a row");
    tick(5000);
    expect(document.body.textContent).not.toContain("RUN COMPLETE");
  });

  it("keeps the Number Rush answer display from opening the OS keyboard", async () => {
    await open("Number Rush");
    click("Start Adventure");
    const input = document.querySelector<HTMLInputElement>("#math-answer")!;
    expect(input.readOnly).toBe(true);
    expect(input.getAttribute("inputmode")).toBe("none");
    expect(input.tabIndex).toBe(-1);
  });

  it("keeps a failed record for explicit retry rather than pretending it was saved", async () => {
    await open("Block Bloom");
    vi.spyOn(console, "error").mockImplementation(() => {});
    api.invoke.mockRejectedValueOnce(new Error("disk full"));
    document.querySelector<HTMLButtonElement>('[data-cell-index="0"]')!.click(); flushSync();
    await vi.waitFor(() => expect(document.querySelector("[role=alert]")?.textContent).toContain("Record not saved"));
    expect(saved.blocks).toBeUndefined();
    click("Retry saving");
    await vi.waitFor(() => expect(saved.blocks).toBe(1));
    expect(document.querySelector("[role=alert]")).toBeNull();
  });

  it("places blocks with keyboard controls, replaces the tray only after three moves, and confirms restart", async () => {
    await open("Block Bloom");
    const first = document.querySelector<HTMLButtonElement>('[data-cell-index="0"]')!;
    first.focus();
    first.dispatchEvent(new KeyboardEvent("keydown", { key: "2", bubbles: true, cancelable: true })); flushSync();
    first.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true })); flushSync();
    expect(document.activeElement?.getAttribute("data-cell-index")).toBe("1");
    (document.activeElement as HTMLButtonElement).click(); flushSync();
    expect(document.querySelectorAll(".piece-slot:disabled")).toHaveLength(1);
    document.querySelector<HTMLButtonElement>('[data-cell-index="2"]')!.click(); flushSync();
    document.querySelector<HTMLButtonElement>('[data-cell-index="3"]')!.click(); flushSync();
    expect(document.querySelectorAll(".piece-slot:disabled")).toHaveLength(0);
    expect(document.querySelectorAll(".block-cell.filled")).toHaveLength(3);
    click("New board"); click("Keep playing");
    expect(document.querySelectorAll(".block-cell.filled")).toHaveLength(3);
    click("New board"); click("Start over");
    expect(document.querySelectorAll(".block-cell.filled")).toHaveLength(0);
    expect(document.querySelector(".best-badge")?.textContent).toContain("3");
  });

  it("coalesces records earned while an older save is in flight without losing the newest score", async () => {
    await open("Block Bloom");
    let finishFirst!: (records: GameRecords) => void;
    api.invoke.mockImplementationOnce(() => new Promise<GameRecords>(resolve => { finishFirst = resolve; }));
    for (const index of [0, 1, 2]) {
      document.querySelector<HTMLButtonElement>(`[data-cell-index="${index}"]`)!.click(); flushSync();
    }
    finishFirst({ blocks: 1 });
    await vi.waitFor(() => expect(saved.blocks).toBe(3));
    expect(api.invoke).toHaveBeenLastCalledWith("games_save_record", { game: "blocks", score: 3 });
  });

  it("does not reselect the used tray slot after a pointer drag emits a click", async () => {
    await open("Block Bloom");
    const origin = document.querySelector<HTMLButtonElement>(".piece-slot")!;
    const target = document.querySelector<HTMLButtonElement>('[data-cell-index="0"]')!;
    vi.stubGlobal("PointerEvent", MouseEvent);
    Object.defineProperty(document, "elementFromPoint", { configurable: true, value: () => target });
    origin.dispatchEvent(new MouseEvent("pointerdown", { clientX: 0, clientY: 0, bubbles: true }));
    window.dispatchEvent(new MouseEvent("pointermove", { clientX: 50, clientY: 50 }));
    window.dispatchEvent(new MouseEvent("pointerup", { clientX: 50, clientY: 50 })); flushSync();
    origin.dispatchEvent(new MouseEvent("click", { bubbles: true })); flushSync();
    expect(document.querySelectorAll(".block-cell.filled")).toHaveLength(1);
    expect(document.querySelectorAll(".piece-slot")[1].getAttribute("aria-pressed")).toBe("true");
  });

  it("completes both N-back channels, keeps a separate N record, and preserves results when N changes", async () => {
    vi.stubGlobal("AudioContext", TestAudio);
    await open("Dual N-back");
    vi.useFakeTimers();
    click("Start block");
    await vi.waitFor(() => expect(document.querySelector(".nback-actions")).not.toBeNull());
    const trials = nBackTrials(2, () => 0);
    for (let i = 0; i < trials.length; i++) {
      expect(document.querySelector(".nback-actions"), `Cue ${i}: ${document.body.textContent}`).not.toBeNull();
      if (i >= 2 && trials[i].position === trials[i - 2].position) click("Position");
      if (i >= 2 && trials[i].tone === trials[i - 2].tone) click("Tone");
      tick(3000);
    }
    expect(document.querySelector(".final-score")?.textContent).toBe("100%");
    await Promise.resolve(); flushSync();
    expect(saved["nback-2"]).toBe(100);
    const select = document.querySelector("select")!;
    select.value = "1"; select.dispatchEvent(new Event("change", { bubbles: true })); flushSync();
    expect(document.querySelector(".final-score")?.textContent).toBe("100%");
    expect(document.body.textContent).toContain("Balanced accuracy · 2-back");
    click("Start block");
    await vi.waitFor(() => expect(document.querySelector(".nback-actions")).not.toBeNull());
    const helpKey = new KeyboardEvent("keydown", { key: "F1", bubbles: true, cancelable: true });
    document.activeElement!.dispatchEvent(helpKey); flushSync();
    expect(helpKey.defaultPrevented).toBe(false);
    tick(90000);
    expect(document.body.textContent).toContain("Block interrupted");
    expect(saved["nback-1"]).toBeUndefined();
  });

  it("reports audio unavailable instead of silently turning N-back into another task", async () => {
    await open("Dual N-back");
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.stubGlobal("AudioContext", class { constructor() { throw new Error("audio disabled"); } });
    click("Start block");
    await vi.waitFor(() => expect(document.querySelector("[role=alert]")?.textContent).toContain("audio disabled"));
    expect(saved["nback-2"]).toBeUndefined();
  });

  it("presents a reverse span, accepts keyboard recall, saves the span and interrupts a later presentation", async () => {
    await open("Memory Trail");
    const select = document.querySelector("select")!;
    select.value = "reverse"; select.dispatchEvent(new Event("change", { bubbles: true })); flushSync();
    vi.mocked(Math.random).mockReturnValueOnce(0).mockReturnValueOnce(.4).mockReturnValueOnce(.9);
    vi.useFakeTimers();
    click("Start run"); tick(3300);
    expect(document.body.textContent).toContain("Your turn");
    const root = document.querySelector<HTMLDivElement>('[aria-label="Memory Trail controls"]')!;
    for (const key of ["9", "5", "1"]) { root.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })); flushSync(); }
    expect(document.body.textContent).toContain("Span 3 recalled");
    await Promise.resolve(); flushSync();
    expect(saved["span-reverse"]).toBe(3);
    click("Next sequence"); tick(600);
    window.dispatchEvent(new Event("blur")); flushSync(); tick(20000);
    expect(document.body.textContent).toContain("Sequence interrupted");
    expect(document.body.textContent).toContain("Your life is safe");
    expect(saved["span-spatial"]).toBeUndefined();
  });

  it("finishes ten original pattern puzzles, shows explanations only after answering, and saves the total", async () => {
    await open("Pattern Lab");
    click("Open the lab");
    for (let round = 0; round < 10; round++) {
      const question = patternQuestion(round, () => 0);
      expect(document.querySelector(".pattern-explanation")).toBeNull();
      const index = question.choices.indexOf(question.answer);
      document.querySelectorAll<HTMLButtonElement>(".pattern-choice")[index].click(); flushSync();
      expect(document.querySelector(".pattern-explanation")?.textContent).toContain(question.explanation);
      expect([...document.querySelectorAll<HTMLButtonElement>(".pattern-choice")].every(b => b.disabled)).toBe(true);
      click(round === 9 ? "See result" : "Next puzzle");
    }
    expect(document.querySelector(".final-score")?.textContent).toBe("190");
    await Promise.resolve(); await Promise.resolve(); flushSync();
    expect(saved.patterns).toBe(190);
    click("Try new puzzles");
    expect(document.querySelector(".best-badge")?.textContent).toContain("190");
    click("All games");
    expect(document.querySelectorAll(".game-cover")).toHaveLength(5);
  });
});
