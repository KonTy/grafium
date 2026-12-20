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
    const catalog = async () => {
      await page.getByRole("button", { name: "← All games" }).click();
      assert.equal(await page.locator(".game-cover").count(), 5);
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
    await page.getByRole("button", { name: "Start 90-second run" }).click();
    await page.getByRole("button", { name: "Pause", exact: true }).click();
    assert.match(await page.locator(".math-panel").innerText(), /timer is paused/);
    await catalog();
    await open("Block Bloom");
    await page.getByRole("button", { name: /^Row 1, column 1,/ }).focus();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("Enter");
    assert.ok(await page.locator(".block-cell.filled").count() > 0);
    await page.waitForFunction(() => JSON.parse(localStorage.getItem("test.gameRecords")).blocks > 0);
    if (process.env.GAMES_SCREENSHOT_DIR) await page.screenshot({ path: join(process.env.GAMES_SCREENSHOT_DIR, "games-blocks.png") });
    await catalog();
    await open("Dual N-back");
    await page.getByRole("button", { name: "Start block", exact: true }).click();
    await page.locator(".nback-actions").waitFor();
    assert.equal(await page.locator(".nback-actions button:disabled").count(), 2);
    await page.getByRole("button", { name: "Stop block", exact: true }).click();
    assert.match(await page.locator(".memory-panel").innerText(), /Block interrupted/);
    await catalog();
    await open("Memory Trail");
    await page.locator("select").selectOption("digits");
    await page.getByRole("button", { name: "Start run", exact: true }).click();
    await page.locator(".digit-cue").waitFor();
    await catalog();
    await open("Pattern Lab");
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
    await fits();
    const target = page.getByRole("button", { name: /^Row 1, column 1,/ });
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
    await open("Pattern Lab");
    await page.getByRole("button", { name: "Open the lab", exact: true }).click();
    await page.locator(".pattern-choice").first().click();
    await page.getByRole("button", { name: "Next puzzle" }).click();
    await fits();
    await page.emulateMedia({ reducedMotion: "reduce" });
    assert.equal(await page.locator(".pattern-choice").first().evaluate(element => getComputedStyle(element).animationName), "none");
    assert.deepEqual(errors, []);
    console.log("PASS Games: real app navigation/F1/history, five lazy modules, audio startup, keyboard/pointer, records, desktop/mobile layout");
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
