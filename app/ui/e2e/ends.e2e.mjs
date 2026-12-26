#!/usr/bin/env node
// Browser checks of "Find and filter" and of several points at once (ADR-0146), in mock mode (no
// network): a trace with many ends has the list beside its graph, a small one has not; the search,
// the kinds and the order narrow it; a tick draws and lights a route and keeps the list in place;
// "Show only these routes", Hide, Gather and Mark act on all of them in one step that Undo takes
// back and a reload keeps; a group of the graph opens the list on what is in it, the largest group
// too; "Find in graph" hands its matches over; Shift and a drag, "Select several", Shift and a click
// and the Space key choose points on the graph; the keyboard goes through the list; nothing in it is
// cut at 1024 px. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4227); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const WIDE = "txid=628fb3f0cac80a37f14d54ffc7ab9e6c4e531cd58f87b8f8cb32b65d8e92f06a&dir=forward&hops=3";
const DEEP = "txid=3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd&vout=0&dir=backward&hops=6&txs=80";
const SMALL = "txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&hops=6";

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
try {
  await waitForServer();
  const browser = await launchBrowser();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await page.addInitScript(() => {
    if (location.protocol === "about:") return;
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const settled = async () => {
    await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
    await page.waitForTimeout(150);
    await page.waitForFunction(() => !window.__chaintrailCy.animated() && !window.__chaintrailCy.nodes().some((n) => n.animated()) && !document.querySelector(".arranging"));
    await page.waitForTimeout(200);
  };
  const ids = () => page.evaluate(() => window.__chaintrailCy.nodes().map((n) => n.id()).sort());
  const open = async (query) => {
    await page.goto("about:blank");
    await page.goto(`${BASE}/?mock=1&debug=1#/trace?${query}&run=1`);
    await page.waitForSelector(".summary-amount", { state: "attached", timeout: 30000 });
    await settled();
  };
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const tab = (name) => page.locator(".side-tabs").getByRole("tab", { name });
  const list = page.locator(".ends");
  const rows = list.locator(".ends-list").first().locator(".ends-row");
  const count = () => list.locator(".ends-head [role=status]").innerText();
  const foot = list.locator(".ends-foot");
  const bar = page.locator(".several-bar");
  const several = () => page.evaluate(() => window.__chaintrailCy.nodes(".several").length);
  const words = () => page.locator(".workspace-bar").innerText();
  /** Where a drawn point is in the window. */
  const at = (id) =>
    page.evaluate((id) => {
      const cy = window.__chaintrailCy;
      const box = cy.container().getBoundingClientRect();
      const p = cy.getElementById(id).renderedPosition();
      return { x: box.left + p.x, y: box.top + p.y };
    }, id);
  /** The heaviest group drawn whose id begins so. */
  const group = (prefix) =>
    page.evaluate((prefix) => window.__chaintrailCy.nodes().filter((n) => n.id().startsWith(prefix)).sort((a, b) => b.data("mass") - a.data("mass"))[0].id(), prefix);

  // ---- A small trace keeps its panel ---------------------------------------------------------
  await open(SMALL);
  check((await page.locator(".side-tabs").count()) === 0, "a trace with few ends has no list tab");

  // ---- The list ------------------------------------------------------------------------------
  await open(WIDE);
  const opened = await ids();
  await tab("Find and filter").click();
  await rows.first().waitFor();
  check(/^49 of 49 places it ended$/.test(await count()), "the list holds every place it ended");
  check(!(await page.locator(".side-scroll:not(.ends)").isVisible()), "the list has the panel to itself");
  await list.getByRole("searchbox").fill("bybit");
  await page.waitForFunction(() => document.querySelectorAll(".ends-list .ends-row").length === 3);
  check(/^3 of 49/.test(await count()), "a name finds its places");
  check((await rows.allInnerTexts()).every((x) => /Likely Bybit/.test(x) && /Inferred/.test(x)), "each row says how the name is known");
  await list.getByRole("searchbox").fill("zzzz");
  await list.getByText("No place matches").waitFor();
  await list.getByRole("searchbox").fill("");
  await list.locator(".ends-kind", { hasText: "Still held" }).click();
  await page.waitForFunction(() => /^7 of 49/.test(document.querySelector(".ends-head [role=status]").textContent));
  check((await list.locator(".ends-kind[aria-pressed=true]").count()) === 1, "a kind narrows the list and is marked as chosen");
  await list.locator(".ends-kind", { hasText: "Still held" }).click();
  await list.getByRole("searchbox").fill("bybit");
  await page.waitForFunction(() => document.querySelectorAll(".ends-list .ends-row").length === 3);

  // ---- Ticks draw routes ---------------------------------------------------------------------
  await rows.nth(0).locator("input").check();
  await settled();
  const one = await ids();
  check(one.length > opened.length && (await page.evaluate(() => window.__chaintrailCy.edges(".path").length)) > 0, "a tick draws a route and lights it");
  await rows.nth(1).locator("input").check();
  await rows.nth(2).locator("input").check();
  await settled();
  check(/^3 places ticked, together 0\.0147/.test(await foot.locator("[role=status]").innerText()), "what is ticked is added up");
  check((await rows.count()) === 3 && (await rows.locator("input:checked").count()) === 3, "the list stays as it was while routes are drawn");
  await foot.getByRole("button", { name: "Show only these routes" }).click();
  await settled();
  const only = await ids();
  check(only.length === 5 && only.every((id) => !/^(bundle|group):/.test(id)), "only the ticked routes are drawn");
  check(/Only the routes through 3 points/.test(await words()), "the bar says so");
  await page.reload();
  await page.waitForSelector(".summary-amount", { state: "attached", timeout: 30000 });
  await settled();
  check(same(await ids(), only), "a reload keeps the routes chosen");
  await page.getByRole("button", { name: "Show everything" }).click();
  await settled();
  check((await ids()).some((id) => /^(bundle|group):/.test(id)), "Show everything brings the rest back");

  // ---- Hide, gather and mark, each one step --------------------------------------------------
  await open(WIDE);
  await tab("Find and filter").click();
  await list.getByRole("searchbox").fill("bybit");
  await page.waitForFunction(() => document.querySelectorAll(".ends-list .ends-row").length === 3);
  await list.locator(".ends-all input").check();
  await settled();
  const three = await ids();
  await foot.getByRole("button", { name: "Mark" }).click();
  await foot.getByRole("button", { name: "Green" }).click();
  check((await page.evaluate(() => window.__chaintrailCy.nodes(".mark-green").length)) === 3, "all of them are marked at once");
  await foot.getByRole("button", { name: "Gather into one" }).click();
  await settled();
  const gathered = await group("gather:");
  check(/3 addresses\ngathered by you/.test(await page.evaluate((id) => window.__chaintrailCy.getElementById(id).data("label"), gathered)), "the points gathered are one point that says whose doing it is");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await settled();
  check((await ids()).every((id) => !id.startsWith("gather:")), "Undo takes them apart");
  await list.locator(".ends-all input").check();
  await settled();
  check(same(await ids(), three), "the routes ticked again are drawn as before");
  await foot.getByRole("button", { name: "Hide", exact: true }).click();
  await settled();
  const labels = await page.evaluate(() => window.__chaintrailCy.nodes().map((n) => n.data("label")).join("\n"));
  check(/3 points hidden/.test(await words()) && /hidden by you/.test(labels), "points hidden are counted, and the amount is written where it left");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await settled();
  check(!/hidden by you/.test(await page.evaluate(() => window.__chaintrailCy.nodes().map((n) => n.data("label")).join("\n"))), "Undo brings them back");

  // A wallet on their way hidden takes the ticked ends behind it along: before, they stayed drawn
  // with no line to them.
  await list.locator(".ends-all input").check();
  await settled();
  const wallet = await page.evaluate(() => window.__chaintrailCy.edges(".path").targets().filter((n) => n.outgoers("edge.path").length > 0)[0]?.id() ?? null);
  check(wallet !== null, "the ticked routes go through a wallet on the way");
  const boxes = await rows.locator("input:checked").count();
  await page.getByRole("button", { name: "Select several" }).click();
  await page.mouse.click((await at(wallet)).x, (await at(wallet)).y);
  check((await several()) === 1, "that wallet is chosen on the graph");
  await bar.getByRole("button", { name: "Hide" }).click();
  await settled();
  const cutLoose = await page.evaluate(() => window.__chaintrailCy.nodes().filter((n) => n.connectedEdges().length === 0 && !n.isParent()).map((n) => n.id()));
  check(!(await ids()).includes(wallet) && cutLoose.length === 0, `no ticked end is left with no line to it (${cutLoose.length} are)`);
  check(boxes === 3, "three ends had been ticked");

  // ---- "Find in graph" hands its matches over ------------------------------------------------
  await open(WIDE);
  await page.getByRole("textbox", { name: /Find an address/ }).fill("bybit");
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "List them" }).click();
  await page.waitForFunction(() => document.querySelectorAll(".ends-list .ends-row").length === 3);
  check(true, "“List them” opens the list on what was looked for");
  await rows.first().locator("input").focus();
  await page.keyboard.press("ArrowDown");
  check(await rows.nth(1).locator("input").evaluate((x) => x === document.activeElement), "the arrow keys go through the list");
  await page.keyboard.press("Space");
  check(await rows.nth(1).locator("input").isChecked(), "Space ticks a place");
  await rows.nth(2).locator(".ends-name").click();
  await settled();
  check((await rows.count()) === 3 && (await rows.nth(2).getAttribute("class")).includes("here"), "a name pressed chooses its route and the list stays");
  await rows.nth(2).getByRole("button", { name: "Details" }).click();
  check(await page.locator(".side-details .details").isVisible(), "“Details” opens the place's own details");

  // ---- A group opens the list on what is in it -----------------------------------------------
  await open(DEEP);
  const big = await group("bundle:");
  const p = await at(big);
  await page.mouse.click(p.x, p.y);
  await list.locator(".ends-group").waitFor();
  check(/In the group you opened: \d+ addresses/.test(await list.locator(".ends-group").innerText()) && /^18 of 18 places it came from$/.test(await count()), "a group of the graph opens the list on its own places");
  const before = (await ids()).length;
  for (const i of [0, 1, 2]) await rows.nth(i).locator("input").check();
  await settled();
  check((await ids()).length > before && /^18 of 18/.test(await count()), "places are taken out of a group in any order, and its list stays whole");
  await list.getByRole("button", { name: "List every place" }).click();
  check(!/^18 of 18/.test(await count()), "every place is one press away");

  // ---- Several points on the graph itself ----------------------------------------------------
  await open(WIDE);
  const canvas = await page.locator(".canvas").boundingBox();
  const boxAll = async () => {
    await page.mouse.move(canvas.x + canvas.width * 0.5, canvas.y + 8);
    await page.mouse.down();
    await page.mouse.move(canvas.x + canvas.width * 0.7, canvas.y + 200, { steps: 4 });
    await page.mouse.move(canvas.x + canvas.width - 12, canvas.y + canvas.height - 8, { steps: 4 });
    await page.mouse.up();
    await page.waitForTimeout(100);
  };
  const view = () => page.evaluate(() => [window.__chaintrailCy.zoom(), window.__chaintrailCy.pan()]);
  const still = await view();
  await page.keyboard.down("Shift");
  await boxAll();
  await page.keyboard.up("Shift");
  check((await several()) === 3 && /116 points selected/.test(await bar.innerText()), "Shift and a drag choose the points in the box, a group for all it holds");
  check(same(await view(), still), "the view stays where it was");
  const first = (await ids()).find((id) => /^(bc1|1|3)/.test(id) && !id.includes(":"));
  const q = await at(await group("bundle:"));
  await page.mouse.move(q.x, q.y);
  await page.keyboard.down("Shift");
  await page.mouse.click(q.x, q.y);
  await page.keyboard.up("Shift");
  await page.waitForTimeout(100);
  check((await several()) === 2, "Shift and a click takes one out");
  await page.keyboard.press("Escape");
  check((await several()) === 0 && (await bar.count()) === 0, "Escape lets them go");
  await page.getByRole("button", { name: "Select several" }).click();
  check(/Drag a box/.test(await bar.innerText()), "“Select several” says what to do");
  await boxAll();
  check((await several()) === 3 && same(await view(), still), "a plain drag then draws the box");
  await bar.getByRole("button", { name: "Hide" }).click();
  await settled();
  check((await ids()).length === 1 && (await bar.count()) === 0, "all of them are hidden in one press; the start stays");
  await page.locator(".canvas").focus();
  await page.keyboard.press("Control+z");
  await settled();
  check(same(await ids(), opened), "and Ctrl+Z brings them back as they were");
  await page.mouse.click((await at(first ?? opened[0])).x, (await at(first ?? opened[0])).y);
  await page.locator(".canvas").focus();
  await page.keyboard.press("Space");
  check(first === undefined || (await several()) === 1, "Space takes the selected point");
  await page.keyboard.press("Escape");

  // ---- A narrow window -----------------------------------------------------------------------
  await page.setViewportSize({ width: 1024, height: 768 });
  await open(WIDE);
  if (!(await tab("Find and filter").isVisible())) await page.locator(".rail-toggle").first().click();
  await tab("Find and filter").click();
  await list.locator(".ends-all input").check();
  await settled();
  const cut = await page.evaluate(() => {
    const side = document.querySelector(".ends");
    const r = side.getBoundingClientRect();
    return { wide: side.scrollWidth > side.clientWidth + 1, foot: document.querySelector(".ends-foot").getBoundingClientRect().bottom > r.bottom + 1, page: document.documentElement.scrollWidth > window.innerWidth };
  });
  check(!cut.wide && !cut.foot && !cut.page, "at 1024 px nothing in the list is cut and its actions are in sight");

  check(errors.length === 0, `no errors on the page${errors.length ? `: ${errors[0]}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
  if (server.exitCode === null && server.signalCode === null) {
    await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
  }
}
if (failures.length > 0) {
  console.log(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("\nall find-and-filter checks passed");
