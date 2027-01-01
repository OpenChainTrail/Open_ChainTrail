#!/usr/bin/env node
// Browser checks of the board's overview and of dragging into findings, in mock mode (no
// network): the overview shows in the graph's corner once part of the graph is out of view, a
// click on it moves the view there, and "Overview" turns it off (remembered); with a case
// open, a lead, a transfer of the route table and a point of the graph are dragged onto the
// findings tray: into a new finding, then into that finding, each record once; the point goes
// back where it was; the case page lists the finding with its records. Run after
// `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4191);
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const TRACE = `txid=${TXID}&vout=1&dir=forward&hops=6`;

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
  const browser = await launchBrowser({ parked: true });
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await page.addInitScript(() => {
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const graph = () =>
    page.evaluate(() => {
      const cy = window.__chaintrailCy;
      return { zoom: cy.zoom(), x: cy.pan().x, y: cy.pan().y, moving: cy.animated() || cy.nodes().some((n) => n.animated()) };
    });
  // A browser drag: the tray appears once it starts, so the target is found on the way.
  const dragOnto = async (source, target) => {
    // To the middle of its pane: clear of the note at the foot of the board.
    await source.evaluate((e) => e.scrollIntoView({ block: "center" }));
    const from = await source.boundingBox();
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
    await page.mouse.down();
    await page.mouse.move(from.x + from.width / 2 + 10, from.y + from.height / 2 + 10, { steps: 3 });
    const t = page.locator(target);
    await t.waitFor({ timeout: 3000 });
    const to = await t.boundingBox();
    await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 6 });
    await page.mouse.up();
  };
  const settled = async () => {
    // The graph is a chunk of its own, loaded when the board first shows: it can come after the summary.
    await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
    for (let i = 0; i < 60 && (await graph()).moving; i++) await page.waitForTimeout(50);
    await page.waitForTimeout(150);
  };

  // ---- The overview -----------------------------------------------------------------------
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await settled();
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  await settled();
  check(await page.locator(".minimap").isHidden(), "no overview while the whole graph is in view");
  // Closer in, at the start: part of the graph is out of view, and a corner has no point under it
  // (where every corner has one the overview is not drawn; where they lie turns on the font's widths).
  await page.evaluate(() => {
    const cy = window.__chaintrailCy;
    cy.zoom(2.5);
    cy.center(cy.nodes(".seed"));
  });
  await page.waitForSelector(".minimap:not([hidden])", { timeout: 3000 });
  check(true, "the overview shows once part of the graph is out of view");
  const box = await page.locator(".minimap canvas").boundingBox();
  const before = await graph();
  await page.mouse.click(box.x + 12, box.y + box.height / 2);
  await page.waitForTimeout(100);
  const after = await graph();
  check(Math.abs(after.x - before.x) > 20 && Math.abs(after.zoom - before.zoom) < 1e-6, "a click on the overview moves the view there, at the same zoom");
  const drawn = await page.evaluate(() => {
    const c = document.querySelector(".minimap canvas");
    const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let inked = 0;
    for (let i = 3; i < d.length; i += 4) if (d[i] > 0) inked++;
    return inked;
  });
  check(drawn > 200, "the overview draws the graph and the view's frame");
  await page.getByLabel("Overview").uncheck();
  check((await page.locator(".minimap").count()) === 0, "“Overview” turns it off");
  check(await page.evaluate(() => JSON.parse(localStorage.getItem("chaintrail-layout") ?? "{}").minimap === false), "and that is remembered");
  await page.getByLabel("Overview").check();
  await page.waitForSelector(".minimap:not([hidden])", { timeout: 3000 });

  // ---- Dragging into findings ---------------------------------------------------------------
  // No case open: nothing to drag a lead into.
  check((await page.locator(".lead[draggable=true]").count()) === 0, "with no case open, leads are not dragged");
  await page.getByRole("button", { name: "Save to case…" }).click();
  await page.getByLabel("Name of the new case").fill("Board drag case");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await page.waitForSelector("text=Saved in case", { timeout: 5000 });
  // The saved trace, from the case page.
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Board drag case/ }).first().click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  await page.locator(".case-trace a").first().click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  await settled();

  // A lead onto "New finding".
  const lead = page.locator(".lead[draggable=true]").first();
  check(await lead.isVisible(), "with a case open, a lead can be dragged");
  await dragOnto(lead, ".tray-target.new");
  const note = page.locator(".tray-note");
  await note.waitFor({ timeout: 5000 });
  const noteText = (await note.textContent()) ?? "";
  check(/Added lead 1 .*as a new finding, f1/.test(noteText), `a lead dropped on “New finding” makes one (${noteText.slice(0, 80)})`);
  check(await page.locator(".findings-tray").isHidden(), "the tray goes once the drop is done");

  // A point of the graph onto that finding: Cytoscape's own drag, by the mouse.
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  await settled();
  const point = await page.evaluate(() => {
    const cy = window.__chaintrailCy;
    const n = cy.nodes(".seed").first();
    const r = n.renderedPosition();
    const box = cy.container().getBoundingClientRect();
    return { id: n.id(), x: box.left + r.x, y: box.top + r.y, pos: { ...n.position() } };
  });
  await page.mouse.move(point.x, point.y);
  await page.mouse.down();
  await page.mouse.move(point.x + 30, point.y + 20, { steps: 4 });
  const tray = page.locator(".findings-tray");
  await tray.waitFor({ timeout: 3000 });
  check((await tray.textContent())?.includes("Board drag case"), "dragging a point of the graph opens the tray, naming the case");
  const target = await page.locator('.tray-target[data-drop-finding="f1"]').boundingBox();
  await page.mouse.move(target.x + target.width / 2, target.y + target.height / 2, { steps: 8 });
  check((await page.locator('.tray-target[data-drop-finding="f1"]').getAttribute("class"))?.includes("over"), "the finding under the pointer is marked");
  await page.mouse.up();
  await note.waitFor({ timeout: 5000 });
  await page.waitForFunction(() => document.querySelector(".tray-note")?.textContent?.includes("to finding f1"), null, { timeout: 5000 });
  check(true, "a point dropped on a finding is added to it");
  const back = await page.evaluate((id) => ({ ...window.__chaintrailCy.getElementById(id).position() }), point.id);
  check(Math.abs(back.x - point.pos.x) < 0.5 && Math.abs(back.y - point.pos.y) < 0.5, "and the point goes back where it was");

  // A transfer of the route table onto the same finding.
  await page.getByRole("tab", { name: "Route" }).click();
  const row = page.locator(".route-view tr[draggable=true]").first();
  await row.waitFor({ timeout: 5000 });
  await dragOnto(row, '.tray-target[data-drop-finding="f1"]');
  await page.waitForFunction(() => /Added transaction .* to finding f1/.test(document.querySelector(".tray-note")?.textContent ?? ""), null, { timeout: 5000 });
  check(true, "a transfer of the route table is added to the finding");
  // The same lead again: nothing is added twice.
  await page.getByRole("tab", { name: "Graph" }).click();
  await dragOnto(page.locator(".lead[draggable=true]").first(), '.tray-target[data-drop-finding="f1"]');
  await page.waitForTimeout(500);

  // The case page: one finding, each record once.
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Board drag case/ }).first().click();
  await page.waitForSelector(".finding", { timeout: 5000 });
  const records = await page.locator(".finding").first().locator(".record-list li").allTextContents();
  check((await page.locator(".finding").count()) === 1, "the case has the one finding");
  check(
    records.some((r) => r.startsWith("Lead 1")) && records.some((r) => r.startsWith("Address")) && records.some((r) => r.startsWith("Transaction")),
    `it lists the lead, the addresses and the transaction (${records.length} records)`,
  );
  check(new Set(records).size === records.length, "each record once");
  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
  // The preview server holds its port until it has exited: wait for that (at most 10 s), so a
  // script run next never finds the port taken.
  if (server.exitCode === null && server.signalCode === null) {
    await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
  }
}
if (failures.length > 0) {
  console.log(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("\nall board checks passed");
