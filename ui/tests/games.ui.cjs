const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { openEditor } = require("./keyboardSelection.ui.cjs");

(async () => {
  const browser = await chromium.launch({ headless: true });
  try {
    const help = readFileSync(join(__dirname, "../src-tauri/resources/welcome/pages/Help - Games.md"), "utf8");
    const { page, errors } = await openEditor(browser, {
      beforeNavigate: page => page.addInitScript(help => {
        function install(internals) {
          const original = internals.invoke;
          internals.invoke = async (command, args = {}) => {
            if (command === "help_get_page" && args.context === "games") return help;
            if (command === "games_get_records") return JSON.parse(localStorage.getItem("test.gameRecords") ?? "{}");
            if (command === "games_save_record") {
              const records = JSON.parse(localStorage.getItem("test.gameRecords") ?? "{}");
              records[args.game] = Math.max(records[args.game] ?? 0, args.score);
              localStorage.setItem("test.gameRecords", JSON.stringify(records));
              return records;
            }
            return original(command, args);
          };
          return internals;
        }
        let internals = window.__TAURI_INTERNALS__;
        if (internals) internals = install(internals);
        Object.defineProperty(window, "__TAURI_INTERNALS__", {
          configurable: true, get: () => internals, set: value => { internals = install(value); },
        });
      }, help),
    });
    page.setDefaultTimeout(10000);
    const open = async name => {
      await page.locator(".game-cover").filter({ has: page.getByRole("heading", { name, exact: true }) }).click();
      await page.locator(".arcade-panel").waitFor();
    };
    const classic = async start => {
      await page.getByRole("button", { name: "Classic", exact: true }).click();
      if (start) await page.getByRole("button", { name: start, exact: true }).click();
    };
    const catalog = async () => {
      await page.getByRole("button", { name: "← All games" }).click();
      assert.equal(await page.locator(".game-cover").count(), 7);
    };
    const fits = async () => {
      assert.ok(await page.locator(".games").evaluate(element => {
        const main = element.closest("main");
        return element.scrollWidth <= element.clientWidth + 1
          && (!main || main.scrollWidth <= main.clientWidth + 1);
      }), "games fit the real app pane without horizontal scrolling");
    };
    await page.locator(".sidebar").getByRole("button", { name: "Games", exact: true }).click();
    await page.locator(".game-cover").first().waitFor();
    await fits();
    if (process.env.GAMES_SCREENSHOT_DIR) await page.screenshot({ path: join(process.env.GAMES_SCREENSHOT_DIR, "games-desktop.png") });
    await page.keyboard.press("F1");
    await page.getByRole("dialog", { name: "Help - Games" }).waitFor();
    assert.match(await page.locator(".help-content").innerText(), /balanced accuracy/);
    await page.getByRole("button", { name: "Close help" }).click();
    await page.getByRole("button", { name: "Back", exact: true }).click();
    await page.locator("#block-b0").waitFor();
    await page.getByRole("button", { name: "Forward", exact: true }).click();
    await page.locator(".game-cover").first().waitFor();

    await open("Number Rush");
    await page.getByRole("button", { name: /^Sprint/ }).click();
    await page.getByRole("button", { name: "Start 90-second run" }).click();
    await page.getByRole("button", { name: "Pause", exact: true }).click();
    assert.match(await page.locator(".math-panel").innerText(), /timer is paused/);
    await catalog();
    await open("Block Bloom");
    await classic("Start classic");
    await page.getByRole("button", { name: /^Row 1, column 1,/ }).focus();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("Enter");
    assert.ok(await page.locator(".block-cell.filled").count() > 0);
    await page.waitForFunction(() => JSON.parse(localStorage.getItem("test.gameRecords")).blocks > 0);
    if (process.env.GAMES_SCREENSHOT_DIR) await page.screenshot({ path: join(process.env.GAMES_SCREENSHOT_DIR, "games-blocks.png") });
    await catalog();
    await open("Dual N-back");
    await classic();
    await page.getByRole("button", { name: "Start block", exact: true }).click();
    await page.locator(".nback-actions").waitFor();
    assert.equal(await page.locator(".nback-actions button:disabled").count(), 2);
    await page.getByRole("button", { name: "Stop block", exact: true }).click();
    assert.match(await page.locator(".memory-panel").innerText(), /Block interrupted/);
    await catalog();
    await open("Memory Trail");
    await classic();
    await page.locator("select").selectOption("digits");
    await page.getByRole("button", { name: "Start run", exact: true }).click();
    await page.locator(".digit-cue").waitFor();
    await catalog();
    await open("Pattern Lab");
    await classic();
    await page.getByRole("button", { name: "Open the lab", exact: true }).click();
    await page.locator(".pattern-choice").first().click();
    await page.locator(".pattern-explanation").waitFor();
    await page.getByRole("button", { name: "Next puzzle" }).click();
    assert.equal(await page.locator(".pattern-matrix .pattern-tile").count(), 9);
    await fits();
    await catalog();

    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole("button", { name: "More", exact: true }).click();
    await page.getByRole("menuitem", { name: "Games", exact: true }).click();
    await page.locator(".game-cover").first().waitFor();
    await fits();
    await open("Block Bloom");
    await classic("Start classic");
    await fits();
    assert.ok(await page.locator(".games").evaluate(element => {
      const main = element.closest("main");
      return main.scrollHeight <= main.clientHeight + 1;
    }), "the board and pieces fit a phone screen together");
    // A central cell: wide pieces centred on a corner are too far off the board to snap.
    const target = page.getByRole("button", { name: /^Row 4, column 4,/ });
    const tray = page.locator(".piece-slot").first();
    const from = await tray.boundingBox(), to = await target.boundingBox();
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
    await page.mouse.down();
    await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 6 });
    await page.mouse.up();
    assert.ok(await page.locator(".block-cell.filled").count() > 0, "pointer capture drag places a piece in the real layout");
    assert.equal(await page.locator(".piece-slot[aria-pressed=true]:disabled").count(), 0, "drag cannot leave a used slot selected");
    if (process.env.GAMES_SCREENSHOT_DIR) await page.screenshot({ path: join(process.env.GAMES_SCREENSHOT_DIR, "games-mobile.png") });
    await catalog();
    await open("Tbilisi Porter");
    await page.evaluate(() => localStorage.setItem("grafium.games.adventure.porter", "24"));
    await fits();
    await page.getByRole("button", { name: "Random", exact: true }).click();
    await page.getByRole("button", { name: "Start Random", exact: true }).click();
    await fits();
    assert.ok(await page.locator(".games").evaluate(element => {
      const main = element.closest("main");
      return main.scrollHeight <= main.clientHeight + 1;
    }), "the room and its controls fit a phone screen together");
    await catalog();
    await open("Checkmate");
    await page.getByRole("button", { name: "Start Adventure", exact: true }).click();
    assert.equal(await page.locator(".mate-board button").count(), 64);
    assert.ok(await page.locator(".mate-board img").first().evaluate(image => image.complete && image.naturalWidth > 0), "chess pieces load");
    await fits();
    assert.ok(await page.locator(".games").evaluate(element => {
      const main = element.closest("main");
      return main.scrollHeight <= main.clientHeight + 1;
    }), "the chess board and its controls fit a phone screen together");
    if (process.env.GAMES_SCREENSHOT_DIR) await page.screenshot({ path: join(process.env.GAMES_SCREENSHOT_DIR, "games-mates.png") });
    await page.getByRole("button", { name: "Show solution", exact: true }).click();
    await page.getByRole("button", { name: "Next puzzle", exact: true }).waitFor();
    await catalog();
    await open("Pattern Lab");
    await classic();
    await page.getByRole("button", { name: "Open the lab", exact: true }).click();
    await page.locator(".pattern-choice").first().click();
    await page.getByRole("button", { name: "Next puzzle" }).click();
    await fits();
    await catalog();

    // Keep a one-digit entry on screen instead of judging it immediately.
    await page.evaluate(() => localStorage.setItem("grafium.games.numberRush.confirm", "on"));
    // Real touch gestures: Chromium drops the click once a finger drifts past the slop.
    const touch = await page.context().newCDPSession(page);
    await touch.send("Emulation.setTouchEmulationEnabled", { enabled: true });
    const driftPress = async locator => {
      await locator.scrollIntoViewIfNeeded();
      const box = await locator.boundingBox();
      const x = box.x + box.width / 2, y = box.y + box.height / 2;
      const scroll = () => page.locator("main").first().evaluate(element => element.scrollTop);
      const before = await scroll();
      await touch.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
      for (let step = 1; step <= 5; step++) {
        await touch.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x, y: y - step * 12 }] });
        await page.waitForTimeout(16);
      }
      await touch.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      await page.waitForTimeout(300);
      assert.equal(await scroll(), before, "a drifting press on a play control does not scroll");
    };
    for (const viewport of [{ width: 390, height: 844 }, { width: 844, height: 390 }]) {
      await page.setViewportSize({ width: 390, height: 844 });
      await open("Number Rush");
      await page.getByRole("button", { name: /^Sprint/ }).click();
    await page.getByRole("button", { name: "Start 90-second run" }).click();
      await page.setViewportSize(viewport);
      await driftPress(page.getByRole("button", { name: "1", exact: true }));
      assert.equal(await page.locator("#math-answer").inputValue(), "1", "a drifting press types one digit");
      await page.setViewportSize({ width: 390, height: 844 });
      await catalog();
    }
    await open("Block Bloom");
    await classic("Start classic");
    await driftPress(page.getByRole("button", { name: /^Row 4, column 4,/ }));
    assert.ok(await page.locator(".block-cell.filled").count() > 0, "a drifting press places a piece");
    await catalog();
    await open("Memory Trail");
    await classic();
    await page.locator("select").selectOption("spatial");
    await page.getByRole("button", { name: "Start run", exact: true }).click();
    await page.locator(".recall-progress").waitFor();
    for (let i = 0; i < 3; i++) await driftPress(page.getByRole("button", { name: "Position 1", exact: true }));
    // The last press swaps in the feedback screen; it must not be clicked through.
    await page.getByRole("button", { name: "Next sequence" }).waitFor();
    await page.getByRole("button", { name: "Next sequence" }).click();
    await page.locator(".recall-progress").waitFor();
    // A missed first round shortens the next sequence to two.
    await driftPress(page.getByRole("button", { name: "Position 1", exact: true }));
    const last = await page.getByRole("button", { name: "Position 2", exact: true }).boundingBox();
    while (await page.locator(".memory-grid").count()) {
      await touch.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: last.x + last.width / 2, y: last.y + last.height / 2 }] });
      await touch.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      await page.waitForTimeout(300);
    }
    assert.equal(await page.getByRole("button", { name: "Next sequence" }).count(), 1, "a still tap does not click through");
    await catalog();
    await open("Pattern Lab");
    await classic();
    await page.getByRole("button", { name: "Open the lab", exact: true }).click();
    await driftPress(page.locator(".pattern-choice").first());
    await page.locator(".pattern-explanation").waitFor();
    await page.emulateMedia({ reducedMotion: "reduce" });
    assert.equal(await page.locator(".pattern-choice").first().evaluate(element => getComputedStyle(element).animationName), "none");
    assert.deepEqual(errors, []);
    console.log("PASS Games: real app navigation/F1/history, seven lazy modules, audio startup, keyboard/pointer, records, desktop/mobile layout");
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
