#!/usr/bin/env node
// Browser checks of the layout work (ADR-0036 stage 6) in mock mode (no network): the results
// panel is resized by dragging its bar or from the keyboard, hidden and shown, and both are
// remembered; the graph opens again where it was zoomed and moved to; a trace or a check of its facts goes on when its page is left, listed at the
// bottom of every page with a Stop, and opened from there without running again; at most
// three run at once; the shortcut sheet opens from the top bar and by Ctrl+/, keeps the focus
// and gives it back; F and R act in the graph only; and with the system's "reduce motion" on
// nothing sweeps, fades or glides. `&delay=<ms>` in the address makes the recorded answers take
// that long. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser, showView } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4182);
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const trace = (hops = 6) => `#/trace?txid=${TXID}&vout=1&dir=forward&hops=${hops}&run=1`;

async function waitForServer() {
  for (let i = 0; i < 100; i++) {
    // A server left on the port (another run's) would answer for this one: stop instead.
    if (server.exitCode !== null) throw new Error(`vite preview could not start on port ${PORT} (is it taken?)`);
    try {
      if ((await fetch(BASE)).ok) return;
    } catch {
      // not up yet
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("vite preview did not start");
}

// Node runs vite itself (not through npx and a shell), so killing it stops the server and frees the port.
const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"], {
  cwd: root,
  stdio: "ignore",
});
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const near = (a, b, by = 2) => Math.abs(a - b) <= by;
try {
  await waitForServer();
  const browser = await launchBrowser({ parked: true });
  const real = await launchBrowser();
  const errors = [];
  const watch = (page) => {
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => {
      if (m.type() === "error") errors.push(m.text());
    });
    return page;
  };
  const page = watch(await browser.newPage({ viewport: { width: 1440, height: 900 } }));
  // These checks are about the graph: open traces on it, as a returning user who chose it would (ADR-0041).
  await page.addInitScript(() => {
    // The graph is an Advanced view (ADR-0041 point 10).
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  const width = async (selector) => Math.round((await page.locator(selector).boundingBox())?.width ?? -1);
  const stored = () => page.evaluate(() => JSON.parse(localStorage.getItem("chaintrail-layout") ?? "null"));
  const nav = (name) => page.getByRole("navigation", { name: "Main" }).getByRole("link", { name, exact: true });
  const hash = (h) => page.evaluate((to) => void (window.location.hash = to), h);
  const graph = () =>
    page.evaluate(() => {
      const cy = window.__chaintrailCy;
      // The point at the canvas's middle, in screen pixels at this zoom: the line above the
      // graph may come or go and change the canvas's height (ADR-0082), the place shown stays.
      const z = cy.zoom();
      const x = cy.width() / 2 - cy.pan().x;
      const y = cy.height() / 2 - cy.pan().y;
      return { zoom: z, x, y, moving: cy.animated() || cy.nodes().some((n) => n.animated()), width: cy.width() };
    });
  const moved = (a, b) => !near(a.zoom * 1000, b.zoom * 1000, 1) || !near(a.x, b.x, 1) || !near(a.y, b.y, 1);
  const settled = async () => {
    for (let i = 0; i < 40 && (await graph()).moving; i++) await page.waitForTimeout(50);
  };
  // The opening view is worked out once the graph's chunk has loaded and the canvas has its size
  // (ADR-0067: again on a resize until the view is moved): wait until the view stays put.
  const steady = async () => {
    let last = await graph();
    for (let same = 0, i = 0; same < 5 && i < 60; i++) {
      await page.waitForTimeout(100);
      const now = await graph();
      same = now.moving || moved(last, now) ? 0 : same + 1;
      last = now;
    }
  };

  // ---- The results panel: its width, hidden or shown, the share of its details ----------------
  await page.goto(`${BASE}/?mock=1&debug=1${trace()}`);
  await page.waitForSelector(".summary-amount", { timeout: 15000 });
  // The graph is a chunk of its own, loaded when the board first shows: it can come after the summary.
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  await steady();

  // ---- The graph's zoom and pan are kept with the trace (Back, Forward, the page opened again) ----
  const opening = await graph();
  await page.evaluate(() => {
    const cy = window.__chaintrailCy;
    cy.viewport({ zoom: cy.zoom() * 1.6, pan: { x: cy.pan().x - 140, y: cy.pan().y + 60 } });
  });
  const looked = await graph();
  await page.waitForTimeout(800);
  await page.reload();
  await page.waitForSelector(".summary-amount", { timeout: 15000 });
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  await settled();
  const back = await graph();
  check(moved(opening, looked) && !moved(looked, back), "the graph opens again where it was zoomed and moved to, not at its opening view");
  await page.locator(".canvas").focus();
  await page.keyboard.press("f");
  await settled();
  await page.waitForTimeout(800);
  const whole = await graph();
  await page.reload();
  await page.waitForSelector(".summary-amount", { timeout: 15000 });
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  await settled();
  check(!moved(whole, await graph()), "and a view the app made (F: the whole graph) is kept too");

  const bar = page.getByRole("separator", { name: "Width of the results panel" });
  check((await width("aside.side")) === 400, "the results panel opens at its default width");
  check((await bar.getAttribute("aria-valuenow")) === "400" && (await bar.getAttribute("aria-controls")) === (await page.getAttribute("aside.side", "id")), "its bar says the width and what it sizes");
  check((await stored()) === null, "nothing is stored before a choice is made");

  const b = await bar.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + 200);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 - 150, b.y + 210, { steps: 5 });
  check(near(await width("aside.side"), 550), "dragging the bar resizes the panel as it moves");
  await page.mouse.up();
  check(near(await width("aside.side"), 550) && near((await stored())?.side, 550), "and the width is kept when it is let go");
  const canvasNow = await width(".canvas");
  check(near((await graph()).width, canvasNow), "the graph is redrawn for its new width");

  await bar.focus();
  const before = await width("aside.side");
  await page.keyboard.press("ArrowLeft");
  check((await width("aside.side")) === before + 24, "from the keyboard, the left arrow widens the panel a step");
  await page.keyboard.press("ArrowRight");
  check((await width("aside.side")) === before, "and the right arrow narrows it");
  await page.keyboard.press("End");
  check((await width("aside.side")) === 760, "End gives the widest");
  await page.keyboard.press("Home");
  check((await width("aside.side")) === 300, "Home the narrowest");
  await page.reload();
  await page.waitForSelector(".summary-amount", { timeout: 15000 });
  check((await width("aside.side")) === 300, "the width is remembered after the page is opened again");
  await bar.focus();
  await page.keyboard.press("Enter");
  check((await width("aside.side")) === 400 && (await stored())?.side === null, "Enter on the bar goes back to the default width");

  // A window too narrow for a wide panel keeps the graph its room, without forgetting the width.
  await bar.focus();
  await page.keyboard.press("End");
  await page.setViewportSize({ width: 1000, height: 900 });
  check((await width(".canvas-wrap")) >= 320 && (await width("aside.side")) < 760, "in a narrower window the panel gives way before the graph gets too small");
  check(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), "and the page is never wider than its window");
  await page.setViewportSize({ width: 1440, height: 900 });
  // The panel follows the window on its next frame.
  await page.waitForFunction(() => document.querySelector("aside.side")?.getBoundingClientRect().width === 760, null, { timeout: 2000 }).catch(() => {});
  check((await width("aside.side")) === 760, "the chosen width is back when there is room again");
  await page.keyboard.press("Enter");

  // At the Advanced level the details stand in place of the list, never under or over a slit of
  // it: one part of the panel scrolls, and "Back to results" gives the list back.
  const side = page.locator("aside.side");
  const scrollers = () =>
    page.evaluate(() =>
      [...document.querySelectorAll("aside.side, aside.side *")]
        .filter((e) => /auto|scroll/.test(getComputedStyle(e).overflowY) && e.checkVisibility() && e.scrollHeight > e.clientHeight + 1)
        .map((e) => e.className || e.tagName),
    );
  check((await side.locator(".details").count()) === 0 && (await side.locator(".side-scroll").isVisible()), "at Advanced a trace opens on the list of results");
  await page.locator("li[data-lead]").first().click();
  await side.locator(".details").waitFor();
  check(!(await side.locator(".side-scroll").isVisible()), "a lead chosen there opens its details in place of the list");
  // The heading takes the focus once the panel is drawn: a moment after it can be seen.
  const headed = page.waitForFunction(() => document.activeElement?.matches(".details h2"), null, { timeout: 5000 });
  check(await headed.then(() => true, () => false), "the focus goes to the details' heading");
  await page.evaluate(() => document.querySelectorAll("aside.side .details details").forEach((d) => (d.open = true)));
  const parts = await scrollers();
  check(parts.length === 1, `with everything in the details open, one part of the panel scrolls (${parts.join(", ")})`);
  await side.getByRole("button", { name: "Back to results" }).click();
  check((await side.locator(".details").count()) === 0 && (await side.locator(".side-scroll").isVisible()), "Back to results shows the list again");
  check(await page.evaluate(() => document.activeElement?.matches('li[data-lead][aria-selected="true"]')), "with the focus on the lead it came from");
  await page.keyboard.press("ArrowDown");
  check(
    (await side.locator(".details").count()) === 0 && (await page.evaluate(() => document.activeElement?.matches('li[data-lead][aria-selected="true"]'))),
    "the arrow keys move through the leads without leaving the list",
  );

  // The bar under the details of what is selected: at the Standard level, where they share the panel.
  await page.locator(".level-switch").click();
  const under = page.getByRole("separator", { name: "How much of the results panel the details take" });
  check(!(await under.isVisible()), "with no details open there is no bar");
  await page.locator("li[data-lead]").first().click();
  await page.waitForSelector(".side-details .details");
  check(await under.isVisible(), "the details of what is selected have a bar under them");
  // A lead chosen in the list leaves the list in sight (it is where the person is working); an end
  // chosen on the graph opens its details at the panel's full height, the list folded away, and the
  // control brings the list back, the choice being remembered.
  check((await page.locator("aside.side.details-full").count()) === 0 && (await page.locator(".side-scroll").isVisible()), "a lead chosen in the list leaves the list in sight");
  await page.evaluate(() => {
    const cy = window.__chaintrailCy;
    cy.nodes().filter((n) => !n.data("seed") && !n.isParent()).first().emit("tap");
  });
  await page.waitForSelector("aside.side.details-full", { timeout: 5000 });
  check(!(await under.isVisible()) && !(await page.locator(".side-scroll").isVisible()), "an end chosen on the graph opens its details at full height, the list folded away");
  await page.getByRole("button", { name: "Show the list again" }).click();
  check((await stored())?.detailsFull === false && (await under.isVisible()), "the control brings the list back, and the choice is remembered");
  await page.locator("li[data-lead]").first().click();
  await page.waitForSelector(".side-details .details");
  const detailsBefore = (await page.locator(".side-details").boundingBox()).height;
  await under.focus();
  await page.keyboard.press("Home");
  const detailsAfter = (await page.locator(".side-details").boundingBox()).height;
  check(detailsAfter < detailsBefore && (await stored())?.details === 20, `its keys give the details less of the panel (${Math.round(detailsBefore)} to ${Math.round(detailsAfter)} pixels)`);
  await page.keyboard.press("Enter");
  check((await stored())?.details === 66, "and Enter gives the default share back");
  await page.locator(".level-switch").click();

  // Hidden and shown.
  // Not chosen yet: below 1100 px the panel starts folded, so the graph has the room (ADR-0082).
  await page.setViewportSize({ width: 1024, height: 768 });
  // The page lays itself out again a moment after the window changes.
  await page.waitForFunction(() => !document.querySelector("aside.side")?.checkVisibility?.(), null, { timeout: 2000 }).catch(() => {});
  check(!(await page.locator("aside.side").isVisible()) && (await width(".canvas-wrap")) > 960, "in a 1024 px window the panel starts folded to its bar");
  // 200% zoom on a laptop: the picture keeps most of the window, the bars above it scrolled away.
  await page.setViewportSize({ width: 720, height: 450 });
  await page.getByRole("tab", { name: "Route", exact: true }).click();
  await showView(page, "Graph");
  await settled();
  // As people have it, without the parked views' row of tabs.
  const zoomed = watch(await real.newPage({ viewport: { width: 720, height: 450 } }));
  await zoomed.goto(page.url());
  await showView(zoomed, "Graph");
  await zoomed.locator(".canvas canvas").first().waitFor();
  await zoomed.waitForTimeout(600);
  const seen = await zoomed.evaluate(() => {
    const r = document.querySelector(".canvas").getBoundingClientRect();
    return (Math.min(r.bottom, window.innerHeight) - Math.max(r.top, 0)) / window.innerHeight;
  });
  await zoomed.close();
  check(seen >= 0.6, `in a 720 x 450 window the graph has ${Math.round(seen * 100)}% of the height`);
  await page.setViewportSize({ width: 1440, height: 900 });
  check(await page.locator("aside.side").isVisible(), "with room for both the panel is beside the graph");
  await settled();
  const toggle = page.locator(".rail-toggle");
  const hideBox = await toggle.boundingBox();
  check(hideBox.width >= 24 && hideBox.height >= 24, `the button that hides the panel is 24 pixels or more each way (${hideBox.width} by ${hideBox.height})`);
  const canvasShown = await width(".canvas-wrap");
  await page.getByRole("button", { name: "Hide the results panel" }).click();
  check(!(await page.locator("aside.side").isVisible()) && (await width(".canvas-wrap")) > canvasShown + 300, "the panel can be hidden: the graph takes the width");
  check((await toggle.getAttribute("aria-expanded")) === "false", "its button says it is hidden");
  check(/Show results \(details of what is selected; \d+ places? it went[^)]*(\([^)]*\))?\)/.test(await toggle.textContent()), "and names what is waiting in it");
  await settled();
  // The graph takes its new width when the browser reports the canvas's new size, a moment later.
  for (let i = 0; i < 30 && !near((await graph()).width, await width(".canvas")); i++) await page.waitForTimeout(100);
  check(near((await graph()).width, await width(".canvas")), "the graph is redrawn across the whole board");
  await page.reload();
  await page.waitForSelector(".board .canvas", { timeout: 15000 });
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  check(!(await page.locator("aside.side").isVisible()), "hidden is remembered after the page is opened again");
  check((await page.locator(".partial-banner, .summary-amount").count()) >= 0 && (await toggle.textContent()).includes("it went"), "the bar still says how many places there are");
  await page.setViewportSize({ width: 800, height: 900 });
  check((await page.locator("aside.side").isVisible()) && !(await page.locator(".board-rail").isVisible()), "in a narrow window, where graph and results are stacked, the results are always shown");
  await page.setViewportSize({ width: 1440, height: 900 });
  await toggle.click();
  check((await page.locator("aside.side").isVisible()) && (await toggle.getAttribute("aria-expanded")) === "true", "and the panel comes back from its button");
  // Loaded again at once, before the page has settled: what was chosen is kept all the same.
  const wanted = await page.evaluate(async () => {
    const row = document.querySelectorAll("li[data-lead]")[1];
    row.click();
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    setTimeout(() => window.location.reload(), 0);
    return Number(row.dataset.lead);
  });
  await page.waitForEvent("load");
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  check((await page.evaluate(() => window.history.state?.ui?.lead)) === wanted, "what was chosen is kept when the page is loaded again at once");

  // ---- The shortcut sheet, and the graph's own keys --------------------------------------------
  const sheet = page.getByRole("dialog", { name: "Help", exact: true });
  const opener = page.getByRole("button", { name: "Help", exact: true });
  await opener.click();
  await sheet.waitFor();
  check((await sheet.locator("section h3").allTextContents()).join("|").startsWith("Anywhere|Search box|Trace graph|Trace board|Bars between panels|Case notes|3D view|3D view, flying|3D view, riding"), "the top bar opens the list of shortcuts, by where they act");
  check((await sheet.locator(".help-start li").count()) >= 3 && (await sheet.getByRole("link", { name: "Glossary" }).count()) === 1, "above them, how to trace a payment in a few steps, with the glossary one click away");
  check(await sheet.evaluate((e) => e.contains(document.activeElement)), "the focus goes into it");
  check(!(await sheet.locator("kbd").first().isVisible()), "the list of shortcuts is folded");
  await sheet.getByText("Keyboard shortcuts", { exact: true }).click();
  check(await sheet.locator("kbd").first().isVisible(), "and opens in place");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Shift+Tab");
  check(await sheet.evaluate((e) => e.contains(document.activeElement)), "and Tab stays inside it");
  await page.keyboard.press("Escape");
  check((await sheet.count()) === 0 && (await opener.evaluate((e) => e === document.activeElement)), "Escape closes it and gives the focus back");
  await page.getByRole("combobox").first().focus();
  await page.keyboard.press("Control+/");
  await sheet.waitFor();
  check(true, "Ctrl+/ opens it from anywhere");
  check((await sheet.locator("kbd").first().textContent()) === "Ctrl", "its keys are named as on this computer");
  await page.mouse.click(4, 4);
  check((await sheet.count()) === 0 && (await page.getByRole("combobox").first().evaluate((e) => e === document.activeElement)), "a click beside it closes it, the focus back in the search box");

  const said = () => page.locator(".canvas ~ .sr-only[aria-live]").textContent();
  await page.locator(".side-details").getByRole("button", { name: "Close", exact: true }).click();
  await page.locator(".canvas").focus();
  await settled();
  let at = await graph();
  await page.keyboard.press("f");
  await settled();
  check((await said()) === "The whole graph is in view" && moved(at, await graph()), "F in the graph shows the whole graph when nothing is selected");
  at = await graph();
  await page.locator("li[data-lead]").first().click();
  await settled();
  await page.locator(".canvas").focus();
  await page.keyboard.press("f");
  await settled();
  check((await said()) === "The selection is in view", "brings the place the selected lead ends at into view");
  await page.keyboard.press("ArrowRight");
  await settled();
  await page.keyboard.press("f");
  await settled();
  check((await said()) === "The selection is in view", "and an address selected in the graph");
  await page.keyboard.press("r");
  await settled();
  check((await said()) === "The graph is laid out again", "R lays the graph out again");
  at = await graph();
  const find = page.getByLabel("Find an address, transaction, label or amount in this graph");
  await find.fill("");
  await find.pressSequentially("fr");
  await page.waitForTimeout(200);
  check((await find.inputValue()) === "fr" && !moved(at, await graph()), "the same letters typed into a box only type");
  await find.fill("");

  // ---- Work that goes on when its page is left --------------------------------------------------
  const strip = page.locator(".task-strip");
  const count = page.locator(".task-count");
  await page.goto(`${BASE}/?mock=1&delay=3000${trace()}`);
  await page.waitForSelector('.task[data-task="trace"][data-state="running"]', { timeout: 10000 });
  check((await strip.getByRole("button", { name: /^Stop/ }).count()) === 1, "a running trace is listed at the bottom of the window with a Stop");
  check((await count.textContent()) === "1 running", "and counted in the top bar");
  await nav("Cases").click();
  await page.waitForSelector(".page-inner");
  check((await page.locator('.task[data-state="running"]').count()) === 1, "leaving its page does not stop it: it is listed on the next page too");
  check(/running · (starting|\d+ read, \d+ leads? so far) · /.test(await page.locator(".task-state").textContent()), "with its progress and how long it has run");
  await page.waitForSelector('.task[data-state="finished"]', { timeout: 15000 });
  check(/^finished: \d+ places? it went/.test((await page.locator(".task-state").textContent()) ?? ""), "when it ends unseen, the strip says how it ended");
  check((await count.textContent()) === "1 ended", "the top bar counts it as ended");
  check(/^Trace finished: .+ It is listed at the bottom of the window\.$/.test(await page.locator('.sr-only[role="status"]').last().textContent()), "and it is announced once");
  const opened = Date.now();
  await strip.getByRole("link", { name: /^Open/ }).click();
  await page.waitForSelector(".summary-amount", { timeout: 2500 }).catch(() => {});
  check((await page.locator(".summary-amount").count()) === 1 && Date.now() - opened < 2500, "Open shows its result, without tracing again");
  check((await strip.count()) === 0 && (await count.count()) === 0, "and what was opened leaves the strip");

  // In a narrow, low window a check's result, opened, can be scrolled to its end.
  {
    const low = watch(await real.newPage({ viewport: { width: 720, height: 450 } }));
    await low.goto(`${BASE}/?mock=1${trace()}`);
    await low.locator("[data-handover-report]:visible").first().click({ timeout: 15000 });
    await low.locator("[data-about-skip]").click({ timeout: 15000 });
    const rest = low.locator(".verify-panel .verify-rest");
    await rest.locator("summary").first().click({ timeout: 15000 });
    // The wheel, as a person scrolls: a script could also move what a person cannot. The Story under the
    // pointer scrolls first, then the page.
    await low.mouse.move(360, 100);
    for (let i = 0; i < 4; i++) {
      await low.mouse.wheel(0, 5000);
      await low.waitForTimeout(300);
    }
    const end = await rest.evaluate((d) => Math.round(d.getBoundingClientRect().bottom));
    check(end <= 450, `in a 720 x 450 window the opened result of a check can be scrolled to its end (${end} of 450)`);
    await low.close();
  }

  // A check of the facts goes on the same way, and is joined on coming back.
  await page.getByRole("button", { name: "Check secondary source" }).click();
  await page.waitForSelector('.task[data-task="verify"][data-state="running"]', { timeout: 10000 });
  await nav("Labels").click();
  await page.waitForSelector(".page-inner");
  // The Labels page says how many addresses are labelled, never which packs or where they come from (ADR-0170).
  const about = page.locator(".labels-page .whose");
  await about.getByText("labelled addresses").waitFor({ timeout: 10000 });
  check(/[\d,]+ labelled addresses/.test(await about.textContent()) && (await page.locator(".pack-fold, .pack").count()) === 0, "the Labels page counts the labelled addresses and lists no pack");
  check(/^Second source Facts of forward from /.test(await page.locator(".task-what").textContent()), "a check of a trace's facts is listed too, by what it checks");
  await page.waitForFunction(() => /checked; checking /.test(document.querySelector(".task-state")?.textContent ?? ""), null, { timeout: 5000 }).catch(() => {});
  check(/running · \d+ of \d+ checked; checking (transactions|an address)/.test(await page.locator(".task-state").textContent()), "with how many facts are checked and what kind it checks now");
  await strip.locator(".task-what a").click();
  await page.waitForSelector(".summary-amount", { timeout: 10000 });
  await page.waitForSelector(".verify-panel", { timeout: 15000 });
  check((await page.textContent(".verify-panel")).includes("No second source"), "coming back to its trace finds the check, and then its result");
  check((await strip.count()) === 0, "a check that ended on its own page is not left in the strip");

  // Stopped from another page; at most three at once; an ended one can be dismissed.
  await page.goto(`${BASE}/?mock=1&delay=30000${trace(5)}`);
  await page.waitForSelector('.task[data-state="running"]', { timeout: 10000 });
  const begun = Date.now();
  await page.getByRole("button", { name: "More", exact: true }).click();
  await nav("Settings").click();
  await page.waitForSelector(".page-inner");
  await strip.getByRole("button", { name: /^Stop/ }).click();
  await page.waitForSelector('.task:not([data-state="running"]):not([data-state="stopping"])', { timeout: 10000 });
  check(Date.now() - begun < 20000, "Stop in the strip ends a trace from another page");
  await strip.getByRole("button", { name: /^Dismiss/ }).click();
  check((await strip.count()) === 0 && (await count.count()) === 0, "an ended trace can be dismissed, and the strip goes when it is empty");
  for (const hops of [3, 4, 5]) {
    await hash(trace(hops));
    await page.waitForFunction((n) => document.querySelectorAll('.task[data-state="running"]').length === n, hops - 2, { timeout: 10000 });
  }
  check((await count.textContent()) === "3 running", "three traces can run at once");
  check(new Set(await page.locator(".task-what").allTextContents()).size === 3, "each named by what sets it apart (here its limits)");
  await hash(trace(6));
  await page.waitForSelector(".error", { timeout: 10000 });
  check(/3 traces or checks are already running/.test(await page.textContent(".error")), "a fourth is refused, with what to do about it");
  check((await page.locator('.task[data-state="running"]').count()) === 3, "and the three go on");
  for (let i = 0; i < 3; i++) await strip.getByRole("button", { name: /^Stop/ }).first().click();
  await page.waitForFunction(() => document.querySelectorAll('.task[data-state="running"], .task[data-state="stopping"]').length === 0, null, { timeout: 10000 });
  check((await page.locator(".task").count()) === 3, "each is stopped on its own");

  // ---- Reduced motion ----------------------------------------------------------------------------
  // First with motion allowed, so that the checks below are known to see it.
  await page.goto(`${BASE}/?mock=1&debug=1&delay=2500${trace()}`);
  await page.waitForSelector(".progress .track", { timeout: 10000 });
  // The box with the running counts and the clock is not a live region (it was
  // read again every half second); the start is said once.
  check((await page.locator(".progress").getAttribute("role")) === null, "the running trace's box is not a live region");
  const heard = () => page.locator('main .sr-only[role="status"]').first().textContent();
  const heardFirst = await heard();
  await page.waitForTimeout(1000);
  check(heardFirst === "Trace started." && (await heard()) === heardFirst, "the start is said once, and nothing more while it runs");
  check(await page.evaluate(() => document.getAnimations().length > 0), "without the setting, the running trace's bar sweeps");
  await page.waitForSelector(".summary-amount", { timeout: 15000 });
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  check(await page.evaluate(() => window.__chaintrailCy.nodes()[0].pstyle("transition-duration").pfValue > 0), "and the graph fades its highlights");
  await page.close();

  const still = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" })).newPage());
  // These checks are about the graph: open traces on it, as a returning user who chose it would (ADR-0041).
  await still.addInitScript(() => {
    // The graph is an Advanced view (ADR-0041 point 10).
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  await still.goto(`${BASE}/?mock=1&debug=1&delay=2500${trace()}`);
  await still.waitForSelector(".progress", { timeout: 10000 });
  check(!(await still.locator(".progress .track").isVisible()), "with reduced motion, the running trace shows no sweeping bar");
  check(await still.evaluate(() => document.getAnimations().length === 0), "and nothing on the page is animated");
  check(/Following the funds/.test(await still.textContent(".progress")), "the words still say it is running");
  await still.waitForSelector(".summary-amount", { timeout: 15000 });
  await still.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  check(await still.evaluate(() => window.__chaintrailCy.nodes()[0].pstyle("transition-duration").pfValue === 0), "the graph does not fade its highlights");
  const stillGraph = () =>
    still.evaluate(() => {
      const cy = window.__chaintrailCy;
      return { zoom: cy.zoom(), x: cy.pan().x, y: cy.pan().y, moving: cy.animated() || cy.nodes().some((n) => n.animated()) };
    });
  const start = await stillGraph();
  await still.locator(".canvas").focus();
  await still.keyboard.press("f");
  const jumped = await stillGraph();
  check(!jumped.moving && moved(start, jumped), "a new view of the graph is there at once, not glided to");
  await still.keyboard.press("r");
  check(!(await stillGraph()).moving, "and laying it out again moves nothing gradually");
  await still.getByRole("switch", { name: "Advanced" }).click();
  await still.locator("li[data-lead]").first().click();
  await still.getByRole("button", { name: "Help", exact: true }).click();
  await still.getByRole("dialog", { name: "Help", exact: true }).waitFor();
  check(
    await still.evaluate(() => document.getAnimations().length === 0 && [...document.querySelectorAll("*")].every((e) => getComputedStyle(e).transitionDuration.split(",").every((d) => parseFloat(d) === 0))),
    "no control on the page has a transition left (the switch, the panels, the sheet)",
  );
  check(/reduce motion/.test(await still.getByRole("dialog", { name: "Help", exact: true }).textContent()), "the sheet says the app follows the system's setting");

  // ---- Landmarks and headings (the design pass) ------------------------------------------------
  // Every page has one banner, one main region and one first-level heading, headings go down one
  // level at a time, and the first Tab stop skips to the page without changing the address.
  const a11y = watch(await browser.newPage({ viewport: { width: 1440, height: 900 } }));
  for (const to of ["#/", "#/cases", "#/labels", "#/glossary", "#/settings", trace()]) {
    await a11y.goto(`${BASE}/?mock=1${to}`);
    await a11y.locator("h1").first().waitFor({ state: "attached" });
    if (to === trace()) {
      // At the Standard level a lead's details open once it is chosen (ADR-0067 point 4): choose
      // one, so its headings are checked too. Beside the Story the leads are in a fold (ADR-0089).
      await a11y.locator("[data-show-list]").click();
      await a11y.locator("li[data-lead]").first().click();
      await a11y.locator(".details h2").first().waitFor();
    }
    const shape = await a11y.evaluate(() => ({
      banners: document.querySelectorAll("body > #root header.app-header").length,
      mains: document.querySelectorAll("main").length,
      h1: document.querySelectorAll("h1").length,
      skips: [...document.querySelectorAll("h1, h2, h3, h4, h5, h6")]
        .map((h) => Number(h.tagName[1]))
        .filter((n, i, all) => i > 0 && n > all[i - 1] + 1).length,
    }));
    check(shape.banners === 1 && shape.mains === 1 && shape.h1 === 1 && shape.skips === 0, `${to}: one banner, one main, one h1, no skipped heading level`);
    // Each tab of the trace board too, the form folded as after a run (before: the Route
    // tab went from the page's h1 to an h3).
    if (to === trace())
      for (const name of await a11y.getByRole("tab").allTextContents()) {
        await a11y.getByRole("tab", { name, exact: true }).click();
        await a11y.waitForTimeout(400);
        const skips = await a11y.evaluate(
          () =>
            [...document.querySelectorAll("h1, h2, h3, h4, h5, h6")]
              .map((h) => Number(h.tagName[1]))
              .filter((n, i, all) => i > 0 && n > all[i - 1] + 1).length,
        );
        check(skips === 0, `${to}, the ${name} tab: no skipped heading level`);
      }
  }
  // A transaction's tables have column headers for screen readers, and a label's caution is
  // read with its tag; neither shows.
  await a11y.goto(`${BASE}/?mock=1#/tx/fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264`);
  await a11y.locator("table.ledger").first().waitFor();
  check(await a11y.locator("table").evaluateAll((all) => all.length > 0 && all.every((t) => t.querySelectorAll("thead th").length > 1)), "the transaction's tables have column headers");
  check(
    await a11y.locator("table.ledger thead").evaluateAll((els) => els.every((e) => e.getBoundingClientRect().height <= 1)),
    "and the headers take no room",
  );
  // A failed save is shown whole in the top bar, wrapped, never cut.
  const cut = await a11y.evaluate(() => {
    const el = document.createElement("span");
    el.className = "save-status save-failed";
    el.textContent = `Not saved (12:00): ${"the case file could not be written because the disk is full; ".repeat(3)}`;
    document.querySelector(".topbar")?.appendChild(el);
    const r = el.scrollWidth > el.clientWidth + 1;
    el.remove();
    return r;
  });
  check(!cut, "a failed save's message is shown whole");
  // The caution opens in place from its tag, for the keyboard and touch too (ADR-0055).
  const fold = a11y.locator("details.caution-fold").first();
  const caution = fold.locator("summary");
  check(((await caution.textContent()) ?? "").trim() === "Caution", "a label's caution tag shows the word Caution");
  check((await caution.evaluate((e) => e.getBoundingClientRect().width)) < 120, "the tag is short");
  check(!(await fold.locator(".label-caution").isVisible()), "the caution is folded at first");
  await caution.focus();
  await a11y.keyboard.press("Enter");
  check(
    (await fold.locator(".label-caution").isVisible()) && ((await fold.locator(".label-caution").textContent()) ?? "").startsWith("This name has not been confirmed."),
    "Enter on the tag opens the caution in place",
  );
  // A limit in error: its folded section opens, the field is marked invalid,
  // described by the message, and takes the focus; on both trace forms.
  for (const [what, to] of [
    ["Bitcoin", `#/trace?txid=${TXID}&vout=1&dir=forward&hops=0&run=1`],
    ["Ethereum", `#/trace?chain=ethereum&hash=0x${"ab".repeat(32)}&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&dir=forward&hops=0&run=1`],
  ]) {
    await a11y.goto(`${BASE}/?mock=1${to}`);
    await a11y.locator(".form-error").waitFor();
    const hops = a11y.locator('[data-field="maxHops"]');
    const errId = await a11y.locator(".form-error").getAttribute("id");
    check(
      (await hops.getAttribute("aria-invalid")) === "true" &&
        (await hops.getAttribute("aria-describedby")) === errId &&
        (await hops.isVisible()) &&
        (await hops.evaluate((e) => e === document.activeElement)),
      `${what}: a limit in error is opened, marked, described by the message and focused`,
    );
    check((await a11y.locator('[aria-invalid="true"]').count()) === 1, `${what}: only the field in error is marked`);
  }
  await a11y.goto(`${BASE}/?mock=1#/labels`);
  // A fresh load: after a page change inside the app the focus is already in the page's
  // content, so the skip link is the first stop only on a page just opened.
  await a11y.reload();
  await a11y.locator("h1").first().waitFor({ state: "attached" });
  await a11y.keyboard.press("Tab");
  const skip = a11y.getByRole("link", { name: "Skip to content" });
  check(await skip.evaluate((el) => el === document.activeElement), "the first Tab stop is the skip link");
  await a11y.keyboard.press("Enter");
  check(
    (await a11y.evaluate(() => document.activeElement?.id)) === "main" && (await a11y.evaluate(() => location.hash)) === "#/labels",
    "the skip link moves the focus to the page and keeps the address",
  );

  // The top bar keeps one row from 1024 px up, and a shortened id never breaks across lines.
  for (const width of [1024, 1280, 1440]) {
    await a11y.setViewportSize({ width, height: 800 });
    await a11y.goto(`${BASE}/?mock=1#/address/bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq`);
    await a11y.locator("a.mono.nowrap").first().waitFor({ timeout: 20000 });
    const bar = await a11y.locator(".topbar").evaluate((el) => {
      const tops = [...el.children]
        .filter((c) => c.getClientRects().length > 0)
        .map((c) => {
          const r = c.getBoundingClientRect();
          return Math.round(r.top + r.height / 2);
        });
      return Math.max(...tops) - Math.min(...tops);
    });
    const broken = await a11y
      .locator(".mono.nowrap, .nowrap > .mono")
      .evaluateAll((els) => els.filter((e) => e.getClientRects().length > 1).length);
    const overlap = await a11y.evaluate(
      () => document.querySelector(".topbar form.search").getBoundingClientRect().right - document.querySelector(".topbar .nav").getBoundingClientRect().left,
    );
    check(
      bar < 20 && broken === 0 && overlap < 0,
      `${width} px: the top bar is one row (${bar} px apart), the search ends before the links (${Math.round(overlap)} px), no short id broken (${broken})`,
    );
  }

  // At 1024 px and at 200% zoom (a 512 px window) every tab of the Story's row is whole and
  // clickable: nothing, the greyed Snip button and its hint least, covers a tab's right end.
  for (const width of [1024, 512]) {
    const tabsPage = watch(await browser.newPage({ viewport: { width, height: 768 } }));
    await tabsPage.addInitScript(() => localStorage.setItem("chaintrail-board-view", "story"));
    await tabsPage.goto(`${BASE}/?mock=1${trace(3)}`);
    await tabsPage.locator("[role=tab]").first().waitFor({ timeout: 20000 });
    const tabs = await tabsPage.locator("[role=tab]").evaluateAll((els) =>
      els.map((e) => {
        const r = e.getBoundingClientRect();
        const at = document.elementFromPoint(r.right - 2, r.top + r.height / 2);
        return { name: e.textContent, free: at === e || e.contains(at), whole: r.right <= innerWidth + 1 || e.parentElement.scrollWidth > e.parentElement.clientWidth };
      }),
    );
    check(tabs.length >= 5 && tabs.every((t) => t.free), `${width} px: no tab's right end is covered (${tabs.filter((t) => !t.free).map((t) => t.name).join(", ") || "none"})`);
    await tabsPage.close();
  }

  // At 200% zoom the Graph is stacked above the results: it keeps a usable height and does not
  // widen the page.
  {
    const zoom = watch(await browser.newPage({ viewport: { width: 512, height: 768 } }));
    await zoom.addInitScript(() => localStorage.setItem("chaintrail-board-view", "graph"));
    await zoom.goto(`${BASE}/?mock=1${trace(3)}`);
    await showView(zoom, "Graph");
    await zoom.locator(".canvas").waitFor({ timeout: 20000 });
    const size = await zoom.evaluate(() => {
      const canvas = document.querySelector(".canvas");
      const wrap = document.querySelector(".canvas-wrap");
      const r = canvas?.getBoundingClientRect();
      const w = wrap?.getBoundingClientRect();
      return {
        canvasHeight: r?.height ?? 0,
        wrapHeight: w?.height ?? 0,
        pageWidth: document.documentElement.scrollWidth,
        windowWidth: window.innerWidth,
      };
    });
    check(
      size.canvasHeight >= 360 && size.wrapHeight >= 360 && size.pageWidth <= size.windowWidth,
      `at 200% zoom the Graph canvas keeps its height and the page has no horizontal overflow (${JSON.stringify(size)})`,
    );
    await zoom.close();
  }

  // Label in name (WCAG 2.5.3): a chosen end in the River and the Route map is named by words that
  // start with the words drawn on it (the drawn name may be cut, so it is not read twice).
  {
    const namePage = watch(await browser.newPage({ viewport: { width: 1280, height: 900 } }));
    await namePage.addInitScript(() => localStorage.setItem("chaintrail-level", "advanced"));
    await namePage.goto(`${BASE}/?mock=1${trace(3)}`);
    await namePage.locator("[role=tab]").first().waitFor({ timeout: 20000 });
    for (const tab of ["River", "Route"]) {
      await namePage.getByRole("tab", { name: tab, exact: true }).click();
      await namePage.locator("svg [role=button][aria-label]").first().waitFor({ timeout: 10000 });
      const bad = await namePage.evaluate(() => {
        const norm = (x) => x.replace(/\s+/g, " ").trim().toLowerCase();
        return [...document.querySelectorAll("a[aria-label], button[aria-label], [role=button][aria-label]")]
          .map((e) => {
            const seen = e instanceof SVGElement ? [...e.querySelectorAll("text")].filter((t) => !t.closest("[aria-hidden=true]")).map((t) => t.textContent).join(" ") : e.innerText;
            return { name: norm(e.getAttribute("aria-label")), seen: norm(seen), label: e.getAttribute("aria-label").slice(0, 40) };
          })
          .filter((x) => x.seen && x.seen !== "?" && !x.name.startsWith(x.seen) && !x.name.includes(x.seen))
          .filter((x) => !/^(hop|step) \d/.test(x.name))
          .map((x) => x.label);
      });
      check(bad.length === 0, `${tab}: the chosen end's name starts with its drawn words${bad.length ? ` (${bad.join(" | ")})` : ""}`);
    }
    await namePage.close();
  }

  // ---- The graph alone on the whole screen (ADR-0188): Esc closes the chosen point first, then goes back ------
  {
    const big = watch(await browser.newPage({ viewport: { width: 1920, height: 1080 } }));
    await big.goto(`${BASE}/?mock=1&debug=1#/`);
    await big.getByRole("link", { name: /Colonial Pipeline/ }).first().click();
    await showView(big, "Graph");
    await big.waitForFunction(() => window.__chaintrailCy?.nodes(".lead").length > 0);
    await big.getByRole("button", { name: "Full screen", exact: true }).click();
    await big.locator(".board.full").waitFor();
    await big.waitForTimeout(800);
    const at = await big.locator(".board.full .canvas").evaluate((e) => { const r = e.getBoundingClientRect(); return { w: r.width, h: r.height }; });
    check(at.w >= 1900 && at.h >= 980, `full screen: the graph has the whole window (${Math.round(at.w)}x${Math.round(at.h)})`);
    await big.evaluate(() => void window.__chaintrailCy.nodes(".lead")[0].emit("tap"));
    check(await big.locator(".side-details .details").waitFor({ timeout: 5000 }).then(() => true, () => false), "full screen: a chosen point's panel stands beside the graph");
    await big.keyboard.press("Escape");
    await big.waitForTimeout(300);
    check((await big.locator(".board.full").count()) === 1 && (await big.locator(".side-details .details").count()) === 0, "full screen: Esc closes the point first");
    await big.keyboard.press("Escape");
    check(await big.locator(".board:not(.full)").waitFor({ timeout: 5000 }).then(() => true, () => false), "full screen: Esc again goes back to the page");
    await big.close();
  }

  // ---- Low and narrow windows keep the answer and the actions in reach ---------------------------
  {
    const box = (pg, sel) => pg.locator(sel).first().evaluate((e) => { const r = e.getBoundingClientRect(); return { top: r.top, bottom: r.bottom, height: r.height }; });
    for (const [w, h] of [[1280, 800], [1024, 768]]) {
      const low = watch(await real.newPage({ viewport: { width: w, height: h } }));
      await low.goto(`${BASE}/?mock=1#/`);
      await low.getByRole("link", { name: /USDT seized/ }).first().click();
      await low.locator(".story-headline").waitFor({ timeout: 30000 });
      await low.locator(".story-outcome").first().waitFor();
      check((await low.locator("[data-verify-facts], .check-time").count()) === 0, `${w}x${h}: at Standard the second source is not on the page (ADR-0189)`);
      const bar = await box(low, "aside.side");
      const first = await box(low, ".story-route h2");
      check(bar.height <= 120, `${w}x${h}: the bar under the Story is slim (${Math.round(bar.height)} px)`);
      check(first.bottom <= bar.top, `${w}x${h}: the answer and the picture of its route begin on the first screen, above the bar (${Math.round(first.bottom)} against ${Math.round(bar.top)})`);
      // The list opened stands beside the Story, which keeps its height.
      const before = await box(low, ".story-layer");
      await low.locator("[data-show-list]").click();
      await low.locator("li[data-lead]").first().waitFor();
      await low.locator(".board.list-beside").waitFor();
      const after = await box(low, ".story-layer");
      check(after.height >= before.height - 40, `${w}x${h}: opening the list leaves the Story its height (${Math.round(before.height)} to ${Math.round(after.height)} px)`);
      await low.locator("[data-show-list]").click();
      await low.locator(".board:not(.list-beside)").waitFor();
      // The main button leaves the bar a frame after the Story has its width back and shows it (`MainAction`).
      const slim = await low.waitForFunction(() => document.querySelector("aside.side").getBoundingClientRect().height <= 120, null, { timeout: 3000 }).then(() => true, () => false);
      check(slim, `${w}x${h}: closed again, the list is the slim bar (${Math.round((await box(low, "aside.side")).height)} px)`);
      // A check's result in the bar is its verdict; the tallies open on a press.
      await low.locator("[data-handover-report]:visible").first().click();
      await low.locator("[data-about-skip]").click();
      await low.locator(".verify-panel").waitFor({ timeout: 30000 });
      const done = await box(low, "aside.side");
      check(done.height <= h * 0.3 && !(await low.locator(".verify-panel details.verify-rest").evaluate((d) => d.open)), `${w}x${h}: after a check the bar says the verdict and folds the rest (${Math.round(done.height)} px)`);
      if (w === 1024) {
        // On the other tabs the panel is folded away at this width: the actions stand above the view,
        // the second source among them at Advanced. At Standard they share the tabs' row (the parked views' tabs,
        // ADR-0186, which only the suite shows, taken out).
        const oneRow = ".view-tabs .tab-more, .view-tabs .tabs-more-label { display: none !important; }";
        await showView(low, "Graph");
        await low.addStyleTag({ content: oneRow });
        const row = await box(low, ".view-bar");
        check(row.height <= 60, `1024 px, Graph: they share the tabs' row (${Math.round(row.height)} px)`);
        await showView(low, "Story");
        await low.evaluate(() => localStorage.setItem("chaintrail-level", "advanced"));
        await low.reload();
        await low.locator("[role=tab]").first().waitFor();
        await showView(low, "Graph");
        const acts = low.locator(".view-bar .bar-actions");
        check(
          !(await low.locator("aside.side").isVisible()) &&
            (await acts.locator("[data-verify-facts]").isVisible()) &&
            (await acts.locator("[data-handover-report]").isVisible()) &&
            (await acts.getByRole("button", { name: /Save to case/ }).isVisible()),
          "1024 px, Graph: Save, Report and the second source are in the bar above the view while the panel is folded",
        );
        check((await low.locator("[data-verify-facts]").count()) === 1, "1024 px, Graph: each action is there once");
        await low.addStyleTag({ content: oneRow });
        const tabs = await box(low, ".view-bar");
        check(tabs.height <= 100, `1024 px, Graph at Advanced: two rows at most (${Math.round(tabs.height)} px)`);
        await acts.locator("[data-verify-facts]").click();
        await low.locator("aside.side .verify-panel").waitFor({ timeout: 30000 });
        check(await low.locator("aside.side").isVisible(), "1024 px, Graph: a check started there opens the panel for its result");
        await low.locator(".rail-toggle").click();
        check(!(await low.locator("aside.side").isVisible()), "1024 px, Graph: and the panel can be hidden again");
      }
      await low.close();
    }
  }

  // The Route tab has the width under 1440 px, until the person opens the panel; the trace form's
  // last three controls stand on one line.
  for (const [w, folded] of [[1440, false], [1280, true]]) {
    const route = watch(await browser.newPage({ viewport: { width: w, height: 800 } }));
    await route.goto(`${BASE}/?mock=1#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&dir=forward&vout=1&hops=3&run=1`);
    await route.getByRole("tab", { name: "Route", exact: true }).click();
    const aside = route.locator("aside.side");
    await route.waitForTimeout(600);
    check((await aside.isVisible()) === !folded, `${w} px, Route: the results panel is ${folded ? "folded, the table has the width" : "beside the table"}`);
    if (folded) {
      await route.locator(".rail-toggle").click();
      await showView(route, "Graph");
      await route.getByRole("tab", { name: "Route", exact: true }).click();
      check(await aside.isVisible(), `${w} px, Route: opened by the person, it stays open`);
    }
    await route.close();
  }
  for (const where of ["trace", "trace?chain=ethereum"])
    for (const w of [1440, 1280, 1024]) {
      const form = watch(await browser.newPage({ viewport: { width: w, height: 800 } }));
      await form.goto(`${BASE}/?mock=1#/${where}`);
      const middles = await form.locator(".trace-form").first().evaluate((f) =>
        ["[type=submit]", "[data-act=add-payment]", "summary"].map((q) => {
          const b = f.querySelector(q).getBoundingClientRect();
          return b.top + b.height / 2;
        }),
      );
      check(Math.max(...middles) - Math.min(...middles) <= 1, `${w} px, ${where}: Trace, "Add another payment" and "Limits and options" on one line`);
      await form.close();
    }

  check(errors.length === 0, `no console errors${errors.length ? `: ${errors.slice(0, 2).join(" | ")}` : ""}`);
  // ---- A report saved while the results panel is hidden says so all the same --------------------
  {
    const p = watch(await browser.newPage({ viewport: { width: 1024, height: 720 } }));
    await p.goto(`${BASE}/?mock=1${trace()}`);
    await showView(p, "Graph");
    await p.locator(".export-menu summary").first().click();
    const saving = p.waitForEvent("download", { timeout: 30000 });
    await p.locator(".export-menu").getByRole("button", { name: /CSV/ }).first().click();
    await saving;
    await p.waitForTimeout(300);
    check(/saved|downloaded|\.csv/i.test((await p.locator(".bar-note").textContent({ timeout: 3000 }).catch(() => "")) ?? ""), "with the results panel hidden, a saved file is said under the tabs");
    const tabs = await p.locator(".view-tabs").evaluate((e) => getComputedStyle(e).overflowY);
    check(tabs === "hidden", "the row of tabs has no upright scroll bar");
    await p.close();
  }

  await browser.close();
  await real.close();
} finally {
  server.kill();
  // The preview server holds its port until it has exited: wait for that (at most 10 s), so a
  // script run next never finds the port taken.
  if (server.exitCode === null && server.signalCode === null) {
    await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
  }
}
if (failures.length) {
  console.error(`\n${failures.length} problem(s):\n- ${failures.join("\n- ")}`);
  process.exit(1);
}
console.log("\nLayout checks passed.");
