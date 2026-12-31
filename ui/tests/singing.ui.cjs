const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { join } = require("node:path");
const { openEditor } = require("./keyboardSelection.ui.cjs");

const NOTES = ["Do", "Do♯", "Re", "Re♯", "Mi", "Fa", "Fa♯", "Sol", "Sol♯", "La", "La♯", "Ti", "High Do"];
const HOME = 50, hz = midi => 440 * 2 ** ((midi - 69) / 12);
const shots = process.env.GAMES_SCREENSHOT_DIR;

(async () => {
  const browser = await chromium.launch({ headless: true, args: ["--autoplay-policy=no-user-gesture-required"] });
  try {
    const { page, errors } = await openEditor(browser, {
      beforeNavigate: page => page.addInitScript(() => {
        const install = internals => {
          const original = internals.invoke;
          internals.invoke = async (command, args = {}) => {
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
        };
        let internals = window.__TAURI_INTERNALS__;
        if (internals) internals = install(internals);
        Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, get: () => internals, set: value => { internals = install(value); } });
        // A singer: a sawtooth has the overtones of a voice.
        window.__micsOpen = 0;
        navigator.mediaDevices.getUserMedia = async () => {
          if (window.__denyMic) throw new DOMException("no", "NotAllowedError");
          // Like Android's permission question, which covers the page and uncovers it a little late.
          const cover = hidden => { Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden }); document.dispatchEvent(new Event("visibilitychange")); };
          cover(true); setTimeout(() => cover(false), 300);
          const context = new AudioContext(), voice = context.createOscillator(), gain = context.createGain(), out = context.createMediaStreamDestination();
          voice.type = "sawtooth"; gain.gain.value = 0;
          voice.connect(gain).connect(out); voice.start();
          window.__sing = hz => { gain.gain.value = hz ? 0.1 : 0; if (hz) voice.frequency.value = hz; };
          window.__micsOpen++;
          const track = out.stream.getTracks()[0], stop = track.stop.bind(track);
          track.stop = () => { window.__micsOpen--; stop(); void context.close(); };
          return out.stream;
        };
      }),
    });
    page.setDefaultTimeout(10000);
    const button = name => page.getByRole("button", { name, exact: true });
    const sing = async note => page.evaluate(value => window.__sing(value), note === null ? 0 : hz(HOME + note));
    const target = async () => NOTES.indexOf(await page.locator(".singing-title h3").innerText());
    const hops = async () => Number(await page.locator(".game-stats div", { hasText: "Hops" }).locator("strong").innerText());
    const listening = () => page.waitForFunction(() => /Now sing it|Higher|Lower|Hold/.test(document.querySelector(".singing-guide")?.textContent ?? ""));
    const hop = async (off = 0) => {
      await listening();
      const before = await hops(), note = await target();
      await sing(note + off);
      await page.waitForFunction(count => Number([...document.querySelectorAll(".game-stats div")].find(item => item.textContent.startsWith("Hops"))?.querySelector("strong").textContent ?? 999) > count, before);
      await sing(null);
      return note;
    };
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole("button", { name: "More", exact: true }).click();
    await page.getByRole("menuitem", { name: "Games", exact: true }).click();
    await page.locator(".game-cover").filter({ hasText: "Singing Grasshopper" }).click();
    if (shots) { await page.waitForTimeout(400); await page.screenshot({ path: join(shots, "sing-intro.png") }); }

    await page.evaluate(() => { window.__denyMic = true; });
    await button("Start Adventure").click();
    await page.getByRole("alert").filter({ hasText: "may not use the microphone" }).waitFor();
    await page.evaluate(() => { window.__denyMic = false; });
    await button("Start Adventure").click();
    await page.getByRole("heading", { name: "Hum a low, easy note." }).waitFor();
    await sing(0.2);
    await page.getByRole("heading", { name: "That is your Do." }).waitFor();
    assert.equal(await page.evaluate(() => localStorage.getItem("grafium.games.singing.do")), String(HOME));
    await sing(null);
    await button("Start hopping").click();
    await listening();
    assert.ok(await page.locator(".games").evaluate(element => {
      const main = element.closest("main");
      return main.scrollHeight <= main.clientHeight + 1 && element.scrollWidth <= element.clientWidth + 1;
    }), "the scene and its controls fit a phone screen together");

    const first = await target();
    await sing(first - 1.5);
    await page.waitForFunction(() => document.querySelector(".singing-guide").textContent.includes("Higher"));
    if (shots) await page.screenshot({ path: join(shots, "sing-low.png") });
    await sing(first + 1.5);
    await page.waitForFunction(() => document.querySelector(".singing-guide").textContent.includes("Lower"));
    await page.waitForTimeout(800);
    assert.equal(await hops(), 0, "a wrong note never hops, however long it is held");
    await sing(first);
    await page.waitForFunction(() => document.querySelector(".singing-guide").textContent.includes("Hold"));
    if (shots) { await page.waitForTimeout(200); await page.screenshot({ path: join(shots, "sing-hold.png") }); await page.waitForTimeout(560); await page.screenshot({ path: join(shots, "sing-leap.png") }); }
    await page.waitForFunction(() => document.querySelector(".game-stats").textContent.includes("Hops1"));
    await sing(null);
    for (let i = 0; i < 5; i++) await hop();
    assert.ok(await page.evaluate(() => Number(localStorage.getItem("grafium.games.adventure.singing"))) > 2, "six clean hops raise the level");
    await listening();
    await button("Skip").click();
    if (shots) { await page.waitForTimeout(330); await page.screenshot({ path: join(shots, "sing-fall.png") }); await page.waitForTimeout(900); await page.screenshot({ path: join(shots, "sing-grumpy.png") }); }
    await hop();
    await button("Finish").click();
    assert.equal(await page.evaluate(() => window.__micsOpen), 0, "the microphone closes with the run");
    assert.ok(await page.evaluate(() => JSON.parse(localStorage.getItem("test.gameRecords"))["singing-adventure"]) > 0);

    // A time limit drops him, and a phrase heard once keeps its names secret.
    await page.evaluate(() => localStorage.setItem("grafium.games.adventure.singing", "11"));
    await button("Play again").click();
    await listening();
    assert.equal(await page.locator(".singing-title h3").innerText(), "?");
    await page.waitForFunction(() => /That was/.test(document.querySelector(".singing-guide").textContent), null, { timeout: 12000 });
    await button("Finish").click();
    await button("Change mode").click();

    await button("Exercises & songs").click();
    await page.getByRole("button", { name: /^Arpeggio/ }).click();
    const sung = [];
    for (let i = 0; i < 7; i++) sung.push(await hop(0.05));
    assert.deepEqual(sung, [0, 4, 7, 12, 7, 4, 0]);
    await page.getByLabel("3 stars", { exact: true }).first().waitFor();
    if (shots) await page.screenshot({ path: join(shots, "sing-song.png") });
    assert.equal(await page.evaluate(() => window.__micsOpen), 0);
    assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem("test.gameRecords"))["singing-songs"]), 3);
    await button("All exercises").click();
    await page.getByRole("button", { name: /^Arpeggio.*3 stars/ }).waitFor();
    await button("Practice").click();
    await button("Start practising").click();
    await page.getByText("Sing any note.").waitFor();
    await sing(4);
    await page.locator(".practice-note").filter({ hasText: "Mi" }).waitFor();
    await sing(null);
    await button("Interval").click();
    const say = text => page.waitForFunction(text => document.querySelector(".singing-guide").textContent.includes(text), text);
    for (const [note, name] of [[0, "Do"], [4, "Mi"]]) {
      await say(`Sing ${name}.`);
      await sing(note - 1.4); await say("Higher"); await page.waitForTimeout(500);
      await sing(note); await say("In tune"); await page.waitForTimeout(500);
      if (shots) await page.screenshot({ path: join(shots, `practice-${name}.png`) });
      await page.waitForTimeout(400); await sing(null);
    }
    await page.getByText("1 ✓").waitFor();
    assert.ok(await page.locator(".games").evaluate(element => { const main = element.closest("main"); return main.scrollHeight <= main.clientHeight + 1 && element.scrollWidth <= element.clientWidth + 1; }), "Practice fits a phone screen");
    // By ear: no hints while singing, then the truth.
    await button("2. By ear").click();
    await say("Sing Do.");
    await sing(0); await say("Mi…");
    assert.equal(await page.locator(".practice-note strong").innerText(), "?");
    await sing(3.4); await say("Do ✓ · Mi 60 cents too low");
    await sing(null);
    if (shots) await page.screenshot({ path: join(shots, "practice-ear.png") });
    await button("3. Memory").click();
    await say("Sing Do."); await sing(0); await say("Mi…"); await sing(4); await say("Do ✓ · Mi ✓");
    await sing(null);
    await button("Surprise me").click();
    await say("Listen");
    await button("A 440").click();
    await say("Listen");
    await button("Done").click();
    // Standard notes: Do is C3 whatever the voice, and a note is recalled with nothing played.
    await button("Low C").click();
    await button("Start practising").click();
    await button("One note").click();
    await button("3. Memory").click();
    await page.locator(".practice select").selectOption("4");
    await say("Sing Mi.");
    await page.evaluate(hz => window.__sing(hz), hz(52)); await say("Mi ✓");
    assert.match(await page.locator(".practice-note").innerText(), /E3/);
    await sing(null);
    if (shots) await page.screenshot({ path: join(shots, "practice-standard.png") });
    await button("Done").click();
    if (shots) { await page.locator(".singing-anchor").scrollIntoViewIfNeeded(); await page.screenshot({ path: join(shots, "practice-z-intro.png") }); }
    await button("My voice").click();
    assert.equal(await page.evaluate(() => window.__micsOpen), 0, "the microphone closes with practice");
    await button("Pitch Master").click();
    await button("Start listening").click();
    await page.getByText("Is the second note higher or lower?").waitFor();
    await page.waitForTimeout(1000);
    if (shots) await page.screenshot({ path: join(shots, "ear-ask.png") });
    for (let i = 0; i < 8; i++) {
      await page.locator(".pitch-answers button").first().click();
      await page.waitForTimeout(500);
      if (shots && i < 2) await page.screenshot({ path: join(shots, `ear-${i}.png`) });
      assert.ok(await page.locator(".games").evaluate(element => { const main = element.closest("main"); return main.scrollHeight <= main.clientHeight + 1; }), "Pitch Master fits a phone screen");
      await button("Next").click();
    }
    await button("Finish").click();
    await page.getByText(/of 8 right/).waitFor();
    assert.equal(await page.evaluate(() => window.__micsOpen), 0, "listening needs no microphone");
    assert.deepEqual(errors, []);
    console.log("PASS Singing Grasshopper: permission, tuning, wrong and right notes, levels, falls, hidden notes, exercises, microphone release, Practice, Pitch Master");
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
