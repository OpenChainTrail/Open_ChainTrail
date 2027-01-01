#!/usr/bin/env node
// Browser checks of the tabs as people see them, in mock mode (no network): Story and Graph (and the
// Timeline at Advanced) and none of the parked views (ADR-0186), also where one was chosen before they
// were parked; and the list of a route's transfers, which opens in the Story. Run after
// `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser, openSteps } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4231); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const TRACE = "txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&hops=3";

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
  const errors = [];
  const open = async (level, width, chosen) => {
    const page = await browser.newPage({ viewport: { width, height: 900 } });
    page.on("pageerror", (x) => errors.push(String(x)));
    page.on("console", (m) => {
      if (m.type() === "error") errors.push(m.text());
    });
    await page.addInitScript(
      ([l, v]) => {
        if (location.protocol === "about:" || localStorage.getItem("chaintrail-level")) return;
        localStorage.setItem("chaintrail-level", l);
        if (v) localStorage.setItem("chaintrail-board-view", v);
      },
      [level, chosen],
    );
    await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
    await page.locator("[role=tab], [data-view-switch]").first().waitFor({ timeout: 20000 });
    return page;
  };
  const names = (page) => page.getByRole("tab").allTextContents();
  /** The view on screen: the chosen tab, or without tabs the one the button does not lead to (ADR-0201). */
  const on = (page) =>
    page.evaluate(() => {
      const tab = document.querySelector("[role=tab][aria-selected=true]");
      return tab ? tab.textContent : document.querySelector("[data-view-switch]")?.dataset.viewSwitch === "graph" ? "Story" : "Graph";
    });

  for (const [level, want] of [["standard", ""], ["advanced", "Story,Graph,Timeline"]]) {
    for (const was of ["route", "river", "space"]) {
      const page = await open(level, 1440, was);
      const tabs = (await names(page)).join(",");
      check(tabs === want, `${level}: ${want ? `the tabs are ${want}` : "the answer and the graph alone have no tabs"} (${tabs})`);
      const opened = level === "standard" ? "Story" : "Graph";
      check((await on(page)) === opened, `${level}: a browser that had ${was} chosen opens on the ${opened}`);
      check(!/River|3D|Route map|More views/.test(await page.locator(".workspace").innerText()), `${level}: nothing on the board names a parked view`);
      await page.close();
    }
  }

  for (const width of [1440, 360]) {
    const page = await open("standard", width, null);
    const link = page.getByRole("button", { name: "Every transfer on this route" });
    await openSteps(page);
    await link.click();
    const list = page.locator(".story-transfers");
    await list.locator(".route-table tbody tr").first().waitFor();
    check((await list.locator(".route-table tr[data-edge]").count()) >= 2, `${width} px: the Story opens the list of the route's transfers`);
    check(await list.evaluate((x) => x === document.activeElement), `${width} px: and the focus goes to it`);
    check((await list.locator(".transit-svg").count()) === 0, `${width} px: without the Route map`);
    check(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), `${width} px: it does not widen the page`);
    await page.getByRole("button", { name: "Close the list of transfers" }).click();
    check((await list.count()) === 0, `${width} px: the same button closes it`);
    await openSteps(page);
    await link.click();
    const edge = await list.locator(".route-table tr[data-edge]").first().getAttribute("data-edge");
    await list.locator(".route-pick").first().click();
    await page.waitForFunction(() => window.__chaintrailCy?.edges(":selected").length === 1, null, { timeout: 10000 }).catch(() => {});
    const lit = await page.evaluate(() => window.__chaintrailCy?.edges(":selected").map((x) => x.id()));
    check((await on(page)) === "Graph" && lit?.length === 1, `${width} px: a transfer chosen there is the chosen line of the Graph (${edge}: ${lit})`);
    await page.close();
  }

  {
    const page = await open("advanced", 1440, "graph");
    await page.locator(".lead").first().click();
    await page.locator(".details summary", { hasText: "Times and amounts" }).click();
    await page.getByRole("button", { name: /^Open the route as a list/ }).click({ timeout: 10000 });
    check((await on(page)) === "Story" && (await page.locator(".story-transfers .route-table").count()) === 1, "the details' link opens the same list");
    await page.close();
  }
  // The Export menu is inside the window, each of its buttons in reach.
  for (const level of ["standard", "advanced"])
    for (const width of [1440, 1201, 1024, 900, 512, 360]) {
      const page = await open(level, width, "graph");
      await page.locator(".export-menu > summary").click();
      const out = await page.locator(".export-items button:visible").evaluateAll((els) =>
        els.filter((e) => {
          e.scrollIntoView({ block: "nearest" });
          const r = e.getBoundingClientRect();
          const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
          return r.left < 0 || r.right > innerWidth || !(at === e || e.contains(at));
        }).map((e) => e.textContent),
      );
      check(out.length === 0, `${level}, ${width} px: every button of the Export menu can be pressed (${out.join(", ") || "all"})`);
      await page.close();
    }
  check(errors.length === 0, `no errors in the pages${errors.length ? `: ${errors.join(" | ")}` : ""}`);
  await browser.close();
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
console.log("\nall tab checks passed");
