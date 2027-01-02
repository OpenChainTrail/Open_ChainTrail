#!/usr/bin/env node
// Browser checks of what the trace graph prints, on every demo trace, in mock mode (no network):
// at 1440, 1280 and 1024 px, at Standard and Advanced, at least so many amounts, names and
// labelled names are drawn, none under 12 px, and "(n tx)" on every line that stands for several
// transfers. The numbers are fixed: a change of the layout that prints less fails here. Then what
// stands over the graph: the overview clear of the chosen point, "Mark" with the colours alone, an
// end too busy to follow, a hidden branch's caption whole; and the River and 3D tabs of a trace of
// one step at Advanced, and the River's names.
// Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser, showView } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4197);
const BASE = `http://127.0.0.1:${PORT}`;
const SIZES = { 1440: 900, 1280: 800, 1024: 768 };
const USDT_TRON = "&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const MADE_UP = "chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7";
const MADE_UP_TRON = `chain=tron&hash=26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13&to=TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy${USDT_TRON}`;
const QASSAM = `chain=tron&hash=06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23&to=TL192dbA29m2pyaug7m7gHCurzGbzFnLEx&dir=forward${USDT_TRON}&hops=3&addrs=20`;
const SDNY = `chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&dir=backward${USDT_TRON}&hops=3&addrs=20`;

/** The least each trace prints: amounts (on the lines, or under the names where the graph is too
 * small for its own captions), names, and names a label gives, at 1440, 1280 and 1024 px; a fourth
 * number is the least size of its captions in px, where that is more than 12. */
const TRACES = [
  ["Colonial Pipeline", "txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&dir=forward&vout=1&hops=2", [5, 6, 5], [5, 6, 5], [5, 6, 5]],
  ["Colonial Pipeline, one step further", "txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&dir=forward&vout=1&hops=3", [6, 7, 5], [6, 7, 5], [6, 7, 5]],
  ["Silk Road", "txid=3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd&dir=backward&vout=0&hops=3&txs=25", [3, 4, 1], [3, 4, 1], [3, 4, 1]],
  // Recorded again on 2026-12-25: the trace now ends at ProBit, 4 points in all, every one of them named.
  ["Exchange 10", "chain=ethereum&hash=0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b&to=0x8bb65fb263585d04a139d4213cc6a96637fd1fc5&dir=forward&token=0xdac17f958d2ee523a2206206994597c13d831ec7&hops=3&addrs=20&min=1", [3, 4, 3], [3, 4, 3], [3, 4, 3]],
  ["al-Qassam", QASSAM, [3, 4, 4], [3, 4, 4], [3, 4, 4]],
  ["SDNY", SDNY, [13, 14, 7], [13, 13, 6], [12, 13, 6]],
  ["USDT payment onward", `${MADE_UP}&dir=forward`, [16, 17, 6], [14, 14, 6], [12, 14, 6]],
  ["the same, Poison rule", `${MADE_UP}&dir=forward&rule=poison`, [16, 17, 6], [14, 14, 6], [12, 14, 6]],
  ["USDT payment back", `${MADE_UP}&dir=backward`, [9, 10, 5, 14], [9, 10, 5, 12.05], [9, 10, 5, 14]],
  ["Tron payment onward", `${MADE_UP_TRON}&dir=forward`, [2, 3, 3], [2, 3, 3], [2, 3, 3]],
  ["Tron payment back", `${MADE_UP_TRON}&dir=backward`, [2, 3, 2], [2, 3, 2], [2, 3, 2]],
];

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures.push(what);
};

/** Runs in the page: what the graph prints now. */
function printed() {
  const cy = window.__chaintrailCy;
  const seen = (e) => Number(e.style("text-opacity")) > 0;
  const lines = cy.edges(":visible").filter((e) => seen(e) && (e.style("label") || e.style("source-label") || e.style("target-label")));
  const over = [...document.querySelectorAll(".graph-name")].map((e) => ({ id: e.dataset.id, text: e.innerText, px: parseFloat(getComputedStyle(e).fontSize), box: e.getBoundingClientRect() }));
  const names = new Set([...cy.nodes(":visible").filter((n) => seen(n) && n.data("label")).map((n) => n.id()), ...over.map((o) => o.id)]);
  const first = (n) => String(n.data("short") ?? n.data("label")).split("\n")[0];
  const labelled = cy.nodes(":visible").filter((n) => !/^(\S+…\S+|\d+ addresses.*)$/.test(first(n)));
  const danger = cy.nodes(":visible").filter((n) => n.data("named") === 2);
  // Two names side by side read as two only with a gap between them.
  let touching = 0;
  over.forEach((a, i) => over.slice(i + 1).forEach((b) => {
    const level = a.box.top < b.box.bottom && b.box.top < a.box.bottom;
    if (level && Math.max(b.box.left - a.box.right, a.box.left - b.box.right) < 6) touching++;
  }));
  return {
    px: lines.length + names.size - over.length > 0 ? cy.zoom() * 13 : Math.min(...over.map((o) => o.px)),
    amounts: lines.filter((e) => /\d\.\d/.test(e.data("label"))).length + over.filter((o) => /\d (USDT|ETH|BTC|TRX)/.test(o.text)).length,
    names: names.size,
    labelled: labelled.filter((n) => names.has(n.id())).length,
    unnamedDanger: danger.filter((n) => !names.has(n.id())).length,
    severalAsOne: lines.filter((e) => Number(e.data("count")) > 1 && !/\(\d+ (tx|transfers)\)/.test(e.data("label"))).map((e) => e.data("label")),
    touching,
  };
}

const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"], { cwd: root, stdio: "ignore" });
try {
  for (let i = 0; i < 60; i++) {
    if (await fetch(BASE).then((r) => r.ok).catch(() => false)) break;
    await new Promise((r) => setTimeout(r, 250));
  }
  const browser = await launchBrowser({ parked: true });
  const open = async (query, level, width, tab, reducedMotion = "reduce", from = browser) => {
    const page = await from.newPage({ viewport: { width, height: SIZES[width] }, reducedMotion });
    await page.addInitScript((l) => localStorage.setItem("chaintrail-level", l), level);
    await page.goto(`${BASE}/?mock=1&debug=1#/trace?${query}&run=1`);
    await showView(page, tab);
    await page.waitForTimeout(900);
    return page;
  };
  /** Where a drawn point is in the window. */
  const pointAt = (page, words) =>
    page.evaluate((w) => {
      const cy = window.__chaintrailCy;
      const n = cy.nodes().filter((x) => String(x.data("label")).includes(w))[0];
      const [p, c] = [n.renderedPosition(), cy.container().getBoundingClientRect()];
      return { id: n.id(), x: p.x + c.left, y: p.y + c.top };
    }, words);

  // ---- What is printed ---------------------------------------------------------------------------
  for (const [name, query, ...least] of TRACES)
    for (const level of ["standard", "advanced"])
      for (const [i, width] of [1440, 1280, 1024].entries()) {
        const page = await open(query, level, width, "Graph");
        const p = await page.evaluate(printed);
        const [amounts, names, labelled, size = 11.95] = least[i];
        check(
          p.amounts >= amounts && p.names >= names && p.labelled >= labelled && p.px >= size && p.severalAsOne.length === 0 && p.unnamedDanger === 0 && p.touching === 0,
          `${name}, ${level}, ${width} px: ${p.amounts} amounts (at least ${amounts}), ${p.names} names (${names}), ${p.labelled} labelled (${labelled}), at ${p.px.toFixed(1)} px` +
            `${p.severalAsOne.length ? `; drawn as one transfer: ${p.severalAsOne.join(", ")}` : ""}${p.unnamedDanger ? "; a warning has no name" : ""}${p.touching ? "; two names touch" : ""}`,
        );
        await page.close();
      }

  // ---- The overview never covers what is chosen ----------------------------------------------------
  for (const width of [1280, 1024]) {
    const page = await open(QASSAM, "advanced", width, "Graph");
    const show = page.getByRole("button", { name: /^Show results/ });
    if (await show.isVisible()) await show.click();
    await page.locator(".lead", { hasText: "Likely Binance" }).first().click();
    await page.waitForTimeout(900);
    const covers = await page.evaluate(() => {
      const map = document.querySelector(".minimap:not([hidden])")?.getBoundingClientRect();
      const cy = window.__chaintrailCy;
      const c = cy.container().getBoundingClientRect();
      const n = cy.nodes().filter((x) => String(x.data("label")).startsWith("Likely Binance"))[0];
      const b = n.renderedBoundingBox({ includeLabels: true, includeOverlays: false });
      return Boolean(map) && map.left < b.x2 + c.left && map.right > b.x1 + c.left && map.top < b.y2 + c.top && map.bottom > b.y1 + c.top;
    });
    check(!covers, `the overview covers neither the chosen end nor its name at ${width} px`);
    await page.close();
  }

  // ---- "Mark" opens the colours alone; an end too busy to follow says so ------------------------------
  {
    const page = await open(SDNY, "standard", 1440, "Graph");
    const marks = await page.locator(".follow-mark").evaluateAll((els) => els.map((e) => [e.dataset.id, e.classList.contains("busy"), e.title]));
    const ends = await page.evaluate(() => window.__chaintrailCy.nodes().filter((n) => String(n.data("label")).startsWith("Busy wallet")).map((n) => n.id()));
    check(ends.length > 3 && ends.every((id) => marks.some(([m]) => m === id)), `every end of one kind carries a mark (${ends.length} ends, ${marks.length} marks)`);
    check(marks.some(([, busy]) => busy) && marks.every(([, busy, title]) => busy === /too busy to follow/i.test(title)), "one that cannot be followed says why on its mark");
    const at = await pointAt(page, "TAeJim");
    await page.mouse.click(at.x, at.y);
    await page.waitForTimeout(500);
    const said = page.locator('.point-bar [data-action="busy"]');
    check((await said.textContent())?.trim() === "Too busy" && /history limit/.test((await said.getAttribute("title")) ?? ""), "and in its point's bar");
    await page.locator('.point-bar [data-action="mark"]').click();
    const items = () => page.locator(".point-menu [role^=menuitem]").allTextContents();
    check((await items()).join() === "Mark red,Mark amber,Mark green,Mark blue", `Mark opens the colours alone (${(await items()).join(", ")})`);
    await page.getByRole("menuitemradio", { name: "Mark red" }).click();
    await page.locator('.point-bar [data-action="mark"]').click();
    check((await items()).at(-1) === "Remove the mark" && (await items()).length === 5, "with Remove the mark on a marked point");
    await page.close();
  }

  // ---- The caption of a point whose branch is hidden is drawn whole -----------------------------------
  {
    const page = await open(`${MADE_UP}&dir=forward`, "standard", 1440, "Graph");
    const at = await pointAt(page, "Example scam");
    await page.mouse.click(at.x, at.y);
    await page.waitForTimeout(400);
    await page.locator('.point-bar [data-action="cut"]').click();
    await page.waitForTimeout(700);
    const room = await page.evaluate((id) => {
      const n = window.__chaintrailCy.getElementById(id);
      return { needs: n._private.rscratch.labelHeight, has: n.boundingBox({ includeNodes: false, includeOverlays: false, includeLabels: true }).h, label: n.data("label") };
    }, at.id);
    check(/hidden by you$/.test(room.label) && room.has >= room.needs, `after Hide, the caption has the height of all its lines (${Math.round(room.has)} for ${Math.round(room.needs)})`);
    await page.close();
  }

  // ---- A step undone draws every line again; the largest graph's names; no mark over a name --------------
  const SILK_ROAD = "txid=3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd&dir=backward&vout=0&hops=8&txs=100";
  const fit = async (page) => {
    await page.getByRole("button", { name: "Fit", exact: true }).click();
    await page.waitForTimeout(1200);
  };
  const names = (page) => page.evaluate(() => [...document.querySelectorAll(".graph-name")].map((e) => ({ id: e.dataset.id, text: e.innerText })));
  for (const w of [1440, 1280, 1024]) {
    const page = await open(`${MADE_UP}&dir=forward`, "standard", w, "Graph");
    const stand = () => page.evaluate(() => ({
      at: JSON.stringify(window.__chaintrailCy.nodes().map((n) => [n.id(), Math.round(n.position().x), Math.round(n.position().y)]).sort()),
      view: `${window.__chaintrailCy.zoom().toFixed(3)} ${Math.round(window.__chaintrailCy.pan().x)} ${Math.round(window.__chaintrailCy.pan().y)}`,
      missing: window.__chaintrailCy.edges().filter((e) => !e._private.rscratch.allpts?.every(Number.isFinite)).map((e) => e.id()),
    }));
    for (const back of ["Show everything", "Undo"]) {
      const before = await stand();
      const at = await page.evaluate(() => {
        const cy = window.__chaintrailCy;
        const p = cy.nodes().filter((n) => n.id().toLowerCase().includes("0x84b4"))[0].renderedPosition();
        const r = cy.container().getBoundingClientRect();
        return { x: r.x + p.x, y: r.y + p.y };
      });
      await page.mouse.click(at.x, at.y, { button: "right" });
      await page.getByRole("menuitem", { name: "Show only its routes" }).click();
      await page.waitForTimeout(900);
      await page.getByRole("button", { name: back, exact: true }).click();
      await page.waitForTimeout(900);
      const after = await stand();
      check(after.missing.length === 0 && after.at === before.at && after.view === before.view, `${w} px: "${back}" after "Show only its routes" draws every line, every point and the view as before (${after.missing.length} lines missing)`);
    }
    // A bar on screen belongs to the point it stands beside: one only pointed at closes with a step.
    const other = await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const p = cy.nodes().filter((n) => n.id().toLowerCase().includes("0x1131b4"))[0].renderedPosition();
      const r = cy.container().getBoundingClientRect();
      return { x: r.x + p.x, y: r.y + p.y };
    });
    const bars = () => page.evaluate(() => {
      const cy = window.__chaintrailCy;
      return [...document.querySelectorAll(".point-bar")].map((e) => ({ id: e.dataset.id, chosen: cy.getElementById(e.dataset.id).selected() }));
    });
    await page.mouse.move(other.x, other.y);
    await page.waitForTimeout(500);
    const pointedAt = (await bars()).some((b) => b.id.toLowerCase().includes("0x1131b4"));
    await page.mouse.click(other.x, other.y, { button: "right" });
    await page.getByRole("menuitem", { name: "Show only its routes" }).click();
    await page.waitForTimeout(900);
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await page.waitForTimeout(900);
    check(pointedAt && (await bars()).every((b) => b.chosen), `${w} px: after "Undo" no bar is left of a point that was only pointed at`);
    await page.getByLabel("Draw", { exact: true }).selectOption("points");
    await page.waitForTimeout(900);
    await fit(page);
    const covered = await page.evaluate(() => {
      const boxes = (q) => [...document.querySelectorAll(q)].map((e) => e.getBoundingClientRect());
      const marks = boxes(".follow-mark span");
      return { marks: marks.length, over: boxes(".graph-name").filter((n) => marks.some((m) => m.left < n.right - 1 && n.left < m.right - 1 && m.top < n.bottom - 1 && n.top < m.bottom - 1)).length };
    });
    check(covered.marks > 0 && covered.over === 0, `${w} px: no name or amount under one of the ${covered.marks} marks on points`);
    await page.close();

    const big = await open(SILK_ROAD, "standard", w, "Graph");
    const start = await big.evaluate(() => {
      const cy = window.__chaintrailCy;
      const b = cy.nodes(".seed")[0].renderedBoundingBox();
      return { whole: b.x1 >= 0 && b.x2 <= cy.width() && b.y1 >= 0 && b.y2 <= cy.height(), out: b.x1 >= cy.width() || b.x2 <= 0 || b.y1 >= cy.height() || b.y2 <= 0 };
    });
    check(start.whole || start.out, `${w} px: the largest graph opens with its start whole or out of the picture, never cut`);
    await big.getByRole("button", { name: "Show every route", exact: true }).click();
    await big.waitForTimeout(3000);
    await fit(big);
    const end = await big.evaluate(() => window.__chaintrailCy.nodes(".path.lead").map((n) => n.id())[0]);
    const grouped = await names(big);
    check(/^Likely service\n[\d,.]+ BTC$/.test(grouped.find((n) => n.id === end)?.text ?? ""), `${w} px: the whole graph names the answer's own end, with its amount`);
    const bare = await big.evaluate(() => {
      const cy = window.__chaintrailCy;
      const said = new Map([...document.querySelectorAll(".graph-name")].map((e) => [e.dataset.id, e.innerText]));
      // A point the main route only passes holds what the start says beside it.
      return cy.nodes().filter((n) => n.data("size") >= 41 && !(n.hasClass("path") && !n.hasClass("lead")) && !/\d BTC$/.test(said.get(n.id()) ?? "")).map((n) => n.data("label"));
    });
    check(bare.length === 0, `${w} px: every point with a large part of the money has its amount (${bare.join(", ") || "all"})`);
    // Few names, each to be read, not one on every line (ADR-0188); the rest are under the pointer.
    check(grouped.length >= 6, `${w} px: the whole graph has 6 names or more (${grouped.length})`);
    await big.getByRole("button", { name: "Show every point", exact: true }).click();
    await big.waitForTimeout(4000);
    check((await big.getByLabel("Draw", { exact: true }).inputValue()) === "points", `${w} px: the line above the graph draws every address in two presses`);
    await fit(big);
    const all = await names(big);
    check(all.length >= 5 && all.some((n) => n.id === end) && all.some((n) => /^1BADznNF[^]*21,980\.70 BTC$/.test(n.text)), `${w} px: with every address drawn there are still 5 names or more, the answer's end and the large 1BADznNF… among them (${all.length})`);
    await big.close();

    // Drawing small branches one by one, with the canvas changing size while the points still move (the
    // note above it gets shorter): the view was worked out from where they were on the way, and the start
    // and the answer's end were out of it in some runs. Worked out again at rest it must not change.
    const wide = await open(SILK_ROAD, "standard", w, "Graph", "no-preference");
    const moving = wide.waitForFunction(() => window.__chaintrailCy.nodes(":animated").length > 10, null, { polling: "raf", timeout: 10000 });
    await wide.getByLabel("Draw", { exact: true }).selectOption("points");
    await moving;
    const settled = async (height) => {
      await wide.setViewportSize({ width: w, height });
      await wide.waitForTimeout(1200);
      return wide.evaluate(() => {
        const cy = window.__chaintrailCy;
        const n = cy.getElementById(window.__chaintrailFocus()).renderedPosition();
        return { y: cy.pan().y, end: n.x > 0 && n.x < cy.width() && n.y > 0 && n.y < cy.height() };
      });
    };
    const after = await settled(860);
    await settled(880);
    const still = await settled(860);
    check(after.end && Math.abs(after.y - still.y) < 1.5, `${w} px: ungrouping while the canvas changes size shows what the same view shows at rest (${after.y.toFixed(0)}, ${still.y.toFixed(0)})`);
    await wide.close();
  }

  // ---- The start and the main route's end are both in view, however the graph is drawn (ADR-0116) -----------
  const WANNACRY = "txid=409803bb5e124fd028c0482027c7722e84ce55b78204b279d3a44aba5e7c1698&dir=forward";
  const FIRST = "txid=f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16&dir=forward";
  for (const [name, query] of [["WannaCry", WANNACRY], ["the first payment", FIRST], ["Silk Road", SILK_ROAD]])
    for (const w of [1440, 1280, 1024]) {
      const page = await open(query, "standard", w, "Graph");
      const seen = () => page.evaluate(() => {
        const cy = window.__chaintrailCy;
        const whole = (n) => {
          const [p, r] = [n.renderedPosition(), n.renderedWidth() / 2];
          return p.x - r >= 0 && p.x + r <= cy.width() && p.y - r >= 0 && p.y + r <= cy.height();
        };
        const [start, end] = [cy.nodes(".seed"), cy.nodes(".path.lead")];
        const px = [...document.querySelectorAll(".graph-name")].map((e) => parseFloat(getComputedStyle(e).fontSize));
        return start.length > 0 && start.every(whole) && end.length > 0 && end.every(whole) && (px.length > 0 ? px.every((x) => x >= 11.95) : cy.zoom() * 13 >= 11.95);
      });
      check(await seen(), `${name}, ${w} px: opens with the start and the main route's end in view`);
      await page.getByRole("button", { name: "Show every route", exact: true }).click();
      await page.waitForTimeout(2500);
      check(await seen(), `${name}, ${w} px: with every route drawn, both still in view`);
      await page.getByLabel("Draw", { exact: true }).selectOption("points");
      await page.waitForTimeout(2500);
      check(await seen(), `${name}, ${w} px: with every point drawn, both still in view`);
      await page.close();
    }

  // ---- A large graph opens on its main route, straight across; the rest is counted and opens (ADR-0116) -----
  const LARGE = "txid=f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16&dir=forward";
  for (const w of [1440, 1280, 1024]) {
    const page = await open(LARGE, "standard", w, "Graph");
    const rows = () => page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const [main, side] = [cy.nodes("[main]"), cy.nodes().not("[main]")];
      return {
        points: cy.nodes().length,
        level: main.length > 5 && main.every((n) => Math.abs(n.position().y - main[0].position().y) < 1),
        // At its own size: a small view draws a point larger than it is.
        under: side.every((n) => n.position().y - n.data("size") / 2 > main[0].position().y + 60),
        dated: cy.edges("[main]").every((e) => /\n\d{4}-\d\d-\d\d/.test(e.data("label"))),
      };
    });
    const first = await rows();
    check(first.level && first.under && first.dated, `${w} px: the main route runs straight across with a day on every line, and everything else stands under it`);
    await page.getByRole("button", { name: "Show every route", exact: true }).click();
    await page.waitForTimeout(2500);
    const every = await rows();
    check(every.points > 200 && every.level && every.under, `${w} px: "Show every route" draws them all under the same straight route (${every.points} points)`);
    await page.getByLabel("Draw", { exact: true }).selectOption("main");
    await page.waitForTimeout(1500);
    check((await rows()).points === first.points, `${w} px: "Main route" brings the first picture back`);
    await fit(page);
    const whole = () => page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const counts = cy.nodes(".bundle").map((n) => Number(/^\+(\d+) /.exec(n.data("label"))[1]));
      const lit = cy.nodes(".path").not(".seed");
      return {
        points: cy.nodes().length,
        stoodFor: cy.nodes().length - cy.nodes(".group, .chain").length + counts.reduce((a, b) => a + b, 0) + cy.nodes().reduce((s, n) => s + Number(/\+(\d+) smaller$/.exec(n.data("label"))?.[1] ?? 0), 0) + cy.nodes(".chain, .group").not(".bundle").reduce((s, n) => s + Number(/^\d+/.exec(n.data("label"))[0]), 0),
        start: cy.nodes(".seed")[0].renderedWidth(),
        startIsLeft: cy.nodes().every((n) => n.position().x >= cy.nodes(".seed")[0].position().x),
        smallest: Math.min(...lit.map((n) => (n.hasClass("chain") ? 99 : n.renderedWidth()))),
        thinnest: Math.min(...cy.edges(".path").not(".quiet").map((e) => e.numericStyle("width") * cy.zoom())),
        out: cy.nodes().filter((n) => { const b = n.renderedBoundingBox({ includeLabels: false }); return b.x1 < -1 || b.y1 < -1 || b.x2 > cy.width() + 1 || b.y2 > cy.height() + 1; }).length,
        names: [...document.querySelectorAll(".graph-name")].map((e) => e.innerText),
        end: cy.nodes(".path.lead").map((n) => n.id()).every((id) => document.querySelector(`.graph-name[data-id="${CSS.escape(id)}"]`)),
      };
    });
    const all = await whole();
    check(all.points <= 40 && all.stoodFor === 270 && all.out === 0, `${w} px: the 270 addresses are ${all.points} points, each drawn or counted once (${all.stoodFor}), all in view`);
    check(all.start >= 20 && all.startIsLeft && all.names.some((n) => n.startsWith("Start")) && all.end, `${w} px: the start stands at the left, ${Math.round(all.start)} px and named; so is the end`);
    check(all.names.some((n) => /^142SuQBU[^]*1\.69 BTC 16\.90%$/.test(n)), `${w} px: the largest end off that route is named with its amount`);
    check(all.smallest >= 12 && all.thinnest >= 2, `${w} px: no point of the chosen route under 12 px (${all.smallest.toFixed(1)}), no line of it under 2 (${all.thinnest.toFixed(1)})`);
    check(all.names.filter((n) => /^\+\d+ addresses/.test(n)).length >= 4 && all.names.length <= 24, `${w} px: ${all.names.length} names, the larger counts among them`);
    // A count opens its largest route: more points, and still every address.
    const at = await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const p = cy.nodes(".bundle").max((n) => n.data("size")).ele.renderedPosition();
      const r = cy.container().getBoundingClientRect();
      return { x: r.x + p.x, y: r.y + p.y };
    });
    await page.mouse.click(at.x, at.y);
    await page.waitForTimeout(700);
    const show = page.getByRole("button", { name: /^Show results/ });
    if (await show.count()) await show.click();
    await page.getByRole("button", { name: "Show its largest route", exact: true }).click();
    await page.waitForTimeout(1500);
    const opened = await whole();
    check(opened.points > all.points && opened.stoodFor === 270, `${w} px: a count opens a route (${all.points} points, then ${opened.points}), no address lost (${opened.stoodFor})`);
    await page.close();
  }

  // ---- The open legend: over nothing drawn, and only what is on it ----------------------------------------
  for (const [name, query] of [["Colonial Pipeline", TRACES[0][1]], ["al-Qassam", QASSAM]])
    for (const w of [1440, 1280, 1024]) {
      const page = await open(query, "standard", w, "Graph");
      await page.locator(".legend summary").click();
      await page.waitForTimeout(900);
      const seen = await page.evaluate(() => {
        const cy = window.__chaintrailCy;
        const l = document.querySelector(".legend").getBoundingClientRect();
        const c = cy.container().getBoundingClientRect();
        const boxes = cy.nodes().map((n) => n.renderedBoundingBox());
        return {
          under: boxes.filter((b) => (c.top + b.y2 > l.top + 1 && c.top + b.y1 < l.bottom - 1 && c.left + b.x2 > l.left + 1 && c.left + b.x1 < l.right - 1) || b.y2 > c.height + 1 || b.y1 < -1 || b.x1 < -1 || b.x2 > c.width + 1).length,
          said: document.querySelector(".legend").innerText,
          path: cy.edges(".path").length,
          cut: document.querySelector(".legend").scrollHeight - document.querySelector(".legend").clientHeight,
        };
      });
      check(seen.cut <= 1, `${name}, ${w} px: the open legend is whole (${seen.cut} px cut)`);
      check(seen.under === 0, `${name}, ${w} px: no point under the open legend or out of view (${seen.under})`);
      check(!/click to open|hidden/.test(seen.said) && seen.path > 0 && /route to the chosen end/.test(seen.said), `${name}, ${w} px: the legend says the route, and no group, run or hidden amount that is not there`);
      if (name === "Colonial Pipeline" && w === 1440) {
        // A point on the way chosen: no route is lit, and the legend says none.
        const p = await pointAt(page, "3EYkxQ");
        await page.mouse.click(p.x, p.y);
        await page.waitForTimeout(900);
        const now = await page.evaluate(() => ({ path: window.__chaintrailCy.edges(".path").length, said: document.querySelector(".legend").innerText }));
        check((now.path > 0) === /route to the chosen end/.test(now.said) && /what you chose/.test(now.said), `the legend is true with a point on the way chosen (${now.path} lines lit)`);
      }
      await page.close();
    }

  // ---- The legend leaves the graph it explains as it is, where the window has room for both ---------------
  for (const [name, query] of [["SDNY", SDNY], ["USDT payment onward", `${MADE_UP}&dir=forward`]])
    for (const w of [1440, 1280]) {
      const page = await open(query, "standard", w, "Graph");
      const now = () => page.evaluate(() => ({ zoom: window.__chaintrailCy.zoom(), pan: window.__chaintrailCy.pan() }));
      const [before, said] = [await now(), await page.evaluate(printed)];
      await page.locator(".legend summary").click();
      await page.waitForTimeout(900);
      const [after, still] = [await now(), await page.evaluate(printed)];
      check(JSON.stringify(after) === JSON.stringify(before) && still.amounts === said.amounts && still.names === said.names, `${name}, ${w} px: the open legend moves nothing (${still.amounts} of ${said.amounts} amounts, ${still.names} of ${said.names} names)`);
      await page.close();
    }

  // ---- The open legend makes way when the graph is moved under it, and the view stays as the person set it ------
  {
    const page = await open(TRACES[0][1], "standard", 1440, "Graph");
    await page.locator(".legend summary").click();
    await page.waitForTimeout(900);
    const at = () => page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const c = cy.container().getBoundingClientRect();
      const l = document.querySelector(".legend").getBoundingClientRect();
      const on = cy.nodes(":visible").filter((n) => {
        const b = n.renderedBoundingBox();
        return c.left + b.x2 > l.left + 1 && c.left + b.x1 < l.right - 1 && c.top + b.y2 > l.top + 1 && c.top + b.y1 < l.bottom - 1;
      }).length;
      return { on, x: l.left, y: l.top, zoom: cy.zoom(), pan: { ...cy.pan() }, strip: document.querySelector(".legend").classList.contains("strip") };
    });
    const first = await at();
    // The nearest point to the legend's middle is brought under it.
    await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const c = cy.container().getBoundingClientRect();
      const l = document.querySelector(".legend").getBoundingClientRect();
      const [x, y] = [l.left + l.width / 2 - c.left, l.top + l.height / 2 - c.top];
      const p = cy.nodes(":visible").toArray().map((n) => n.renderedPosition()).sort((a, b) => Math.hypot(a.x - x, a.y - y) - Math.hypot(b.x - x, b.y - y))[0];
      cy.panBy({ x: x - p.x, y: y - p.y });
      window.__panned = { ...cy.pan() };
    });
    const under = await at();
    await page.waitForTimeout(1000);
    const then = await at();
    const panned = await page.evaluate(() => window.__panned);
    check(first.on === 0 && under.on > 0 && then.on === 0 && !then.strip, `the legend makes way for the graph moved under it (${first.on}, ${under.on}, ${then.on} points under it)`);
    check(then.zoom === under.zoom && then.pan.x === panned.x && then.pan.y === panned.y, "and the view stays as it was moved");
    await page.close();
  }

  // ---- A name drawn over a small view stands on none of the graph's lines and is never cut ------------------
  // As people have it, without the parked views' row of tabs: the graph is that much higher.
  const real = await launchBrowser();
  for (const [name, query] of [["SDNY", SDNY], ["USDT payment onward", `${MADE_UP}&dir=forward`]]) for (const w of [1280, 1024]) {
    const page = await open(query, "standard", w, "Graph", "reduce", real);
    const over = await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const c = cy.container().getBoundingClientRect();
      const at = (p) => [p.x * cy.zoom() + cy.pan().x + c.left, p.y * cy.zoom() + cy.pan().y + c.top];
      const names = [...document.querySelectorAll(".graph-name")].map((e) => ({ text: e.innerText.split("\n")[0], box: e.getBoundingClientRect() }));
      const on = new Set();
      cy.edges(":visible").forEach((e) => {
        const way = [e.sourceEndpoint(), ...(e.segmentPoints?.() ?? []), e.targetEndpoint()].map(at);
        for (let i = 1; i < way.length; i++)
          for (let k = 0; k <= 200; k++) {
            const [x, y] = [0, 1].map((d) => way[i - 1][d] + ((way[i][d] - way[i - 1][d]) * k) / 200);
            for (const n of names) if (x > n.box.left + 1 && x < n.box.right - 1 && y > n.box.top + 1 && y < n.box.bottom - 1) on.add(n.text);
          }
      });
      const cut = [...document.querySelectorAll(".graph-name span")].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent);
      return { names: names.length, on: [...on], cut };
    });
    check(over.cut.length === 0, `${name}, ${w} px: no name is cut${over.cut.length ? `: ${over.cut.join(", ")}` : ""}`);
    check(over.names > 0 && over.on.length === 0, `${name}, ${w} px: ${over.names} names over the graph, none on a line${over.on.length ? `: ${over.on.join(", ")}` : ""}`);
    await page.close();
  }
  await real.close();

  // ---- River and 3D of a trace of one step at Advanced: drawn at once, the line above -------------------
  for (const [tab, picture] of [["River", ".river-svg"], ["3D", ".scene-canvas"]]) {
    const page = await open(QASSAM, "advanced", 1440, tab);
    await page.locator(picture).waitFor({ timeout: 15000 });
    const line = await page.locator(".small-trace-line").boundingBox();
    const drawn = await page.locator(picture).boundingBox();
    check(line !== null && drawn !== null && line.y + line.height <= drawn.y + 1 && (await page.locator('[data-act="draw-anyway"]').count()) === 0, `${tab}: at Advanced a trace of one step is drawn at once, under the line that says it adds nothing`);
    await page.close();
  }

  // ---- Many side routes of the start: in blocks side by side, all of them in view ------------------------
  for (const w of [1440, 1280, 1024]) {
    const page = await open("txid=628fb3f0cac80a37f14d54ffc7ab9e6c4e531cd58f87b8f8cb32b65d8e92f06a&dir=forward", "standard", w, "Graph");
    await page.getByRole("button", { name: "Show every route", exact: true }).click();
    await page.waitForTimeout(2500);
    const all = await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const b = cy.nodes().renderedBoundingBox({ includeLabels: false });
      const lines = cy.edges().filter((e) => !e.isLoop());
      return {
        points: cy.nodes().length,
        whole: b.x1 >= 0 && b.y1 >= 0 && b.x2 <= cy.width() && b.y2 <= cy.height(),
        wide: b.w / cy.width(),
        broken: lines.filter((e) => !e._private.rscratch.allpts?.every(Number.isFinite)).length,
        named: document.querySelectorAll(".graph-name").length,
      };
    });
    check(all.points > 90 && all.whole && all.broken === 0, `${w} px: every route of the batch payment opens with all ${all.points} points in view, every line drawn`);
    check(all.wide > 0.5 && all.named >= 9, `${w} px: it uses the width (${Math.round(100 * all.wide)}%) and names ${all.named} of them`);
    await page.close();
  }

  // ---- The River names the end of a band at its bottom edge ----------------------------------------------
  {
    const page = await open(SDNY, "standard", 1440, "River");
    const names = await page.locator(".river-label").allTextContents();
    check(names.some((n) => /3\.60%.*THxFTR/.test(n)), `the lowest band's end has its name (${names.length} names)`);
    await page.close();
  }
  await browser.close();
} finally {
  server.kill();
  // The preview server holds its port until it has exited: wait for that (at most 10 s).
  if (server.exitCode === null && server.signalCode === null) {
    await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
  }
}
if (failures.length) {
  console.error(`\n${failures.length} problem(s):\n- ${failures.join("\n- ")}`);
  process.exit(1);
}
console.log("\nChecks of what the graph prints passed.");
