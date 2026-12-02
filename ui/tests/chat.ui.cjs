// Global Chat keeps its focus/layout/history/privacy regressions after unification.
// The removed local/internet preference persistence tests are replaced by explicit
// context/mode routing and fresh-session defaults; no obsolete preference API is needed.
const {
  assert, panel, input, context, mode, button, composer, send, finish, runCases, frames,
} = require("./assistantFixture.cjs");

async function leaveChat(page) {
  await page.getByRole("button", { name: "All Pages", exact: true }).first().click();
  await page.locator(".chat-view").waitFor({ state: "hidden" });
  const filter = page.getByPlaceholder("New page title...");
  await filter.fill("Focus stays outside Chat");
  return filter;
}
async function returnToChat(page) {
  await page.keyboard.press("Alt+c");
  await input(page).waitFor();
  await frames(page);
}
async function focused(page) {
  await page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "Message");
}
const modelStatus = page => panel(page).getByRole("button", { name: /^Model & index status/ });
const modelMenu = page => panel(page).getByRole("dialog", { name: "Model & index status", exact: true });
const metrics = (page) => composer(page).evaluate((node) => {
  const input = node.querySelector("textarea");
  const pane = node.closest(".assistant-conversation");
  const style = getComputedStyle(pane);
  const bounds = node.getBoundingClientRect();
  const controls = [...node.querySelectorAll("textarea, select, label, button")]
    .filter(control => control.getClientRects().length && !control.closest("[popover]"));
  return {
    height: bounds.height, bottom: bounds.bottom,
    limit: (pane.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)) / 2,
    inputHeight: input.clientHeight, scrollHeight: input.scrollHeight, overflow: getComputedStyle(input).overflowY,
    transcriptHeight: pane.querySelector(".chat-log").clientHeight,
    contained: controls.every((control) => {
      const rect = control.getBoundingClientRect();
      return rect.left >= bounds.left - 1 && rect.right <= bounds.right + 1
        && rect.top >= bounds.top - 1 && rect.bottom <= bounds.bottom + 1;
    }),
    unobscured: controls.filter(control => control.matches("select, button")).every((control) => {
      const rect = control.getBoundingClientRect();
      return control.contains(document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2));
    }),
    obscured: controls.filter(control => control.matches("select, button")).flatMap((control) => {
      const rect = control.getBoundingClientRect();
      const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
      return control.contains(hit) ? [] : [{ control: control.getAttribute("aria-label") || control.textContent,
        rect: rect.toJSON(), hit: hit?.outerHTML.slice(0, 200) }];
    }),
  };
});

const cases = [
  ["Chat endpoint discovery and per-conversation model selection", { global: true }, async (page) => {
    const picker = () => panel(page).getByRole("combobox", { name: "Chat model", exact: true });
    assert.equal(await picker().inputValue(), "");
    if (process.env.UI_TEST_SCREENSHOT_DIR) await panel(page).screenshot({
      path: require("node:path").join(process.env.UI_TEST_SCREENSHOT_DIR, "grafium-model-picker-before.png"),
    });
    await page.keyboard.press("Alt+s");
    const section = page.locator("details.settings-section").filter({ has: page.locator(".ai-settings") });
    if (await section.getAttribute("open") === null) await section.locator("summary").click();
    const settings = page.getByRole("region", { name: "Chat model connections" });
    await settings.getByRole("button", { name: "Add connection", exact: true }).click();
    await settings.getByRole("textbox", { name: "Connection name", exact: true }).fill("Synthetic Spark");
    await settings.getByRole("textbox", { name: "Connection base URL", exact: true }).fill("http://synthetic-server.invalid/v1");
    await settings.getByRole("button", { name: "Find all models", exact: true }).click();
    await settings.getByText("2 enabled", { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.length), 0);
    await settings.getByRole("combobox", { name: "Default Chat model", exact: true }).selectOption({ label: "Synthetic One" });
    await settings.getByRole("button", { name: "Save Chat models", exact: true }).click();
    await settings.getByText("Chat models saved. Existing conversations keep their selection.").waitFor();
    await page.keyboard.press("Alt+c");
    await picker().waitFor();
    assert.equal(await picker().inputValue(), "", "saving a new default must not retarget an existing conversation");
    await page.locator("button.new-chat").click();
    await page.waitForFunction(() => document.querySelector('select[aria-label="Chat model"]')?.value.includes("synthetic-one"));
    await context(page).selectOption("none");
    await page.evaluate(() => {
      window.__assistantFixture.connected = false;
      window.dispatchEvent(new Event("ai-configuration-changed"));
    });
    const first = await send(page, "Synthetic endpoint request");
    assert.equal(first.args.modelSelection.modelId, "synthetic-one");
    assert.ok(first.args.conversationId);
    const secondSelection = await picker().locator("option").filter({ hasText: "Synthetic Two" }).getAttribute("value");
    await picker().selectOption(secondSelection);
    const second = await send(page, "A second synthetic request");
    assert.equal(second.args.modelSelection.modelId, "synthetic-two");
    assert.equal(second.args.conversationId, first.args.conversationId);
    await panel(page).getByRole("button", { name: "Release reservation", exact: true }).click();
    await panel(page).getByText("This conversation's reservation was released.").waitFor();
    const result = await page.evaluate(() => {
      const fixture = window.__assistantFixture;
      return {
        releases: fixture.releases, titles: fixture.titleSuggestions,
        saved: fixture.calls.filter(({ cmd }) => cmd === "save_chat_thread").at(-1)?.args.thread,
        otherAiWrites: fixture.calls.filter(({ cmd }) => cmd === "ai_set_config"),
      };
    });
    assert.deepEqual(result.releases, [{ selection: second.args.modelSelection, conversationId: second.args.conversationId }]);
    assert.equal(JSON.parse(result.saved.modelSelectionJson).modelId, "synthetic-two");
    assert.deepEqual(result.titles, [], "endpoint chats never send titles to the unrelated default model");
    assert.deepEqual(result.otherAiWrites, []);
    if (process.env.UI_TEST_SCREENSHOT_DIR) await panel(page).screenshot({
      path: require("node:path").join(process.env.UI_TEST_SCREENSHOT_DIR, "grafium-model-picker-after.png"),
    });
  }],

  ["Provider dialog finds models, defaults to loaded Spark, and switches to embedded Chat", { global: true }, async (page) => {
    const picker = () => panel(page).getByRole("combobox", { name: "Chat model", exact: true });
    await page.keyboard.press("Alt+s");
    const section = page.locator("details.settings-section").filter({ has: page.locator(".ai-settings") });
    if (await section.getAttribute("open") === null) await section.locator("summary").click();
    const ai = page.locator(".ai-settings");
    await ai.getByRole("button", { name: "Local", exact: true }).click();
    await ai.locator("#ai-local-base-url").fill("http://synthetic-server.invalid/v1");
    const providerForm = ai.locator(".settings-section").filter({ has: page.locator("#ai-local-base-url") });
    await providerForm.scrollIntoViewIfNeeded();
    if (process.env.UI_TEST_SCREENSHOT_DIR) await providerForm.screenshot({
      path: require("node:path").join(process.env.UI_TEST_SCREENSHOT_DIR, "grafium-provider-discovery-before.png"),
    });
    await ai.getByRole("button", { name: "Find all models", exact: true }).click();
    await ai.locator("#ai-local-llm-model").selectOption("synthetic-two");
    if (process.env.UI_TEST_SCREENSHOT_DIR) await providerForm.screenshot({
      path: require("node:path").join(process.env.UI_TEST_SCREENSHOT_DIR, "grafium-provider-discovery-after.png"),
    });
    await ai.getByRole("button", { name: "Save endpoint for Chat", exact: true }).click();
    await ai.getByText("Endpoint saved for Chat; other AI settings are unchanged.").waitFor();
    assert.ok((await ai.getByRole("combobox", { name: "Default Chat model", exact: true }).inputValue()).startsWith("loaded:"));
    await page.keyboard.press("Alt+c");
    await picker().waitFor();
    assert.equal(await picker().inputValue(), "", "an existing conversation stays pinned");
    await page.locator("button.new-chat").click();
    await page.waitForFunction(() => document.querySelector('select[aria-label="Chat model"]')?.value.includes("synthetic-one"));
    await context(page).selectOption("none");
    assert.equal((await send(page, "Use the already loaded model")).args.modelSelection.modelId, "synthetic-one");
    const counts = await page.evaluate(() => ({
      status: window.__assistantFixture.calls.filter(call => call.cmd === "loaded_chat_model").length,
      catalog: window.__assistantFixture.calls.filter(call => call.cmd === "discover_chat_models").length,
      local: window.__assistantFixture.calls.filter(call => call.cmd === "chat_local_models").length,
    }));
    assert.equal(counts.status, 1);
    assert.equal(counts.catalog, 1);
    const localValue = await picker().locator("option").filter({ hasText: "local-chat.gguf" }).getAttribute("value");
    await picker().selectOption(localValue);
    const local = await send(page, "Use a model on this computer");
    assert.deepEqual(local.args.modelSelection, { localModelPath: "/synthetic/models/local-chat.gguf" });
    assert.equal(await panel(page).getByRole("button", { name: "Release reservation", exact: true }).count(), 0);
    const after = await page.evaluate(() => ({
      status: window.__assistantFixture.calls.filter(call => call.cmd === "loaded_chat_model").length,
      catalog: window.__assistantFixture.calls.filter(call => call.cmd === "discover_chat_models").length,
      local: window.__assistantFixture.calls.filter(call => call.cmd === "chat_local_models").length,
      aiWrites: window.__assistantFixture.calls.filter(call => call.cmd === "ai_set_config"),
      saved: window.__assistantFixture.calls.filter(call => call.cmd === "save_chat_thread").at(-1).args.thread.modelSelectionJson,
    }));
    assert.deepEqual({ status: after.status, catalog: after.catalog, local: after.local }, counts, "questions and streamed text never rescan models or reread status");
    assert.deepEqual(JSON.parse(after.saved), local.args.modelSelection);
    assert.deepEqual(after.aiWrites, []);
    await page.evaluate(() => { window.__assistantFixture.loadedModelError = "No Spark model is ready"; });
    await page.locator("button.new-chat").click();
    await panel(page).getByText(/Could not choose the default model:.*No Spark model is ready/).waitFor();
    assert.equal(await button(page, "Send").isDisabled(), true);
  }],

  ["Chat disables Library context when no on-device chat model is available", { global: true }, async (page) => {
    await page.evaluate(() => {
      window.__assistantFixture.libraryChatAvailable = false;
      window.__assistantFixture.libraryChatReason = "Library questions need a chat model on this computer, so book and transcript text never leaves it. Choose one in Settings > AI.";
      window.dispatchEvent(new Event("ai-configuration-changed"));
    });
    await panel(page).getByText("Library questions need a chat model on this computer").waitFor();
    const libraryOptionDisabled = await context(page).evaluate(select => [...select.options].find(option => option.value === "library")?.disabled);
    assert.equal(libraryOptionDisabled, true);
    const call = await send(page, "Do not use library", true);
    assert.notDeepEqual(call.args.context, { kind: "library" });
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.some(({ args }) => args.context.kind === "library")), false);
  }],

  ["Chat Library context sends Library scope and opens source chips", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.allowReaderWrites = true; });
    await mode(page).selectOption("web");
    await context(page).selectOption("library");
    await panel(page).getByText("Library answers stay on this device; web search is off for Library questions.").waitFor();
    assert.equal(await mode(page).inputValue(), "answer");
    assert.equal(await mode(page).isDisabled(), true);
    const call = await send(page, "What did the library say?", true);
    assert.deepEqual(call.args.context, { kind: "library" });
    assert.equal(call.args.mode, "answer");
    await panel(page).locator(".library-source-chip", { hasText: "Library fixture" }).waitFor();
    await panel(page).locator(".library-source-chip", { hasText: "1:05" }).click();
    await page.getByRole("heading", { name: "Library fixture", exact: true }).waitFor();
    await page.getByText("Opened the cited Library position. Press Play when ready.").waitFor();
    const readerWrites = await page.evaluate(() => window.__assistantFixture.writes.map(({ cmd }) => cmd));
    assert.ok(readerWrites.includes("reader_rescan"), "App refreshed Library before opening the cited source");
  }],
  ["Chat shimmer uses grey and the exact theme foreground without resizing text", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "Show progress styling", true);
    const label = panel(page).locator(".trail-label").first();
    await label.waitFor();
    for (const [foreground, background] of [
      ["rgb(255, 255, 255)", "rgb(0, 0, 0)"],
      ["rgb(0, 0, 0)", "rgb(255, 255, 255)"],
      ["rgb(63, 220, 142)", "rgb(0, 0, 0)"],
    ]) {
      await panel(page).evaluate((node, { foreground, background }) => {
        node.style.setProperty("--text-primary", foreground);
        node.style.setProperty("--bg-primary", background);
      }, { foreground, background });
      const style = await label.evaluate(node => {
        const style = getComputedStyle(node);
        return { image: style.backgroundImage, repeat: style.backgroundRepeat,
          size: style.backgroundSize, font: style.fontSize,
          animations: node.getAnimations().map(animation => ({
            name: animation.animationName, iterations: animation.effect.getTiming().iterations,
          })) };
      });
      assert.ok(style.image.includes("rgb(118, 118, 118) 37%"));
      assert.ok(style.image.includes(`${foreground} 50%`), style.image);
      assert.ok(style.image.includes("rgb(118, 118, 118) 63%"));
      assert.equal(style.repeat, "no-repeat");
      assert.equal(style.size, "300% 100%");
      assert.deepEqual(style.animations, [{ name: "shimmer-sweep", iterations: Infinity }]);
      await label.evaluate(node => {
        const animation = node.getAnimations()[0];
        animation.pause();
        animation.currentTime = 0;
      });
      const before = await label.boundingBox();
      const grey = await label.screenshot({ animations: "allow" });
      await label.evaluate(node => { node.getAnimations()[0].currentTime = 1575; });
      const highlight = await label.screenshot({ animations: "allow" });
      assert.equal(grey.equals(highlight), false, `visible foreground sweep for ${foreground}`);
      assert.deepEqual(await label.boundingBox(), before, "shimmer never changes text geometry");
      await page.emulateMedia({ reducedMotion: "reduce" });
      await frames(page);
      await page.waitForFunction(() => {
        const node = document.querySelector(".assistant-conversation .trail-label");
        const style = getComputedStyle(node);
        return style.webkitTextFillColor === style.color;
      });
      const reduced = await label.evaluate(node => {
        const style = getComputedStyle(node);
        return { image: style.backgroundImage, fill: style.webkitTextFillColor,
          color: style.color, font: style.fontSize, animation: style.animationName };
      });
      assert.equal(reduced.image, "none");
      assert.equal(reduced.fill, reduced.color, "static text keeps its readable label colour");
      assert.equal(reduced.font, style.font);
      assert.equal(reduced.animation, "none");
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await frames(page);
    }
    const finite = await label.evaluate(node => {
      const probe = document.createElement("span");
      probe.className = "shimmer";
      probe.textContent = "Loading";
      node.parentElement.append(probe);
      const animations = probe.getAnimations();
      const iterations = animations.find(a => a.animationName === "shimmer-sweep").effect.getTiming().iterations;
      animations.forEach(animation => animation.finish());
      const style = getComputedStyle(probe);
      const result = { iterations, fill: style.webkitTextFillColor, color: style.color };
      probe.remove();
      return result;
    });
    assert.equal(finite.iterations, 6);
    assert.equal(finite.fill, finite.color, "finite shimmer settles into solid text");
    await finish(page, call.args.requestId, "Styling checked.");
    assert.equal(await panel(page).locator(".shimmer").count(), 0, "finished requests stop shimmering");
  }],
  ["Chat sender icons preserve names and fit narrow message headers", { global: true }, async (page) => {
    await mode(page).selectOption("web");
    await send(page, "Explain these message icons");
    const messages = panel(page).locator(".msg");
    assert.equal(await messages.count(), 2);
    for (const [index, name] of ["You", "Grafium AI"].entries()) {
      const sender = messages.nth(index).locator(".msg-sender");
      assert.equal((await sender.innerText()).trim(), name);
      assert.equal(await sender.locator('svg[aria-hidden="true"][focusable="false"]').count(), 1);
      const snapshot = await sender.ariaSnapshot();
      assert.equal(snapshot.split(name).length - 1, 1, "sender is spoken only once");
      assert.doesNotMatch(snapshot, /img|graphics/);
    }
    assert.equal(await messages.nth(1).getByRole("button", { name: "Copy", exact: true }).locator("svg").count(), 1);
    for (const width of [1200, 360]) {
      await page.setViewportSize({ width, height: 800 });
      await frames(page);
      const geometry = await messages.evaluateAll(nodes => nodes.map(node => {
        const bounds = node.getBoundingClientRect();
        const header = node.querySelector(".msg-role").getBoundingClientRect();
        return { fits: [...node.querySelectorAll(".msg-sender, .msg-role svg, .copy-btn, .research-badge")].every(child => {
          const rect = child.getBoundingClientRect();
          return rect.left >= bounds.left && rect.right <= bounds.right
            && rect.top >= header.top && rect.bottom <= header.bottom;
        }), icons: [...node.querySelectorAll(".sender-icon")].map(icon => ({
          width: icon.getBoundingClientRect().width, height: icon.getBoundingClientRect().height,
        })) };
      }));
      for (const message of geometry) {
        assert.equal(message.fits, true, "sender, badge, and copy action remain inside the message");
        assert.deepEqual(message.icons, [{ width: 12, height: 12 }]);
      }
    }
  }],
  ["Chat has a quiet empty transcript and status actions beside icon send and stop controls", { global: true }, async (page) => {
    const log = panel(page).locator(".chat-log");
    assert.equal((await log.innerText()).trim(), "");
    assert.equal(await panel(page).getByText("What would you like to explore?", { exact: true }).count(), 0);
    assert.equal(await panel(page).getByText("Context: No notes", { exact: true }).count(), 0);
    assert.equal(await button(page, "Send").innerText(), "");
    assert.equal(await button(page, "Send").locator("svg").count(), 1);
    assert.equal(await composer(page).getByRole("button", { name: /^Model & index status/ }).count(), 1);
    const actions = composer(page).getByRole("combobox", { name: "ASK action" });
    await actions.selectOption("summary");
    assert.equal(await input(page).inputValue(), "Summarize the main ideas in the chosen context.");
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.length), 0, "a prompt shortcut only fills a draft");
    await modelStatus(page).click();
    await modelMenu(page).waitFor();
    const fits = await modelMenu(page).evaluate(node => {
      const r = node.getBoundingClientRect();
      return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight;
    });
    assert.equal(fits, true);
    await page.keyboard.press("Escape");
    await modelMenu(page).waitFor({ state: "hidden" });
    assert.equal(await modelStatus(page).evaluate(node => node === document.activeElement), true);
    await page.evaluate(() => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      window.__assistantFixture.helpContexts = [];
      window.__TAURI_INTERNALS__.invoke = (command, args) => {
        if (command === "help_get_page") {
          window.__assistantFixture.helpContexts.push(args.context);
          return Promise.resolve("# Help - Chat\nSynthetic message controls guidance.");
        }
        return invoke(command, args);
      };
    });
    await modelStatus(page).click();
    await modelMenu(page).waitFor();
    await page.keyboard.press("F1");
    await page.getByRole("dialog", { name: "Help - Chat", exact: true }).waitFor();
    await modelMenu(page).waitFor({ state: "hidden" });
    await page.waitForFunction(() => window.__assistantFixture.helpContexts.length === 1);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.helpContexts), ["chat"]);
    await page.getByRole("button", { name: "Close help" }).click();
    await input(page).fill("Keep the draft while opening status");
    await page.setViewportSize({ width: 360, height: 640 });
    await modelStatus(page).click();
    await modelMenu(page).waitFor();
    assert.equal(await modelMenu(page).evaluate(node => {
      const r = node.getBoundingClientRect();
      return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight;
    }), true, "status menu fits a phone viewport without clipping");
    await page.keyboard.press("Escape");
    await page.setViewportSize({ width: 1200, height: 900 });
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "Show how the stop icon works", true);
    assert.equal(await button(page, "Stop").innerText(), "");
    assert.equal(await button(page, "Stop").locator("svg rect").count(), 1);
    await button(page, "Stop").click();
    await page.waitForFunction(() => window.__assistantFixture.cancellations.length === 1);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.cancellations), [call.args.requestId]);
    await button(page, "Send").waitFor();
  }],
  ["Chat expands transient model thinking without saving or resending it", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "Explain the synthetic pattern", true);
    const screenshotDir = process.env.UI_TEST_SCREENSHOT_DIR;
    if (screenshotDir) await panel(page).screenshot({
      path: require("node:path").join(screenshotDir, "grafium-thinking-before.png"),
    });
    await page.evaluate(requestId => {
      window.__assistantFixture.emit("ai://chat_stream", {
        request_id: "unrelated", reasoning: "WRONG-THREAD", done: false,
      });
      window.__assistantFixture.emit("ai://chat_stream", {
        request_id: requestId, reasoning: "I will compare the supplied examples. <script>not executable</script>", done: false,
      });
    }, call.args.requestId);
    const thinking = panel(page).locator("details.model-reasoning");
    await thinking.locator("summary").getByText("Thinking…", { exact: true }).waitFor();
    assert.equal(await thinking.getAttribute("open"), null, "thinking starts collapsed");
    assert.equal(await thinking.locator("summary .shimmer").count(), 1);
    await thinking.locator("summary").click();
    await thinking.getByText(/I will compare the supplied examples/).waitFor();
    assert.equal(await thinking.locator("script").count(), 0, "model reasoning is plain text");
    assert.ok(!(await panel(page).innerText()).includes("WRONG-THREAD"));
    if (screenshotDir) await panel(page).screenshot({
      path: require("node:path").join(screenshotDir, "grafium-thinking-after.png"),
    });
    await page.evaluate(requestId => window.__assistantFixture.emit("ai://chat_stream", {
      request_id: requestId, delta: "The pattern repeats every three entries.", done: false,
    }), call.args.requestId);
    await thinking.locator("summary").getByText("Model thinking", { exact: true }).waitFor();
    assert.equal(await thinking.locator(".shimmer").count(), 0, "shimmer ends when answer starts");
    await finish(page, call.args.requestId, { delta: "", done: true });
    await button(page, "Send").waitFor();
    assert.ok(!(await page.evaluate(() => JSON.stringify(window.__assistantFixture.calls.filter(call => call.cmd === "save_chat_thread")))).includes("supplied examples"));
    const followup = await send(page, "What follows?", true);
    assert.ok(!JSON.stringify(followup.args).includes("supplied examples"), "thinking never enters history");
    await button(page, "Stop").click();
    await button(page, "Send").waitFor();
  }],
  ["Chat shows streamed answer text while the model is still generating", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "What is love?", true);
    const answer = panel(page).locator(".msg:not(.user) .msg-content").last();
    for (const [delta, visible] of [["Love", "Love"], [" is", "Love is"], [" patient.", "Love is patient."]]) {
      await page.evaluate(({ requestId, delta }) => window.__assistantFixture.emit("ai://chat_stream", {
        request_id: requestId, phase: "generating", delta, done: false,
      }), { requestId: call.args.requestId, delta });
      await page.waitForFunction(({ visible }) => [...document.querySelectorAll(
        ".assistant-conversation .msg:not(.user) .msg-content")].at(-1)?.innerText.trim() === visible, { visible });
      assert.equal(await button(page, "Stop").count(), 1, `"${visible}" is shown before generation finishes`);
      assert.equal(await answer.locator(".type-cursor").count(), 1, "a streaming answer shows its typing cursor");
    }
    await finish(page, call.args.requestId, { delta: "", done: true });
    await button(page, "Send").waitFor();
    assert.equal((await answer.innerText()).trim(), "Love is patient.");
    assert.equal(await answer.locator(".type-cursor").count(), 0);
  }],
  ["Chat stop also cancels edit planning without falling back to another request", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    await input(page).fill("Add that to my journal");
    await button(page, "Send").click();
    await page.waitForFunction(() => window.__assistantFixture.requests.length === 1);
    const call = await page.evaluate(() => window.__assistantFixture.requests[0]);
    assert.equal(call.cmd, "assistant_chat");
    assert.equal(call.args.mode, "answer");
    assert.deepEqual(call.args.context, { kind: "graph" });
    await button(page, "Stop").click();
    await panel(page).getByRole("alert").filter({ hasText: "Planning stopped" }).waitFor();
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.length), 1);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.cancellations), [call.args.requestId]);
    assert.equal(await input(page).inputValue(), "Add that to my journal");
  }],
  ["Chat streaming edit plans still require review and surface failures without another model call", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const request = "Add this to my journal";
    const call = await send(page, request, true);
    await finish(page, call.args.requestId, JSON.stringify({ actions: [{
      type: "append_to_journal", title: "Proposed journal note", content: "A synthetic draft",
      source: "text", tags: [], date: "2026-10-02",
    }] }));
    const proposal = panel(page).getByRole("group", { name: "Proposed changes to your notes" });
    await proposal.waitFor();
    assert.equal(await proposal.getByLabel("Text", { exact: true }).inputValue(), "A synthetic draft");
    assert.equal(await page.evaluate(() => window.__assistantFixture.writes.length), 0);
    await proposal.getByRole("button", { name: "Dismiss", exact: true }).click();
    assert.equal(await input(page).inputValue(), request);
    const failed = await send(page, request, true);
    await finish(page, failed.args.requestId, { error: "Synthetic planning failure", done: true });
    await panel(page).getByRole("alert").filter({ hasText: "Synthetic planning failure" }).waitFor();
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.length), 2);
    assert.equal(await proposal.count(), 0);
  }],
  ["Chat history docks to navigation and resizes independently of reading width", { global: true }, async (page) => {
    await page.setViewportSize({ width: 1600, height: 900 });
    const history = page.locator("#chat-switcher");
    const separator = page.getByRole("separator", { name: "Resize conversations", exact: true });
    const geometry = () => page.evaluate(() => {
      const bounds = selector => document.querySelector(selector).getBoundingClientRect().toJSON();
      return { main: bounds(".main-content"), history: bounds("#chat-switcher"), chat: bounds(".chat-view .assistant-conversation") };
    });
    await separator.waitFor();
    await frames(page);
    let wide = await geometry();
    assert.ok(Math.abs(wide.history.x - wide.main.x) <= 1, "history starts at the menu edge, without the reading gutter");
    assert.equal(Math.round(wide.history.width), 240);
    await input(page).fill("Keep this draft during layout changes.");
    await page.keyboard.press("Alt+w");
    await frames(page);
    const narrow = await geometry();
    assert.ok(Math.abs(narrow.history.x - wide.history.x) <= 1);
    assert.ok(narrow.history.width > wide.history.width + 100, "narrowing chat gives the left margin to history");
    assert.ok(narrow.chat.width < wide.chat.width);
    const divider = await separator.boundingBox();
    await page.mouse.move(divider.x + divider.width / 2, divider.y + divider.height / 2);
    await page.mouse.down();
    await page.mouse.move(divider.x + divider.width / 2 + 120, divider.y + divider.height / 2, { steps: 8 });
    await page.mouse.up();
    await frames(page);
    assert.ok(Math.abs((await geometry()).history.width - narrow.history.width - 120) <= 2);
    assert.equal(await input(page).inputValue(), "Keep this draft during layout changes.");
    await separator.focus();
    await separator.press("ArrowLeft");
    await frames(page);
    assert.equal(await separator.evaluate(node => node === document.activeElement), true);
    const resized = (await geometry()).history.width;
    assert.ok(Math.abs(resized - narrow.history.width - 100) <= 2);
    await leaveChat(page);
    await returnToChat(page);
    assert.ok(Math.abs((await geometry()).history.width - resized) <= 1);
    await page.reload({ waitUntil: "networkidle" });
    await returnToChat(page);
    await page.setViewportSize({ width: 1600, height: 900 });
    await frames(page);
    assert.ok(Math.abs((await geometry()).history.width - 340) <= 2, "width adjustment survives restart; fixture restores wide mode");
    await separator.dblclick();
    await frames(page);
    assert.equal(Math.round((await geometry()).history.width), 240);
    await page.setViewportSize({ width: 760, height: 680 });
    await frames(page);
    const toggle = page.getByRole("button", { name: "Chats", exact: true });
    await toggle.waitFor();
    assert.equal(await separator.count(), 0, "a narrow Chat area gets a drawer even in a desktop-width window");
    const before = (await geometry()).chat.width;
    await toggle.click();
    await history.waitFor({ state: "visible" });
    assert.ok(Math.abs((await geometry()).chat.width - before) <= 1, "drawer does not squeeze the active conversation");
    await page.keyboard.press("Escape");
    await history.waitFor({ state: "hidden" });
    assert.equal(await toggle.evaluate(node => node === document.activeElement), true);
    await page.setViewportSize({ width: 1600, height: 900 });
    await separator.waitFor();
    wide = await geometry();
    assert.equal(Math.round(wide.history.width), 240);
  }],
  ["Chat composer dropdowns use the standard background and a themed arrow without clipping", { global: true }, async (page) => {
    const result = await composer(page).evaluate((form) => {
      const probe = document.createElement("div");
      probe.style.background = "var(--bg-primary)";
      document.body.append(probe);
      const standard = getComputedStyle(probe).backgroundColor;
      probe.remove();
      const outer = form.getBoundingClientRect();
      return { standard, selects: [...form.querySelectorAll("select")].map((select) => {
        const style = getComputedStyle(select);
        const box = select.getBoundingClientRect();
        return {
          name: select.getAttribute("aria-label"), appearance: style.appearance || style.webkitAppearance,
          background: style.backgroundColor, arrow: style.backgroundImage, paddingRight: parseFloat(style.paddingRight),
          inside: box.top >= outer.top - 0.5 && box.bottom <= outer.bottom + 0.5,
          textFits: select.scrollHeight <= select.clientHeight + 1,
        };
      }) };
    });
    assert.equal(result.selects.length, 3);
    for (const select of result.selects) {
      assert.equal(select.appearance, "none", `${select.name} must not use grey native chrome`);
      assert.equal(select.background, result.standard, `${select.name} uses the standard background`);
      assert.match(select.arrow, /linear-gradient/, `${select.name} keeps a visible dropdown arrow`);
      assert.ok(select.paddingRight >= 24, `${select.name} leaves room for its arrow`);
      assert.equal(select.inside, true, `${select.name} stays inside the composer`);
      assert.equal(select.textFits, true, `${select.name} text is not clipped`);
    }
  }],
  ["Chat history clearly marks the open conversation and reacts to hover", { global: true }, async (page) => {
    await send(page, "First conversation");
    await page.locator("#chat-switcher .new-chat").click();
    await send(page, "Second conversation");
    await page.waitForFunction(() => document.querySelectorAll("#chat-switcher li:not(.empty)").length >= 2);
    await page.evaluate(() => {
      const root = document.documentElement.style;
      root.setProperty("--bg-primary", "#000000");
      root.setProperty("--bg-secondary", "#0b0f0b");
      root.setProperty("--bg-hover", "#142014");
      root.setProperty("--accent", "#00e060");
    });
    await page.mouse.move(0, 0);
    await page.waitForTimeout(200);
    const current = page.locator("#chat-switcher li.current");
    assert.equal(await current.count(), 1);
    assert.equal(await current.locator('.pick[aria-current="true"]').count(), 1);
    assert.equal(await page.locator('#chat-switcher .pick[aria-current="true"]').count(), 1);
    const style = await page.evaluate(() => {
      const channel = (value) => { value /= 255; return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4; };
      // Chromium serializes color-mix() results as color(srgb r g b) with 0-1 channels.
      const luminance = (color) => {
        const unit = color.startsWith("color(");
        const [r, g, b] = color.replace(/^color\(srgb/, "").match(/\d*\.?\d+(e-?\d+)?/g).slice(0, 3)
          .map((value) => Number(value) * (unit ? 255 : 1));
        return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
      };
      const switcher = document.querySelector("#chat-switcher");
      const row = switcher.querySelector("li.current");
      const other = switcher.querySelector("li:not(.current):not(.empty)");
      const [a, b] = [luminance(getComputedStyle(row).backgroundColor), luminance(getComputedStyle(switcher).backgroundColor)];
      return {
        contrast: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05), shadow: getComputedStyle(row).boxShadow,
        weight: Number(getComputedStyle(row.querySelector(".pick")).fontWeight), other: getComputedStyle(other).backgroundColor,
      };
    });
    assert.ok(style.contrast >= 1.3, `current row tint is visible on a black theme (${style.contrast.toFixed(2)})`);
    assert.match(style.shadow, /inset/, "the open conversation has an accent bar");
    assert.ok(style.weight >= 600);
    const other = page.locator("#chat-switcher li:not(.current):not(.empty)").first();
    await other.hover();
    await page.waitForTimeout(200);
    assert.notEqual(await other.evaluate((row) => getComputedStyle(row).backgroundColor), style.other, "rows react to hover");
  }],
  ["Global Chat defaults to Graph and Answer without automatic web from research wording", { global: true }, async (page) => {
    await focused(page);
    assert.equal(await context(page).inputValue(), "graph");
    assert.equal((await context(page).locator("option:checked").innerText()).trim(), "Graph");
    assert.equal(await context(page).locator("option", { hasText: "My graph" }).count(), 0);
    assert.equal(await mode(page).inputValue(), "answer");
    assert.equal(await composer(page).getByRole("combobox").count(), 3, "notes, mode and actions share the composer");
    assert.equal(await panel(page).getByRole("combobox", { name: "ASK action" }).count(), 1);
    assert.equal(await panel(page).getByRole("checkbox", { name: /Internet|Research/ }).count(), 0);
    assert.equal(await button(page, "Send").isDisabled(), true);
    let call = await send(page, "Research and verify this claim; search the internet for test results");
    assert.equal(call.cmd, "assistant_chat");
    assert.deepEqual(call.args.context, { kind: "graph" });
    assert.equal(call.args.mode, "answer", "wording must not enable web behind the user's back");
    assert.deepEqual(call.args.history, []);
    assert.equal(await panel(page).locator(".web-source-chip").count(), 0);
    await context(page).selectOption("none");
    call = await send(page, "Continue without any note context");
    assert.deepEqual(call.args.context, { kind: "none" });
    assert.deepEqual(call.args.history, [], "No notes removes all note-backed turns");
    await context(page).selectOption("graph");
    call = await send(page, "Use my graph for this comparison");
    assert.deepEqual(call.args.context, { kind: "graph" });
    assert.equal(call.args.history.length, 4);
    await page.reload({ waitUntil: "networkidle" });
    await returnToChat(page);
    assert.equal(await context(page).inputValue(), "graph");
    assert.equal(await mode(page).inputValue(), "answer");
    call = await send(page, "A fresh graph session");
    assert.deepEqual(call.args.history, []);
  }],
  ["Chat cycles notes context and answer mode from the keyboard while typing", { global: true }, async (page) => {
    await focused(page);
    await input(page).fill("Keep this draft");
    const contexts = await context(page).locator("option:not([disabled])")
      .evaluateAll((options) => options.map(({ value }) => value));
    const start = contexts.indexOf("graph");
    assert.ok(start >= 0 && contexts.length >= 2, JSON.stringify(contexts));
    assert.equal(await context(page).inputValue(), "graph");
    for (let step = 1; step <= contexts.length; step++) {
      await page.keyboard.press("Alt+n");
      assert.equal(await context(page).inputValue(), contexts[(start + step) % contexts.length]);
    }
    await page.keyboard.press("Alt+Shift+n");
    assert.equal(await context(page).inputValue(), contexts[(start - 1 + contexts.length) % contexts.length]);
    await page.keyboard.press("Alt+n");
    assert.equal(await context(page).inputValue(), "graph");
    for (const expected of ["web", "deep", "answer", "web"]) {
      await page.keyboard.press("Alt+a");
      assert.equal(await mode(page).inputValue(), expected);
    }
    for (const expected of ["answer", "deep"]) {
      await page.keyboard.press("Alt+Shift+a");
      assert.equal(await mode(page).inputValue(), expected);
    }
    await focused(page);
    assert.equal(await input(page).inputValue(), "Keep this draft", "shortcuts never type into the draft");
    assert.match(await context(page).getAttribute("title"), /\(Alt-N next, Alt-Shift-N previous\)$/);
    assert.match(await mode(page).getAttribute("title"), /\(Alt-A next, Alt-Shift-A previous\)$/);
    assert.equal(await context(page).getAttribute("aria-keyshortcuts"), "Alt+n Alt+Shift+n");
    const call = await send(page, "Which context and mode did the keyboard choose?");
    assert.deepEqual(call.args.context, { kind: "graph" });
    assert.equal(call.args.mode, "deep");
    const filter = await leaveChat(page);
    await page.keyboard.press("Alt+n");
    await page.keyboard.press("Alt+a");
    assert.equal(await filter.inputValue(), "Focus stays outside Chat");
    await returnToChat(page);
    assert.equal(await context(page).inputValue(), "graph", "Chat shortcuts do nothing on other screens");
    assert.equal(await mode(page).inputValue(), "deep");
  }],
  ["Spark API endpoint offers all three Grafium modes without vendor tools or exposed keys", { global: true }, async (page) => {
    await modelStatus(page).click();
    await modelMenu(page).getByText(/Model server \/ API endpoint/).waitFor();
    await modelMenu(page).locator(".runtime-details summary").click();
    assert.ok((await modelMenu(page).innerText()).includes("spark.lan:8000"));
    assert.equal(await panel(page).getByRole("button", { name: /Cloud service/ }).count(), 0);
    assert.deepEqual(await mode(page).locator("option").evaluateAll((options) =>
      options.map(({ value, disabled }) => ({ value, disabled }))), [
      { value: "answer", disabled: false }, { value: "web", disabled: false }, { value: "deep", disabled: false },
    ]);
    await panel(page).getByText("Model & web privacy", { exact: true }).click();
    await panel(page).getByText(/Grafium contacts search engines and websites/).waitFor();
    await page.keyboard.press("Escape");
    await modelMenu(page).waitFor({ state: "hidden" });
    for (const selected of ["answer", "web", "deep"]) {
      await mode(page).selectOption(selected);
      await mode(page).focus();
      await frames(page);
      assert.equal(await mode(page).evaluate((node) => node === document.activeElement), true,
        "changing a controller must not steal keyboard focus");
      const call = await send(page, `A synthetic ${selected} question`);
      assert.equal(call.cmd, "assistant_chat", "Grafium orchestration is provider-independent");
      assert.equal(call.args.mode, selected);
      assert.deepEqual(call.args.context, { kind: "graph" });
      assert.equal(Object.hasOwn(call.args, "tools"), false);
      assert.equal(Object.hasOwn(call.args, "webMode"), false);
      assert.equal(JSON.stringify(call.args).includes("DO_NOT_RENDER"), false);
    }
    assert.equal((await page.locator("body").innerHTML()).includes("DO_NOT_RENDER"), false, "API keys are never rendered, including attributes");
    assert.equal(await panel(page).locator(".web-source-chip").count(), 2);
  }],
  ["Chat bordered composer grows shrinks and supports Enter Shift Enter and keyboard controls", { global: true }, async (page) => {
    const initial = await metrics(page);
    await input(page).fill(Array.from({ length: 9 }, (_, i) => `Draft line ${i + 1}`).join("\n"));
    await frames(page);
    const expanded = await metrics(page);
    assert.ok(expanded.height > initial.height + 60, "multiline drafts grow upward");
    assert.ok(Math.abs(expanded.bottom - initial.bottom) <= 1, "composer stays anchored at the bottom");
    assert.ok(expanded.height <= expanded.limit + 1);
    await input(page).fill("");
    await frames(page);
    assert.ok((await metrics(page)).height <= initial.height + 1, "deleting a draft shrinks the composer");
    await input(page).fill("First line");
    await input(page).press("Shift+Enter");
    await page.keyboard.type("Second line");
    assert.equal(await input(page).inputValue(), "First line\nSecond line");
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.length), 0);
    await input(page).press("Enter");
    await page.waitForFunction(() => window.__assistantFixture.requests.length === 1);
    await button(page, "Send").waitFor();
    await focused(page);
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests[0].args.question), "First line\nSecond line");
    assert.equal(await input(page).inputValue(), "");
    await frames(page);
    assert.ok((await metrics(page)).height <= initial.height + 1, "sending resets the composer height");
    await input(page).fill("Keyboard-accessible controls");
    await input(page).press("Tab");
    assert.equal(await context(page).evaluate((node) => node === document.activeElement), true);
    await context(page).press("Tab");
    assert.equal(await mode(page).evaluate((node) => node === document.activeElement), true);
    await mode(page).press("Tab");
    const actions = composer(page).getByRole("combobox", { name: "ASK action" });
    assert.equal(await actions.evaluate((node) => node === document.activeElement), true);
    await actions.press("Tab");
    assert.equal(await modelStatus(page).evaluate((node) => node === document.activeElement), true);
    await modelStatus(page).press("Tab");
    assert.equal(await button(page, "Send").evaluate((node) => node === document.activeElement), true);
  }],
  ["Chat caps the whole composer at half the pane across themes sizes and soft wrapping", { global: true }, async (page) => {
    if (await page.locator(".sidebar:not(.collapsed)").isVisible()) {
      await page.locator(".sidebar button").first().focus();
      await page.keyboard.press("Control+b");
      await page.locator(".sidebar.collapsed").waitFor();
      assert.equal(await page.locator(".sidebar").isVisible(), true, "collapsed navigation retains its rail");
    }
    for (const [width, height, theme] of [[1200, 900, "github-dark"], [420, 620, "github"], [760, 480, "github-dark"]]) {
      await page.setViewportSize({ width, height });
      await page.evaluate(async (id) => {
        const { applyTheme, getThemeById } = await import("/src/lib/themes.ts");
        applyTheme(getThemeById(id).colors);
      }, theme);
      await input(page).fill(Array.from({ length: 100 }, (_, i) => `Line ${i + 1}: a long draft that wraps as the pane narrows.`).join("\n"));
      await frames(page);
      let size = await metrics(page);
      assert.ok(size.height <= size.limit + 1, `${width}x${height}: whole composer is capped at half the pane: ${JSON.stringify(size)}`);
      assert.ok(size.height >= size.limit - 2, "a long draft reaches the half-pane cap");
      assert.equal(size.overflow, "auto");
      assert.ok(size.scrollHeight > size.inputHeight);
      assert.ok(size.transcriptHeight > 60, "transcript remains visible");
      assert.equal(size.contained, true);
      assert.equal(size.unobscured, true, `${width}x${height}: controls remain reachable: ${JSON.stringify(size.obscured)}`);
      const draft = await input(page).inputValue();
      await page.setViewportSize({ width: Math.max(320, width - 160), height: height - 100 });
      await frames(page);
      const resized = await metrics(page);
      assert.ok(resized.height <= resized.limit + 1,
        `resizing recalculates the cap without typing at ${width - 160}x${height - 100}: ${JSON.stringify(resized)}`);
      assert.ok(resized.height >= resized.limit - 2);
      assert.equal(resized.contained && resized.unobscured, true,
        `resized ${Math.max(320, width - 160)}x${height - 100}: ${JSON.stringify(resized)}`);
      assert.equal(await input(page).inputValue(), draft, "resizing never changes draft text");
      await page.setViewportSize({ width, height });
      await input(page).fill("A long wrapping line. ".repeat(200));
      await frames(page);
      size = await metrics(page);
      assert.ok(size.height <= size.limit + 1, "soft wrapping respects the same cap");
      await input(page).fill("Short again");
      await frames(page);
      assert.ok((await metrics(page)).height < size.height);
      const colors = await input(page).evaluate((node) => {
        const style = getComputedStyle(node);
        return { foreground: style.color, background: getComputedStyle(node.closest("form")).backgroundColor };
      });
      assert.notEqual(colors.foreground, colors.background, "composer remains readable in light and dark themes");
    }
  }],
  ["Chat completed answers remain selectable and copy Markdown with graph and web sources", { global: true }, async (page) => {
    await context(page).selectOption("graph");
    await mode(page).selectOption("web");
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "Give a copyable answer", true);
    await finish(page, call.args.requestId, "**Cobalt dial** activates the lantern.");
    const answer = panel(page).locator(".msg:not(.user)").first();
    await answer.getByRole("button", { name: "Copy", exact: true }).click();
    const copied = await page.evaluate(() => window.__selectionState.clipboard.at(-1));
    assert.ok(copied.startsWith("**Cobalt dial** activates the lantern."));
    assert.match(copied, /\*\*Sources\*\*/);
    assert.match(copied, /Synthetic source/);
    assert.match(copied, /https:\/\/example.org\/evidence/);
    const next = await send(page, "Continue while I select the earlier answer", true);
    await answer.locator(".msg-content").evaluate((node) => {
      const range = document.createRange();
      range.selectNodeContents(node);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      document.dispatchEvent(new Event("selectionchange"));
    });
    const selected = await page.evaluate(() => window.getSelection().toString());
    assert.equal(selected, "Cobalt dial activates the lantern.");
    await page.evaluate((id) => window.__assistantFixture.emit("ai://chat_stream", {
      request_id: id, delta: "A later streaming answer.", done: false,
    }), next.args.requestId);
    await frames(page);
    assert.equal(await page.evaluate(() => window.getSelection().toString()), selected,
      "streaming another answer must not replace the selected completed response");
    await finish(page, next.args.requestId, "");
  }],
  ["Chat completed conversation draft height and follow-up history survive navigation", { global: true }, async (page) => {
    await send(page, "Remember this conversation");
    const draft = "Unsent draft\nSecond line\nThird line";
    await input(page).fill(draft);
    await frames(page);
    const draftHeight = (await metrics(page)).height;
    await leaveChat(page);
    await returnToChat(page);
    assert.equal(await input(page).inputValue(), draft);
    assert.ok(Math.abs((await metrics(page)).height - draftHeight) <= 1);
    assert.equal(await panel(page).locator(".msg").count(), 2);
    const next = await send(page, "Follow up after navigating");
    assert.deepEqual(next.args.history, [
      { role: "user", content: "Remember this conversation" },
      { role: "assistant", content: "Synthetic scoped answer." },
    ]);
  }],
  ["Chat background errors New conversation and Stop after returning preserve lifecycle safety", { global: true }, async (page) => {
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "Report errors even while away", true);
    const filter = await leaveChat(page);
    await finish(page, call.args.requestId, { error: "Synthetic provider failure", done: true });
    assert.equal(await filter.evaluate((node) => node === document.activeElement), true);
    await returnToChat(page);
    await panel(page).getByRole("alert").filter({ hasText: "Synthetic provider failure" }).waitFor();
    await button(page, "New conversation").click();
    assert.equal(await panel(page).locator(".msg").count(), 0);
    assert.equal(await panel(page).getByRole("alert").count(), 0);
    const next = await send(page, "Stop after returning", true);
    await leaveChat(page);
    await returnToChat(page);
    assert.equal(await context(page).isDisabled(), true);
    assert.equal(await mode(page).isDisabled(), true);
    assert.equal(await input(page).isDisabled(), true);
    assert.equal(await button(page, "Stop").count(), 1);
    await button(page, "Stop").click();
    await page.waitForFunction(() => window.__assistantFixture.cancellations.length === 1
      && window.__assistantFixture.listenerCount() === 0);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.cancellations), [next.args.requestId]);
    await focused(page);
    assert.equal(await input(page).isEnabled(), true);
  }],
  ["Chat provider refresh retains drafts and index diagnostics remain actionable", { global: true }, async (page) => {
    const draft = "Keep my draft when connection changes";
    await input(page).fill(draft);
    const checks = await page.evaluate(() => window.__assistantFixture.healthChecks);
    await leaveChat(page);
    await page.evaluate(() => { window.__assistantFixture.connected = false; });
    await returnToChat(page);
    await panel(page).getByText(/Connect a model to send questions/).waitFor();
    assert.ok(await page.evaluate(() => window.__assistantFixture.healthChecks) > checks);
    assert.equal(await input(page).inputValue(), draft);
    assert.equal(await button(page, "Send").isDisabled(), true);
    await page.evaluate(() => {
      window.__assistantFixture.connected = true;
      window.__assistantFixture.config.cloud.llm_model = "Refreshed Spark model";
      window.dispatchEvent(new Event("ai-configuration-changed"));
    });
    await modelStatus(page).click();
    await modelMenu(page).locator(".runtime-details summary").click();
    await modelMenu(page).getByText(/Refreshed Spark model/).waitFor();
    assert.equal(await input(page).inputValue(), draft);
    assert.equal(await button(page, "Send").isEnabled(), true);
    await panel(page).getByText("Note search: not set up", { exact: true }).waitFor();
    assert.equal(await button(page, "Index now").isDisabled(), true);
    await page.evaluate(() => {
      window.__assistantFixture.index.embedder_ready = true;
      window.__assistantFixture.index.accelerator = { gpu_supported: true, on_gpu: false };
      window.__assistantFixture.emit("ai-index-updated", {});
    });
    await button(page, "Try faster mode").waitFor();
    await button(page, "Index now").click();
    await panel(page).getByText("Indexed 2 pages; 0 failed.", { exact: true }).waitFor();
    await panel(page).getByText(/12 indexed chunks/).waitFor();
    await button(page, "Try faster mode").click();
    await page.waitForFunction(() => window.__assistantFixture.gpuRetries === 1);
    assert.equal(await page.evaluate(() => window.__assistantFixture.config.cloud.llm_model), "Refreshed Spark model",
      "GPU retry must not switch the configured model");
    await page.evaluate(() => {
      window.__assistantFixture.indexFailure = true;
      window.__assistantFixture.emit("ai-index-updated", {});
    });
    await modelMenu(page).getByRole("alert").filter({ hasText: "Couldn't check the model" }).waitFor();
    await modelMenu(page).getByText("Could not read index status: Error: Synthetic index status failure", { exact: true }).waitFor();
    await page.evaluate(() => { window.__assistantFixture.indexFailure = false; });
    await button(page, "Retry status").click();
    await button(page, "Retry status").waitFor({ state: "hidden" });
    assert.equal(await input(page).inputValue(), draft);
  }],
  ["Chat automatic model recovery stays concise and remembers slower-mode controls", { global: true }, async (page) => {
    await input(page).fill("My draft survives model recovery");
    await page.evaluate(() => {
      window.__assistantFixture.index.runtime_recovery = [
        { key: "synthetic-chat-key", label: "chat: very-long-synthetic-model-name.gguf",
          reason: "Synthetic GPU worker timeout with long technical diagnostic.", state: "retry_pending" },
      ];
      window.__assistantFixture.index.runtime_warnings = [
        "Native worker hard RAM containment unavailable: cgroup is not delegated to this user",
      ];
      window.__assistantFixture.emit("ai-index-updated", {});
    });
    await modelStatus(page).click();
    await modelMenu(page).getByText("Faster mode will be tried once on your next request.", { exact: true }).waitFor();
    assert.equal(await panel(page).locator(".model-notice").count(), 0);
    assert.equal(await page.evaluate(() => window.__assistantFixture.gpuRetries), 0,
      "polling never authorizes or performs GPU work");
    assert.equal(await modelMenu(page).getByText(/Synthetic GPU worker timeout/).isVisible(), false);
    assert.equal(await modelMenu(page).getByText(/cgroup is not delegated/).isVisible(), false);
    await modelMenu(page).getByText("Memory protection is limited on this computer.", { exact: true }).waitFor();
    await button(page, "Chat: Keep slower mode").click();
    await modelMenu(page).getByText("Slower mode selected. Faster mode will not retry on its own.", { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => window.__assistantFixture.index.runtime_recovery[0].state), "cpu_only");
    await button(page, "Chat: Try faster mode").click();
    await modelMenu(page).getByText("Faster mode will be tried once on your next request.", { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => window.__assistantFixture.gpuRetries), 1);
    assert.equal(await input(page).inputValue(), "My draft survives model recovery");
    await page.evaluate(() => {
      window.__assistantFixture.index.runtime_recovery[0].state = "retrying";
      window.__assistantFixture.emit("ai-index-updated", {});
    });
    await modelMenu(page).getByText("Trying faster mode. No action needed.", { exact: true }).waitFor();
    assert.equal(await button(page, "Chat: Try faster mode").count(), 0);
    assert.equal(await modelMenu(page).getByText(/approval required/i).count(), 0);
    await page.evaluate(() => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      window.__assistantFixture.helpContexts = [];
      window.__TAURI_INTERNALS__.invoke = (command, args) => {
        if (command === "help_get_page") {
          window.__assistantFixture.helpContexts.push(args.context);
          return Promise.resolve("# Automatic model recovery\nNo approval is needed.");
        }
        return invoke(command, args);
      };
    });
    await modelMenu(page).locator('section[aria-label="Model recovery"] summary').focus();
    await page.keyboard.press("F1");
    await page.getByRole("dialog", { name: "AI Setup And Privacy", exact: true }).waitFor();
    await modelMenu(page).waitFor({ state: "hidden" });
    await page.waitForFunction(() => window.__assistantFixture.helpContexts.length === 1);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.helpContexts), ["ai"]);
  }],
  ["Chat Change model opens the AI settings section directly and keeps the draft", { global: true }, async (page) => {
    await input(page).fill("Keep this while I choose another model");
    await modelStatus(page).click();
    await button(page, "Change model").click();
    const section = page.locator(".settings-section").filter({
      has: page.locator("summary").filter({ hasText: "AI / Knowledge Engine (optional)" }),
    });
    await section.waitFor();
    assert.equal(await section.evaluate(node => node.open), true);
    assert.equal(await section.locator("summary").first().evaluate(node => node === document.activeElement), true);
    const summary = await section.locator("summary").first().boundingBox();
    assert.ok(summary.y >= 0 && summary.y < await page.evaluate(() => innerHeight));
    await returnToChat(page);
    assert.equal(await input(page).inputValue(), "Keep this while I choose another model");
  }],
  ["Chat graph changes cancel old work and isolate all previous context", { global: true }, async (page) => {
    await context(page).selectOption("graph");
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const call = await send(page, "This context belongs only to the old graph", true);
    await page.locator(".graph-selector").click();
    await page.getByRole("menuitem", { name: "Other test graph", exact: true }).click();
    await page.waitForFunction(() => window.__assistantFixture.cancellations.length === 1
      && window.__assistantFixture.listenerCount() === 0);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.cancellations), [call.args.requestId]);
    await returnToChat(page);
    assert.equal(await panel(page).locator(".msg").count(), 0);
    assert.equal(await input(page).inputValue(), "");
    assert.equal(await context(page).inputValue(), "graph");
    await page.evaluate(() => { window.__assistantFixture.hold = false; });
    const next = await send(page, "A new graph conversation");
    assert.deepEqual(next.args.history, []);
    assert.equal(next.args.graphPath, "/synthetic/assistant-other");
  }],
];

for (const selected of ["answer", "web", "deep"]) cases.push([
  `Chat ${selected} run finishes while hidden without focus theft duplicate requests or lost sources`,
  { global: true }, async (page) => {
    await context(page).selectOption("graph");
    await mode(page).selectOption(selected);
    await page.evaluate(() => { window.__assistantFixture.hold = true; });
    const question = `Continue ${selected} in the background`;
    const call = await send(page, question, true);
    let filter = await leaveChat(page);
    await page.evaluate((requestId) => {
      window.__assistantFixture.emit("ai://chat_stream", { request_id: requestId, phase: "thinking", delta: "Background ", done: false });
    }, call.args.requestId);
    await frames(page);
    assert.equal(await filter.evaluate((node) => node === document.activeElement), true);
    await returnToChat(page);
    await button(page, "Stop").waitFor();
    assert.equal(await panel(page).locator(".msg").last().locator(".msg-content").innerText(), "Background ");
    assert.equal(await page.evaluate(() => window.__assistantFixture.requests.length), 1);
    assert.equal(await input(page).isDisabled(), true, "returning cannot submit a second concurrent request");
    assert.equal(await context(page).isDisabled(), true);
    assert.equal(await mode(page).isDisabled(), true);
    filter = await leaveChat(page);
    await finish(page, call.args.requestId, `${selected} answer.`);
    assert.equal(await filter.evaluate((node) => node === document.activeElement), true);
    assert.deepEqual(await page.evaluate(() => window.__assistantFixture.cancellations), []);
    await returnToChat(page);
    await button(page, "Send").waitFor();
    assert.equal(await panel(page).locator(".msg").last().locator(".msg-content").innerText(), `Background ${selected} answer.`);
    assert.equal(await panel(page).locator(".source-title").filter({ hasText: "Synthetic source" }).count(), 1);
    assert.equal(await panel(page).locator(".web-source-chip").count(), selected === "answer" ? 0 : 1);
    assert.equal(await panel(page).locator(".chat-log").evaluate((node) =>
      Math.abs(node.scrollHeight - node.clientHeight - node.scrollTop) <= 2), true);
    await page.evaluate(() => { window.__assistantFixture.hold = false; });
    const followup = await send(page, `Follow up on ${selected}`);
    assert.deepEqual(followup.args.history, [
      { role: "user", content: question }, { role: "assistant", content: `Background ${selected} answer.` },
    ]);
  },
]);

if (require.main === module) runCases(cases).catch((error) => { console.error(error); process.exitCode = 1; });
