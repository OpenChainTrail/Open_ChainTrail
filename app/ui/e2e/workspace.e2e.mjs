#!/usr/bin/env node
// Browser checks of the graph workspace (ADR-0073), in mock mode (no network): a right-click on a
// point of the Graph opens its menu; "Hide what follows it" hides its onward branch and says so on
// the point, Undo and Redo walk it back and forth, "Show everything" brings it all back; a mark
// rings the point and is said on its card and in the bar; the menu key opens the menu of the
// selected point, the arrows move through it and Escape gives the focus back; "Highlight its
// route" lights its routes from the start; "Show only its routes" keeps only those; a pin stays;
// the marks and a point put somewhere are kept on reload; Find takes an amount; the 3D view shows
// the same marks, leaves out what is hidden and opens the same menu on a right-click; a long press
// opens the menu on a touch screen, in both views, and a tap shows the point's bar there. The bar has
// the menu's own actions, stands clear of its point, moves with it and is reached by the Tab key. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4192); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const TRACE = `txid=${TXID}&vout=1&dir=forward&hops=6`;
const EXCHANGE_10 =
  "chain=ethereum&hash=0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b&to=0x8bb65fb263585d04a139d4213cc6a96637fd1fc5&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&hops=3";
const SOFTWARE_GL = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"];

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
  const browser = await launchBrowser({ parked: true, args: SOFTWARE_GL });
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
  const nodes = () => page.evaluate(() => window.__chaintrailCy.nodes().length);
  /** A drawn point that is not the start, a group or a run, with lines on from it: its id and place. */
  const pointWithBranch = () =>
    page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const n = cy
        .nodes()
        .filter((x) => !x.hasClass("seed") && !/^(group|chain):/.test(x.id()) && x.outgoers("edge").filter((e) => !e.isLoop()).length > 0)
        .sort((a, b) => b.outgoers("node").length - a.outgoers("node").length)[0];
      cy.center(n);
      const box = cy.container().getBoundingClientRect();
      const p = n.renderedPosition();
      return { id: n.id(), x: box.left + p.x, y: box.top + p.y };
    });
  /** Where a point is on screen, brought to the middle of the graph first (a change may move the view). */
  const at = async (id) => {
    await settled();
    await page.evaluate((id) => void window.__chaintrailCy.center(window.__chaintrailCy.getElementById(id)), id);
    // The bar beside a point goes with it a frame later: until then it may lie under the click.
    await page.waitForTimeout(150);
    return page.evaluate((id) => {
      const cy = window.__chaintrailCy;
      const n = cy.getElementById(id);
      const box = cy.container().getBoundingClientRect();
      const p = n.renderedPosition();
      return { x: box.left + p.x, y: box.top + p.y };
    }, id);
  };
  const menu = page.getByRole("menu");
  const openMenuAt = async (p) => {
    await page.mouse.click(p.x, p.y, { button: "right" });
    await menu.waitFor({ timeout: 3000 });
  };
  const item = (name) => menu.getByRole("menuitem", { name, exact: true });

  await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await settled();
  const all = await nodes();
  const target = await pointWithBranch();
  await page.waitForTimeout(400);

  // ---- The menu on a right-click ---------------------------------------------------------------
  await openMenuAt(await at(target.id));
  check(true, "a right-click on a point opens its menu");
  const names = await menu.locator("[role^=menuitem]").allTextContents();
  check(
    ["Highlight its route", "Show only its routes", "Hide what follows it", "Pin it here", "Mark red", "Copy the address"].every((x) => names.includes(x)),
    `it offers the workspace's actions (${names.join(", ")})`,
  );
  check(await menu.locator("[role^=menuitem]").first().evaluate((e) => e === document.activeElement), "the first item has the focus");
  check(/^What to do with /.test((await menu.getAttribute("aria-label")) ?? ""), "the menu is named for the point");

  // ---- The bar beside a point: its menu's first actions, without a right-click -----------------------
  const menuActions = await menu.locator("[data-action]").evaluateAll((els) => els.map((e) => [e.dataset.action, (e.textContent ?? "").trim()]));
  await page.keyboard.press("Escape");
  const bar = page.getByRole("toolbar", { name: /^What to do with / });
  const graphTop = await page.locator(".canvas").boundingBox();
  await page.mouse.move(graphTop.x + 4, graphTop.y + 4);
  await page.locator(".canvas").focus();
  await page.keyboard.press("Escape");
  const still = await at(target.id);
  await page.waitForTimeout(500);
  check((await bar.count()) === 0, "with nothing chosen or pointed at there is no bar");
  await page.mouse.move(still.x, still.y);
  await bar.waitFor({ timeout: 3000 });
  await page.waitForTimeout(300);
  const barActions = await bar.locator("[data-action]").evaluateAll((els) => els.map((e) => [e.dataset.action, e.getAttribute("aria-label") ?? ""]));
  check(
    barActions.length >= 4 &&
      barActions.every(([a, name]) => a === "more" || menuActions.some(([m, words]) => m === a && (a === "mark" || words === name))),
    `pointing at a point shows its menu's main actions, by the menu's own names (${barActions.map(([a]) => a).join(", ")})`,
  );
  const covered = () =>
    page.evaluate(() => {
      const el = document.querySelector(".point-bar");
      const cy = window.__chaintrailCy;
      const c = cy.container().getBoundingClientRect();
      const b = el.getBoundingClientRect();
      const n = cy.getElementById(el.dataset.id);
      const own = n.renderedBoundingBox({ includeLabels: true, includeOverlays: false });
      const w = Math.min(b.right - c.left, own.x2) - Math.max(b.left - c.left, own.x1);
      const h = Math.min(b.bottom - c.top, own.y2) - Math.max(b.top - c.top, own.y1);
      // How far it is from the point with its name (w and h are negative where they do not meet).
      return { on: w > 1 && h > 1, away: Math.round(Math.max(-w, -h)), left: b.left, top: b.top, inside: b.left >= c.left && b.right <= c.right && b.top >= c.top && b.bottom <= c.bottom };
    });
  const stands = await covered();
  check(!stands.on && stands.inside, "it stands beside the point, over neither it nor its name, inside the graph");
  await page.mouse.click(still.x, still.y);
  await settled();
  await page.waitForTimeout(300);
  const beforePan = await covered();
  await page.evaluate(() => void window.__chaintrailCy.panBy({ x: -60, y: 30 }));
  await page.waitForTimeout(300);
  const afterPan = await covered();
  check(
    !afterPan.on && afterPan.inside && afterPan.away <= 34 && Math.hypot(afterPan.left - beforePan.left, afterPan.top - beforePan.top) > 20,
    `it goes with its point when the graph is moved (${afterPan.away} pixels from it)`,
  );
  // The keyboard: one stop after the graph, arrows between its buttons, Escape back.
  await page.locator(".canvas").focus();
  await page.keyboard.press("Tab");
  check(await bar.evaluate((e) => e.contains(document.activeElement)), "the Tab key goes from the graph to the chosen point's bar");
  await page.keyboard.press("End");
  check(await page.evaluate(() => document.activeElement?.dataset.action === "more"), "the arrows, Home and End move through it");
  await page.keyboard.press("Enter");
  await menu.waitFor({ timeout: 3000 });
  check(true, "More opens the point's whole menu");
  await page.keyboard.press("Escape");
  await page.locator('.point-bar [data-action="mark"]').focus();
  await page.keyboard.press("Escape");
  check(await page.evaluate(() => document.activeElement?.classList.contains("canvas")), "Escape in the bar goes back to the graph");
  // A small + on every point whose trace can be followed further, and on no other.
  const plus = await page.evaluate(() => [...document.querySelectorAll(".follow-mark")].map((e) => ({ id: e.dataset.id, w: e.offsetWidth, h: e.offsetHeight })));
  check(plus.length > 0 && plus.every((p) => p.w >= 24 && p.h >= 24), `points that can be followed carry a + (${plus.length}), a target of 24 pixels`);
  for (const p of plus.slice(0, 1)) {
    const where = await at(p.id);
    await page.waitForTimeout(300);
    await page.mouse.move(where.x, where.y);
    await page.waitForTimeout(400);
    check((await page.locator(`.point-bar[data-id="${p.id}"] [data-action="follow"]`).count()) === 1, "and the bar of such a point has Follow");
  }
  await openMenuAt(await at(target.id));

  // ---- Hide what follows it, then undo and redo ---------------------------------------------------
  await item("Hide what follows it").click();
  await settled();
  const hidden = await nodes();
  check(hidden < all, `what follows the point is hidden (${all} → ${hidden} points drawn)`);
  check(/\n\+[\d,.]+ \S+( equivalent)? hidden by you$/.test(await page.evaluate((id) => window.__chaintrailCy.getElementById(id).data("label"), target.id)), "the point says how much of what moved on is hidden by you");
  check(/hidden by you/.test((await page.locator(".view-note").textContent()) ?? ""), "the note over the graph counts the points hidden by you");
  check(/1 branch hidden/.test((await page.locator(".workspace-bar").textContent()) ?? ""), "the bar says a branch is hidden");
  // At once, wherever the press on the menu left the focus: no click on the graph first.
  await page.keyboard.press("Control+z");
  await settled();
  check((await nodes()) === all, `Ctrl+Z brings it back (the focus was on ${await page.evaluate(() => document.activeElement?.className || document.activeElement?.tagName)})`);
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await settled();
  check((await nodes()) === hidden, "Redo hides it again");
  await page.getByRole("button", { name: "Show everything" }).click();
  await settled();
  check((await nodes()) === all, "Show everything draws every point again");

  // ---- A mark ----------------------------------------------------------------------------------
  await openMenuAt(await at(target.id));
  await menu.getByRole("menuitemradio", { name: "Mark red" }).click();
  await page.waitForTimeout(200);
  check(await page.evaluate((id) => window.__chaintrailCy.getElementById(id).hasClass("mark-red"), target.id), "Mark red rings the point");
  const here = await at(target.id);
  await page.mouse.click(here.x, here.y);
  await page.waitForTimeout(300);
  check(/Marked red by you/.test((await page.locator("aside.side").textContent()) ?? ""), "its card says it is marked red by you");
  check(/Your marks:\s*red 1/.test((await page.locator(".workspace-bar").textContent()) ?? ""), "the bar counts the marks by colour, in words");
  await openMenuAt(await at(target.id));
  check((await menu.getByRole("menuitemradio", { name: "Mark red" }).getAttribute("aria-checked")) === "true", "the menu shows the mark chosen");
  check((await item("Remove the mark").count()) === 1, "and offers to remove it");

  // ---- The keyboard ------------------------------------------------------------------------------
  await page.keyboard.press("ArrowDown");
  check(await menu.locator("[role^=menuitem]").nth(1).evaluate((e) => e === document.activeElement), "the arrow keys move through the menu");
  await page.keyboard.press("Escape");
  check((await menu.count()) === 0, "Escape closes it");
  // The menu key acts on the selected point (chosen by the click above).
  await page.locator(".canvas").focus();
  await page.keyboard.press("Shift+F10");
  await menu.waitFor({ timeout: 3000 });
  check(true, "Shift+F10 opens the menu of the selected point");
  await page.keyboard.press("Escape");
  check(await page.locator(".canvas").evaluate((e) => e === document.activeElement), "and the focus goes back to the graph");

  // ---- Highlight its route; show only its routes; pin it ---------------------------------------------
  await openMenuAt(await at(target.id));
  await item("Highlight its route").click();
  await page.waitForTimeout(300);
  const lit = await page.evaluate((id) => {
    const cy = window.__chaintrailCy;
    return { point: cy.getElementById(id).hasClass("path"), start: cy.nodes(".seed").some((n) => n.hasClass("path")), dim: cy.elements(".dim").length };
  }, target.id);
  check(lit.point && lit.start && lit.dim > 0, "Highlight its route lights the routes from the start to it, the rest dimmed");
  await openMenuAt(await at(target.id));
  check((await item("Stop highlighting its route").count()) === 1, "the menu then offers to stop it");
  await item("Show only its routes").click();
  await settled();
  const only = await nodes();
  check(only < all && only > 1, `Show only its routes keeps its routes (${only} of ${all} points)`);
  await page.getByRole("button", { name: "Show everything" }).click();
  await settled();
  check((await nodes()) === all, "Show everything again");
  await openMenuAt(await at(target.id));
  await item("Pin it here").click();
  check(await page.evaluate((id) => window.__chaintrailCy.getElementById(id).hasClass("pinned"), target.id), "Pin it here pins it");
  await openMenuAt(await at(target.id));
  check((await item("Unpin it").count()) === 1, "and the menu then offers to unpin it");
  await page.keyboard.press("Escape");
  // A point dragged somewhere of the person's own stays there, also after a reload (below).
  const grab = await at(target.id);
  await page.mouse.move(grab.x, grab.y);
  await page.mouse.down();
  await page.mouse.move(grab.x + 40, grab.y + 70, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  const put = await page.evaluate((id) => ({ ...window.__chaintrailCy.getElementById(id).position() }), target.id);
  // A click beside the menu closes it.
  await openMenuAt(await at(target.id));
  await page.mouse.click(30, 450);
  check((await menu.count()) === 0, "a click beside the menu closes it");

  // ---- Kept with the view ------------------------------------------------------------------------
  await page.waitForTimeout(600);
  await page.reload();
  await page.waitForSelector(".board .canvas", { timeout: 30000 });
  await settled();
  check(await page.evaluate((id) => window.__chaintrailCy.getElementById(id).hasClass("mark-red"), target.id), "the mark is kept with the view (reload)");
  const back = await page.evaluate((id) => {
    const n = window.__chaintrailCy.getElementById(id);
    return { ...n.position(), pinned: n.hasClass("pinned") };
  }, target.id);
  check(back.pinned && Math.abs(back.x - put.x) < 1 && Math.abs(back.y - put.y) < 1, "a point put in a place of the person's own is there again after a reload");

  // ---- Find by an amount ----------------------------------------------------------------------------
  const amountShown = await page.evaluate(() => {
    const n = window.__chaintrailCy
      .nodes()
      .filter((x) => !x.hasClass("seed") && /\d\.\d/.test(String(x.data("label"))))
      .sort((a, b) => b.data("size") - a.data("size"))[0];
    const m = /(\d[\d,]*)\.(\d)/.exec(String(n.data("label")));
    return `${m[1]}.${m[2]}`;
  });
  await page.getByLabel("Find an address, transaction, label or amount in this graph").fill(amountShown);
  await page.keyboard.press("Enter");
  await page.waitForTimeout(800);
  const foundCard = (await page.locator("aside.side").textContent()) ?? "";
  check(
    (await page.evaluate(() => window.__chaintrailCy.$(":selected").length)) === 1 && foundCard.replace(/\s/g, "").includes(amountShown),
    `Find takes an amount ("${amountShown}") and chooses a point that moved an amount beginning with it`,
  );

  // ---- The 3D view -------------------------------------------------------------------------------
  await openMenuAt(await at(target.id));
  await item("Hide what follows it").click();
  await settled();
  await page.getByRole("tab", { name: "3D", exact: true }).click();
  await page.locator(".scene-canvas").waitFor();
  await page.locator(".scene-name", { hasText: "Start" }).first().waitFor();
  await page.waitForTimeout(500);
  check((await page.locator(".scene-name[data-mark=red]").count()) === 1, "the 3D view names the marked point with its mark");
  check(/1 branch hidden/.test((await page.locator(".workspace-bar").textContent()) ?? ""), "the same bar shows over the 3D view");
  const motion = page.getByRole("button", { name: "Stop motion" });
  if (await motion.count()) await motion.click();
  await page.waitForTimeout(300);
  const named = await page.evaluate(() => {
    const el = [...document.querySelectorAll(".scene-name:not(.scene-guide)")].find((e) => e.style.display !== "none" && !/^Start/.test(e.textContent ?? ""));
    const r = el.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: el.classList.contains("below") ? r.top - 16 : r.bottom + 16 };
  });
  await page.mouse.click(named.x, named.y, { button: "right" });
  await menu.waitFor({ timeout: 3000 });
  const spaceNames = await menu.locator("[role^=menuitem]").allTextContents();
  check(spaceNames.includes("Fly to it") && spaceNames.includes("Mark red") && !spaceNames.includes("Pin it here"), "a right-click on a point of the 3D view opens its menu, with Fly to it");
  await page.keyboard.press("Escape");
  // One search for both views: found in the 3D view, the point is chosen and named.
  await page.getByLabel("Find an address, transaction, label or amount in this 3D view").fill("3EYkxQSUv2Kc");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(1500);
  check(/3EYkxQSU/.test((await page.locator("aside.side").textContent()) ?? ""), "Find in 3D chooses the point found");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  check(!/branch hidden/.test((await page.locator(".workspace-bar").textContent()) ?? ""), "Undo works from the 3D view too");

  // ---- A long press on a touch screen --------------------------------------------------------------
  const touch = await browser.newContext({ viewport: { width: 1280, height: 800 }, hasTouch: true });
  await touch.addInitScript(() => {
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  const tp = await touch.newPage();
  tp.on("pageerror", (e) => errors.push(String(e)));
  const cdp = await touch.newCDPSession(tp);
  const press = async (p, ms = 800) => {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: p.x, y: p.y }] });
    await tp.waitForTimeout(ms);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  };
  await tp.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await tp.waitForSelector(".summary-amount", { timeout: 30000 });
  await tp.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  await tp.waitForTimeout(1500);
  const touchMenu = tp.getByRole("menu");
  const spot = await tp.evaluate((id) => {
    const cy = window.__chaintrailCy;
    cy.$(":selected").unselect();
    const n = cy.getElementById(id);
    cy.center(n);
    const box = cy.container().getBoundingClientRect();
    const p = n.renderedPosition();
    return { x: box.left + p.x, y: box.top + p.y };
  }, target.id);
  await tp.waitForTimeout(400);
  await press(spot);
  await touchMenu.waitFor({ timeout: 3000 }).catch(() => {});
  check((await touchMenu.count()) === 1, "a long press on a point of the graph opens its menu on a touch screen");
  check((await tp.evaluate((id) => window.__chaintrailCy.getElementById(id).selected(), target.id)) === false, "and lifting the finger does not choose the point");
  await tp.keyboard.press("Escape");
  await press(spot, 60);
  await tp.locator(".point-bar").waitFor({ timeout: 3000 }).catch(() => {});
  const tapped = await tp.locator(".point-bar button, .point-bar a").evaluateAll((els) => els.map((e) => e.offsetHeight));
  check(tapped.length >= 4 && Math.min(...tapped) >= 36, `a tap on a point shows its bar, its buttons large enough for a finger (${Math.min(...tapped)} pixels)`);
  await tp.getByRole("tab", { name: "3D", exact: true }).click();
  await tp.locator(".scene-canvas").waitFor();
  await tp.locator(".scene-name", { hasText: "Start" }).first().waitFor();
  const tmotion = tp.getByRole("button", { name: "Stop motion" });
  if (await tmotion.count()) await tmotion.click();
  await tp.waitForTimeout(500);
  const spot3 = await tp.evaluate(() => {
    const el = [...document.querySelectorAll(".scene-name:not(.scene-guide)")].find((e) => e.style.display !== "none" && !/^Start/.test(e.textContent ?? ""));
    const r = el.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: el.classList.contains("below") ? r.top - 16 : r.bottom + 16 };
  });
  await press(spot3);
  await touchMenu.waitFor({ timeout: 3000 }).catch(() => {});
  check((await touchMenu.getByRole("menuitem", { name: "Fly to it", exact: true }).count()) === 1, "a long press on a point of the 3D view opens its menu too");
  await touch.close();

  // ---- A click on the lit route leaves the drawing where it is ---------------------------------
  for (const [name, trace] of [
    ["Colonial", TRACE],
    ["Exchange 10", EXCHANGE_10],
  ]) {
    const p = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await p.goto(`${BASE}/?mock=1&debug=1#/trace?${trace}&run=1`);
    await p.getByRole("tab", { name: "Graph" }).click();
    await p.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
    await p.waitForTimeout(1500);
    /** The first point after the start on the lit route, and where every point stands on screen. */
    const look = () =>
      p.evaluate(() => {
        const cy = window.__chaintrailCy;
        const box = cy.container().getBoundingClientRect();
        const stand = cy.nodes().map((n) => [n.id(), box.left + n.renderedPosition().x, box.top + n.renderedPosition().y]);
        const lit = cy.edges(".path").length > 0 ? ".path" : "";
        const first = cy.nodes(".seed").outgoers(`edge${lit}`).max((e) => e.data("width")).ele.target().id();
        return { stand, first: stand.find(([id]) => id === first), lit: cy.edges(".path").length, bar: document.querySelectorAll(".details-panel, .details").length };
      });
    const before = await look();
    await p.mouse.click(before.first[1], before.first[2]);
    await p.waitForTimeout(1200);
    const after = await look();
    const moved = Math.max(...before.stand.map(([id, x, y]) => {
      const now = after.stand.find((n) => n[0] === id);
      return now ? Math.hypot(now[1] - x, now[2] - y) : Infinity;
    }));
    const chosen = await p.evaluate((id) => window.__chaintrailCy.getElementById(id).selected() || window.__chaintrailCy.getElementById(id).hasClass("chosen"), before.first[0]);
    check(moved < 2, `${name}: a click on a point of the route moves nothing (${Math.round(moved)} px)`);
    check(chosen && after.bar > 0 && after.lit === before.lit, `${name}: the point is chosen, its details open and its route stays lit`);
    await p.close();
  }

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.join(" | ")}` : ""}`);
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
console.log("\nall workspace checks passed");
