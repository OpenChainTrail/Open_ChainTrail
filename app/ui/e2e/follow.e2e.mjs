#!/usr/bin/env node
// Browser checks of "Follow from here" (ADR-0074), in mock mode (no network): on a lead's card,
// "Follow from here" runs the next trace and draws it on from that point (its points numbered
// "②", its lines dotted, the legend saying so), lists it under the leads as a section of its own
// with its own leads and facts check, and says on the point's card that it was followed; a lead of
// it shows its card as that trace has it; the board keeps it on reload; Close takes it off; the
// point's menu offers the same; the Excel report prints it as a part of its own after the first
// trace, its rows marked with its number. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4193); // its own port: none of the other scripts uses it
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
  const browser = await launchBrowser();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  await page.addInitScript(() => {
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
    for (let i = 0; i < 60; i++) {
      const moving = await page.evaluate(() => {
        const cy = window.__chaintrailCy;
        return cy.animated() || cy.nodes().some((n) => n.animated());
      });
      if (!moving) break;
      await page.waitForTimeout(50);
    }
    await page.waitForTimeout(200);
  };
  /** The points and lines of followed traces drawn now. */
  const drawn = () =>
    page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const nodes = cy.nodes().filter((n) => /^t\d+~/.test(n.id()));
      return {
        nodes: nodes.length,
        numbered: nodes.filter((n) => String(n.data("label")).startsWith("②")).length,
        dotted: cy.edges(".followed").filter((e) => e.style("line-style") === "dashed").length,
      };
    });

  await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await settled();
  const before = await page.evaluate(() => window.__chaintrailCy.nodes().length);

  // ---- A lead whose card offers "Follow from here" ----------------------------------------------
  const follow = page.locator(".details [data-act=follow]");
  const rows = page.locator(".side-scroll li.lead");
  const count = await rows.count();
  let found = false;
  // At the Advanced level a lead's details stand in place of the list.
  const list = async () => {
    const back = page.getByRole("button", { name: "Back to results" });
    if (await back.isVisible()) await back.click();
  };
  let from = 0;
  for (let i = 0; i < count && !found; i++) {
    await list();
    await rows.nth(i).click();
    await page.waitForTimeout(150);
    found = await follow.isVisible();
    from = i;
  }
  check(found, "a lead's card offers “Follow from here”");
  const title = (await page.locator(".details h2").first().textContent()) ?? "";
  await follow.click();
  const section = page.locator(".followed").first();
  await section.waitFor({ timeout: 10000 });
  check(/^Trace 2, followed from /.test((await section.locator("h3").textContent()) ?? ""), "the followed trace is a section of its own: “Trace 2, followed from …”");
  await section.locator("li.lead").first().waitFor({ timeout: 15000 });
  await settled();
  const d = await drawn();
  // The point it was followed from: where its dotted lines start.
  const pointId = await page.evaluate(() =>
    window.__chaintrailCy
      .edges(".followed")
      .map((e) => e.source().id())
      .find((id) => !/^t\d+~/.test(id)) ?? null,
  );
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, "follow-graph.png") });
  check(d.nodes > 0 && (await page.evaluate(() => window.__chaintrailCy.nodes().length)) > before, `its points are drawn on from the point (${d.nodes} points)`);
  check(d.numbered >= 1 && d.numbered < d.nodes, "its number, ②, stands where it begins, not on every name");
  check(d.dotted > 0, `its lines are drawn dotted (${d.dotted} lines)`);
  check(/a trace you followed on from a point/.test((await page.locator(".legend").textContent()) ?? ""), "the legend says what the dotted lines are");
  check(await section.getByRole("button", { name: "Check secondary source" }).isVisible(), "it can be checked against a second source on its own");
  check(await section.getByRole("link", { name: "Open its page" }).isVisible(), "it links its own page");
  await rows.nth(from).click();
  await page.locator(".details").first().waitFor();
  check(/Followed on by you: trace 2/.test((await page.locator(".details").first().textContent()) ?? ""), `the card of the point it came from (${title.slice(0, 30)}) says it was followed`);
  check(!(await follow.isVisible()), "the point is not offered to follow twice");

  // ---- A lead of the followed trace: its card as that trace has it --------------------------------
  await list();
  await section.locator("li.lead").first().click();
  await page.waitForTimeout(300);
  check(/In trace 2, followed on by you from /.test((await page.locator(".side-details").textContent()) ?? ""), "a followed lead's card says which trace it is in");
  const lit = await page.evaluate(() => window.__chaintrailCy.elements(".path").filter((e) => /^t2~/.test(e.id())).length);
  check(lit > 0, "its route is drawn through the followed trace");

  // ---- Undone and done again as a step of the person's ----------------------------------------------
  const off = async (what) => {
    await page.waitForFunction(() => !document.querySelector(".followed"), null, { timeout: 5000 }).catch(() => {});
    await settled();
    check((await page.locator(".followed").count()) === 0 && (await drawn()).nodes === 0, `${what} takes the followed trace off the graph and the list`);
  };
  const back = async (what) => {
    await list();
    await page.locator(".followed li.lead").first().waitFor({ timeout: 15000 }).catch(() => {});
    await settled();
    check((await drawn()).nodes === d.nodes && /^Trace 2, /.test((await page.locator(".followed h3").first().textContent().catch(() => "")) ?? ""), `${what} puts it back whole, still trace 2`);
  };
  await list();
  await page.keyboard.press("Control+z");
  await off("Ctrl+Z");
  await page.keyboard.press("Control+Shift+z");
  await back("Ctrl+Shift+Z");
  await page.locator(".followed").first().getByRole("button", { name: "Close" }).click();
  await off("Close");
  await page.keyboard.press("Control+z");
  await back("Ctrl+Z after Close");

  // ---- Kept with the board on reload -------------------------------------------------------------
  await page.waitForTimeout(500);
  await page.reload();
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await page.locator(".followed li.lead").first().waitFor({ timeout: 15000 });
  await settled();
  check((await drawn()).nodes === d.nodes, "on reload the followed trace is drawn again");

  // ---- The Excel report prints it as a part of its own ---------------------------------------------
  await page.locator(".export-menu > summary").click();
  const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 30000 }), page.getByRole("button", { name: "Save report (Excel)" }).click()]);
  const xml = (await readFile(await dl.path())).toString("utf8");
  check(/Trace 2: followed from .{1,80} by the person making this report/.test(xml), "the Excel report prints it as its own part, as the person's step");
  check(xml.includes("followed on from its points by the person making this report"), "the report's first sheet says traces were followed from it");

  // ---- Close, and the point's menu ---------------------------------------------------------------
  await page.locator(".followed").first().getByRole("button", { name: "Close" }).click();
  await settled();
  check((await page.locator(".followed").count()) === 0 && (await drawn()).nodes === 0, "Close takes it off the graph and the list");
  if (pointId) {
    const at = await page.evaluate((id) => {
      const cy = window.__chaintrailCy;
      const n = cy.getElementById(id);
      cy.center(n);
      const box = cy.container().getBoundingClientRect();
      const p = n.renderedPosition();
      return { x: box.left + p.x, y: box.top + p.y };
    }, pointId);
    await page.mouse.click(at.x, at.y, { button: "right" });
    const menu = page.getByRole("menu");
    await menu.waitFor({ timeout: 3000 });
    const item = menu.getByRole("menuitem", { name: "Follow from here, on this board", exact: true });
    check(await item.isVisible(), "the point's menu offers “Follow from here”");
    await item.click();
    await page.locator(".followed li.lead").first().waitFor({ timeout: 15000 });
    check(/^Trace 3, followed from /.test((await page.locator(".followed h3").first().textContent()) ?? ""), "followed again from the menu, it is the next trace: trace 3");
  } else check(false, "the followed point was selected on the graph");

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} follow check(s) failed`);
  process.exit(1);
}
console.log("\nall follow checks passed");
