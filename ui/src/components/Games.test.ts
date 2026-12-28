import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushSync, mount, unmount } from "svelte";
import Games from "./Games.svelte";
import { COURSE, enterRoom, mapName, MICROBAN, PORTER_MAPS, porterRoom, stepPorter, walkTo } from "../lib/porter";
import { MATE_BOOKS, matePosition } from "../lib/mates";
import { adventurePattern, nBackTrials, patternQuestion } from "../lib/memoryGames";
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
  await vi.waitFor(() => expect(document.querySelectorAll(".game-cover")).toHaveLength(7));
  if (game) {
    click(game);
    await vi.waitFor(() => expect(document.querySelector(".arcade-panel")).not.toBeNull());
  }
}
function tick(ms: number) { vi.advanceTimersByTime(ms); flushSync(); }
function tap(key: string) {
  document.querySelector<HTMLButtonElement>(`.math-keypad button[aria-label="${key}"]`)!.click(); flushSync();
}
// Leaves shuffles in order, so every dealt piece is the single square.
async function openSingles() {
  vi.mocked(Math.random).mockReturnValue(.999);
  await open("Block Bloom");
  click("Classic"); click("Start classic");
}
const silence = { setValueAtTime: vi.fn(), linearRampToValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() };
class TestAudio {
  state = "running"; currentTime = 0; destination = {};
  async resume() {}
  async suspend() {}
  async close() {}
  createOscillator() { return { type: "sine", frequency: { ...silence, value: 0 }, connect: vi.fn(), disconnect: vi.fn(), start: vi.fn(), stop: vi.fn(), onended: null }; }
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
    await vi.waitFor(() => expect(document.querySelectorAll(".game-cover")).toHaveLength(7));
  });

  it("levels arithmetic, pauses the active clock, finishes and retains records after remount", async () => {
    await open("Number Rush");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "performance"] });
    click("Sprint");
    click("Start 90-second");
    for (let i = 0; i < 5; i++) tap("2");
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
    click("Sprint");
    expect(document.querySelector(".best-badge")?.textContent).toContain("80");
  });

  it("advances Number Rush immediately when confirmation is off", async () => {
    await open("Number Rush");
    click("Sprint");
    click("Start 90-second");
    tap("2");
    expect(document.body.textContent).toContain("1 in a row");
    expect(document.querySelector<HTMLInputElement>("#math-answer")?.value).toBe("");
    expect(document.querySelector("form .auto-answer-hint")?.textContent).toBe("Auto-check on");
  });

  it("asks harder Sprint questions as the level rises", async () => {
    await open("Number Rush");
    click("Sprint");
    click("Start 90-second");
    expect(document.querySelector(".equation")?.textContent).toContain("+");
    for (let i = 0; i < 5; i++) tap("2");
    expect(document.querySelector(".equation")?.textContent).toContain("−");
  });

  it("judges wrong keypad answers without confirmation and penalizes only from the second try", async () => {
    await open("Number Rush");
    click("Sprint");
    click("Start 90-second");
    tap("2");
    const score = () => Number(document.querySelector(".game-stats strong")?.textContent);
    expect(score()).toBe(12);
    tap("9");
    expect(document.body.textContent).toContain("Not quite 9");
    expect(score()).toBe(12);
    tap("9");
    expect(document.body.textContent).toContain("−5 points");
    expect(score()).toBe(7);
    expect(document.querySelector(".game-stats")?.textContent).toContain("Mistakes2");
    tap("2");
    expect(document.body.textContent).toContain("1 in a row");
  });

  it("waits for Check when confirmation is on", async () => {
    localStorage.setItem("grafium.games.numberRush.confirm", "on");
    await open("Number Rush");
    click("Start Adventure");
    tap("9");
    expect(document.querySelector<HTMLInputElement>("#math-answer")?.value).toBe("9");
    expect(document.body.textContent).not.toContain("Not quite");
    click("Check");
    expect(document.body.textContent).toContain("Not quite 9");
  });

  it("accepts a physical keyboard but ignores shortcuts and keys outside the game", async () => {
    localStorage.setItem("grafium.games.numberRush.confirm", "on");
    await open("Number Rush");
    click("Start Adventure");
    const input = document.querySelector<HTMLInputElement>("#math-answer")!;
    const key = (key: string, options: KeyboardEventInit = {}, target: Element = input) => {
      target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options })); flushSync();
    };
    key("4"); key("1", { ctrlKey: true }); key("1", {}, document.querySelector(".sound-toggle")!);
    expect(input.value).toBe("4");
    key("5"); key("Backspace");
    expect(input.value).toBe("4");
    key("Enter");
    expect(document.body.textContent).toContain("1 in a row");
  });

  it("runs Adventure endlessly, eases after mistakes and brings a missed question back after two others", async () => {
    await open("Number Rush");
    click("Start Adventure");
    expect(document.querySelector(".time-track")).toBeNull();
    const equation = () => document.querySelector(".equation")?.textContent;
    const missed = equation();
    tap("9"); tap("9");
    expect(document.querySelector(".game-stats")?.textContent).toContain("Reviews1");
    vi.mocked(Math.random).mockReturnValue(.3);
    tap("4");
    expect(document.querySelector(".level-caption")?.textContent).toContain("Difficulty 1.1");
    for (let i = 0; i < 2; i++) {
      expect(equation()).not.toBe(missed);
      for (const digit of String(equation()!.match(/\d+/g)!.reduce((sum, n) => sum + Number(n), 0))) tap(digit);
    }
    expect(equation()).toBe(missed);
    expect(document.querySelector(".level-caption")?.textContent).toContain("Review");
    tap("4");
    expect(document.body.textContent).toContain("Review recalled");
    click("Finish");
    expect(document.body.textContent).toContain("RUN COMPLETE");
    await vi.waitFor(() => expect(saved["arithmetic-adventure"]).toBeGreaterThan(0));
    expect(saved.arithmetic).toBeUndefined();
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
    await openSingles();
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
    await openSingles();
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
    await openSingles();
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
    await openSingles();
    const origin = document.querySelector<HTMLButtonElement>(".piece-slot")!;
    // An 8px-padded board with 40px cells and 4px gaps.
    vi.spyOn(document.querySelector(".block-board")!, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 364, 364));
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
    click("Classic");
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
    click("Classic");
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.stubGlobal("AudioContext", class { constructor() { throw new Error("audio disabled"); } });
    click("Start block");
    await vi.waitFor(() => expect(document.querySelector("[role=alert]")?.textContent).toContain("audio disabled"));
    expect(saved["nback-2"]).toBeUndefined();
  });

  it("presents a reverse span, accepts keyboard recall, saves the span and interrupts a later presentation", async () => {
    await open("Memory Trail");
    click("Classic");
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
    click("Classic");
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
    expect(document.querySelectorAll(".game-cover")).toHaveLength(7);
  });

  it("adapts Pattern Lab endlessly and resumes near the last level", async () => {
    await open("Pattern Lab");
    click("Open the lab");
    const level = () => Number(document.querySelectorAll(".game-stats strong")[2].textContent);
    const pick = (right: boolean) => {
      const { choices, answer } = adventurePattern(level(), () => 0);
      const index = choices.findIndex(choice => (choice === answer) === right);
      document.querySelectorAll<HTMLButtonElement>(".pattern-choice")[index].click(); flushSync();
    };
    for (let i = 0; i < 12; i++) { pick(i !== 2); if (i < 11) click("Next puzzle"); if (i === 1) expect(level()).toBeCloseTo(1.6); if (i === 2) expect(level()).toBeCloseTo(1); }
    expect(document.body.textContent).not.toContain("SESSION COMPLETE");
    const reached = level();
    expect(reached).toBeGreaterThan(3);
    click("Finish"); click("Try new puzzles");
    expect(level()).toBeCloseTo(reached - 1);
  });

  it("raises and lowers Memory Trail without lives and keeps its own record", async () => {
    await open("Memory Trail");
    vi.useFakeTimers();
    click("Start Run".replace("Run", "run")); tick(4000);
    const root = document.querySelector<HTMLDivElement>('[aria-label="Memory Trail controls"]')!;
    const keys = (value: string) => { for (const key of value) { root.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })); flushSync(); } };
    keys("121");
    expect(document.querySelector(".game-stats")?.textContent).toContain("Level1.3");
    for (let i = 0; i < 4; i++) { click("Next sequence"); tick(4000); keys("999"); }
    expect(document.querySelector(".game-stats")?.textContent).toContain("Level1.0");
    expect(document.body.textContent).not.toContain("RUN COMPLETE");
    click("Finish");
    await Promise.resolve(); flushSync();
    expect(saved).toEqual({ "span-adventure": 32 });
  });

  it("moves Dual N-back up after a strong block and down after a weak one", async () => {
    vi.stubGlobal("AudioContext", TestAudio);
    await open("Dual N-back");
    vi.useFakeTimers();
    click("Start Adventure");
    await vi.waitFor(() => expect(document.querySelector(".nback-actions")).not.toBeNull());
    const trials = nBackTrials(1, () => 0, 12);
    for (let i = 0; i < trials.length; i++) {
      if (i >= 1 && trials[i].position === trials[i - 1].position) click("Position");
      if (i >= 1 && trials[i].tone === trials[i - 1].tone) click("Tone");
      tick(3000);
    }
    expect(document.body.textContent).toContain("Next: 1-back at 2.6 s");
    click("Next block");
    await vi.waitFor(() => expect(document.querySelector(".nback-actions")).not.toBeNull());
    for (let i = 0; i < trials.length; i++) tick(2600);
    expect(document.body.textContent).toContain("Next: 1-back at 3.0 s");
    expect(saved["nback-adventure"]).toBe(50);
  });

  it("keeps Block Bloom Adventure going until Finish", async () => {
    await open("Block Bloom");
    click("Start Adventure");
    expect(document.querySelector(".game-stats")?.textContent).toContain("Level1.0");
    for (let move = 0; move < 120; move++) {
      const before = document.querySelector(".game-stats strong")!.textContent;
      outer: for (const slot of document.querySelectorAll<HTMLButtonElement>(".piece-slot:not(:disabled)")) {
        slot.click(); flushSync();
        for (const cell of document.querySelectorAll<HTMLButtonElement>(".block-cell:not(.filled)")) {
          cell.click(); flushSync();
          if (document.querySelector(".game-stats strong")!.textContent !== before) break outer;
        }
      }
      expect(document.querySelector(".game-stats strong")!.textContent).not.toBe(before);
    }
    click("Finish");
    expect(document.body.textContent).toContain("Final score");
    await vi.waitFor(() => expect(saved["blocks-adventure"]).toBeGreaterThan(0));
    expect(saved.blocks).toBeUndefined();
  });

  it("solves a Tbilisi Porter room, undoes moves and keeps separate records", async () => {
    await open("Tbilisi Porter");
    click("Microban · in order"); click("Start Microban");
    const root = document.querySelector<HTMLDivElement>('[aria-label="Tbilisi Porter controls"]')!;
    const key = (value: string) => { root.dispatchEvent(new KeyboardEvent("keydown", { key: value, bubbles: true, cancelable: true })); flushSync(); };
    const room = porterRoom(MICROBAN[0]);
    const arrow = (direction: string) => `Arrow${direction[0].toUpperCase()}${direction.slice(1)}`;
    const place = () => document.querySelector(".porter-man")!.getAttribute("style");
    const before = place();
    key(arrow(room.solution[0])); expect(place()).not.toBe(before);
    key("Backspace"); expect(place()).toBe(before);
    for (const direction of room.solution) key(arrow(direction));
    expect(document.body.textContent).toContain("Room cleared!");
    click("Next room");
    expect(document.querySelector(".porter-title")?.textContent).toContain("Room 2 of 146");
    await vi.waitFor(() => expect(saved["porter-microban"]).toBeGreaterThan(room.pushes * 10));
    expect(saved["porter-adventure"]).toBeUndefined();
  });

  it("lowers Tbilisi Porter once per abandoned room and shows a paid hint", async () => {
    localStorage.setItem("grafium.games.adventure.porter", "6");
    await open("Tbilisi Porter");
    click("Random"); click("Start Random");
    const stats = () => document.querySelector(".game-stats")!.textContent!;
    expect(stats()).toContain("Level5.0");
    click("Skip");
    expect(stats()).toContain("Level4.0");
    vi.useFakeTimers();
    click("Help 25$"); tick(8000);
    expect(stats()).toContain("75$");
    expect(document.body.textContent).toContain("The first push of a solution");
  });

  it("moves Tbilisi Porter up after a clear, leaps on request and does not repeat solved rooms", async () => {
    await open("Tbilisi Porter");
    click("Random"); click("Start Random");
    const root = document.querySelector<HTMLDivElement>('[aria-label="Tbilisi Porter controls"]')!;
    const stats = () => document.querySelector(".game-stats")!.textContent!;
    const first = PORTER_MAPS.find(map => map.level === 1)!;
    for (const direction of porterRoom(first).solution) {
      root.dispatchEvent(new KeyboardEvent("keydown", { key: `Arrow${direction[0].toUpperCase()}${direction.slice(1)}`, bubbles: true, cancelable: true })); flushSync();
    }
    expect(document.body.textContent).toContain("Room cleared!");
    expect(stats()).toContain("Level2.0");
    click("Too easy, +3 levels");
    expect(stats()).toContain("Level5.0");
    expect(JSON.parse(localStorage.getItem("grafium.games.porter.solved")!)).toEqual([first.id]);
  });

  it("solves, retries and reveals numbered checkmate puzzles without scoring help", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await open("Checkmate");
    const square = (name: string) => { document.querySelector<HTMLButtonElement>(`[data-square="${name}"]`)!.click(); flushSync(); };
    const play = (move: string) => { square(move.slice(0, 2)); square(move.slice(2, 4)); };
    const text = () => document.querySelector(".arcade-panel")!.textContent!;
    const puzzle = MATE_BOOKS[2].find(({ moves }) => moves.every(move => move.length === 4))!;
    click("Puzzle books"); click("Mate in 2");
    const input = document.querySelector<HTMLInputElement>(".mate-number input")!;
    input.value = String(puzzle.number); input.dispatchEvent(new Event("input", { bubbles: true })); flushSync();
    click("Open puzzle");
    expect(text()).toContain(`Mate in 2 · No. ${puzzle.number}`);
    const wrong = matePosition(puzzle, 1).moves({ verbose: true }).find(move => move.lan !== puzzle.moves[1] && !move.promotion && !move.san.endsWith("#"))!;
    play(wrong.lan);
    expect(text()).toContain("is not it");
    play(puzzle.moves[1]); tick(600);
    expect(text()).toContain("Mate in 1.");
    play(puzzle.moves[3]);
    expect(text()).toContain("Checkmate!");
    await vi.waitFor(() => expect(saved["mates-books"]).toBe(1));
    click("Next puzzle");
    expect(text()).toContain(`No. ${puzzle.number + 1}`);
    click("Show solution"); tick(5000);
    expect(text()).toContain("is the mate");
    click("Books");
    expect(text()).toContain("1 solved");
    expect(document.querySelector<HTMLInputElement>(".mate-number input")!.value).toBe(String(puzzle.number + 1));

    click("Adventure"); click("Start Adventure");
    click("Show solution"); tick(5000); click("Finish");
    expect(text()).toContain("0 puzzles solved");
    expect(saved["mates-adventure"]).toBeUndefined();
  });

  it("plays the same Adventure rooms in order, remembers the place and replays any room by name", async () => {
    await open("Tbilisi Porter");
    const root = document.querySelector<HTMLDivElement>('[aria-label="Tbilisi Porter controls"]')!;
    const solve = (map: typeof COURSE[number]) => {
      for (const direction of porterRoom(map).solution) {
        root.dispatchEvent(new KeyboardEvent("keydown", { key: `Arrow${direction[0].toUpperCase()}${direction.slice(1)}`, bubbles: true, cancelable: true })); flushSync();
      }
      expect(document.body.textContent).toContain("Room cleared!");
    };
    const title = () => document.querySelector(".porter-title")!.textContent!;
    click("Start Adventure");
    expect(title()).toContain(mapName(COURSE[0])); expect(title()).toContain("Room 1 of 232");
    solve(COURSE[0]);
    expect(title()).toContain(mapName(COURSE[0]));
    const moves = porterRoom(COURSE[0]).solution.length;
    expect(title()).toContain(`Your best ${moves} moves`);
    const score = () => [...document.querySelectorAll(".game-stats div")].find(item => item.textContent!.startsWith("Score"))!.textContent;
    const earned = score();
    click("Play again"); solve(COURSE[0]);
    expect(score()).toBe(earned);
    click("Next room"); expect(title()).toContain(mapName(COURSE[1]));
    click("Finish"); click("Change mode");
    expect(button("Continue at room 2")).toBeDefined();
    await vi.waitFor(() => expect(saved["porter-course"]).toBeGreaterThan(0));
    expect(saved["porter-adventure"]).toBeUndefined();

    const rooms = () => [...document.querySelectorAll<HTMLButtonElement>(".porter-finder li button")];
    expect(rooms().map(item => item.querySelector("strong")!.textContent)).toEqual([mapName(COURSE[1]), mapName(COURSE[0])]);
    const input = document.querySelector<HTMLInputElement>(".porter-finder input")!;
    const target = COURSE[50];
    input.value = mapName(target).slice(1).toLowerCase(); input.dispatchEvent(new Event("input", { bubbles: true })); flushSync();
    expect(rooms()).toHaveLength(1);
    rooms()[0].click(); flushSync();
    expect(title()).toContain(mapName(target)); expect(title()).toContain("Adventure room 51");
    const before = { ...saved };
    solve(target);
    expect(saved).toEqual(before);
    click("Rooms");
    expect(button("Continue at room 2")).toBeDefined();
    expect(rooms()[0].textContent).toContain(`Best ${porterRoom(target).solution.length} moves`);
  });

  it("grows one bonus fruit per chest put in place in Tbilisi Porter and pays for it once", async () => {
    await open("Tbilisi Porter");
    click("Microban · in order"); click("Start Microban");
    const root = document.querySelector<HTMLDivElement>('[aria-label="Tbilisi Porter controls"]')!;
    const play = (direction: string) => {
      const key = direction === "undo" ? "u" : `Arrow${direction[0].toUpperCase()}${direction.slice(1)}`;
      root.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })); flushSync();
    };
    const cellOf = (selector: string, cols: number) => {
      const [x, y] = document.querySelector(selector)!.getAttribute("style")!.match(/\d+/g)!.map(Number);
      return y / 17 * cols + x / 20;
    };
    const score = () => Number([...document.querySelectorAll(".game-stats div")].find(item => item.textContent!.startsWith("Score"))!.querySelector("strong")!.textContent);
    for (const map of MICROBAN) {
      const room = porterRoom(map);
      let state = enterRoom(room);
      for (const direction of room.solution) {
        play(direction); state = stepPorter(room, state, direction)!;
        if (!document.querySelector(".porter-fruit")) continue;
        const before = score();
        const path = walkTo(room, state.chests, state.player, cellOf(".porter-fruit", room.cols))!;
        path.forEach(play);
        expect([30, 40, 50]).toContain(score() - before);
        const after = score();
        play("undo"); play(path.at(-1)!);
        expect(score()).toBe(after);
        expect(document.querySelector(".porter-fruit")).toBeNull();
        return;
      }
      click("Next room");
    }
    throw new Error("No fruit appeared");
  });
});
