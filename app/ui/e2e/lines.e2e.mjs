#!/usr/bin/env node
// Browser checks of the lines beside a straight main route (ADR-0116), on the demo traces, in mock
// mode (no network): a side line leaves and reaches a point on the point itself, never half way along
// the main line; no line runs through another line's amount; amounts are upright on upright lines and
// stay so when a route is chosen; a line that stands for several transfers says how much; a small
// graph is whole in view after a change and after Undo; a followed trace goes straight on from the
// end; a large one ungrouped keeps its smallest flows out.
// Run after `npm run build`:  npm run e2e -- lines

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4219);
const BASE = `http://127.0.0.1:${PORT}`;
const USDT_TRON = "&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const MADE_UP = "chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7";
const COLONIAL = "txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&dir=forward&vout=1&hops=3";
const SILK_ROAD = "txid=3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd&dir=backward&vout=0";
const SDNY = `chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&dir=backward${USDT_TRON}&hops=3&addrs=20`;
const IN_PART = "chain=tron&hash=0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca&to=THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUE&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=forward&hops=3&addrs=20";
const TRACES = {
  "Colonial Pipeline": COLONIAL,
  "Silk Road": `${SILK_ROAD}&hops=3&txs=25`,
  "the largest Silk Road trace": `${SILK_ROAD}&hops=8&txs=100`,
  "al-Qassam": `chain=tron&hash=06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23&to=TL192dbA29m2pyaug7m7gHCurzGbzFnLEx&dir=forward${USDT_TRON}&hops=3&addrs=20`,
  SDNY,
  "USDT payment back": `${MADE_UP}&dir=backward`,
};

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures.push(what);
};

/** Runs in the page: what is wrong with the lines as drawn now. */
function lines() {
  const cy = window.__chaintrailCy;
  const pts = (e) => {
    const a = e._private.rscratch.allpts ?? [];
    return Array.from({ length: a.length / 2 }, (_, i) => [a[2 * i], a[2 * i + 1]]);
  };
  const main = cy.edges("[main]").filter((e) => !e.isLoop());
  const level = cy.nodes("[main]").first().position("y");
  const straight = cy.nodes("[main]").toArray().every((n) => Math.abs(n.position("y") - level) < 1);
  // A piece of a side line along the main line's own level.
  const joins = [];
  if (straight)
    cy.edges().forEach((e) => {
      if (e.data("main") || e.isLoop()) return;
      const p = pts(e);
      for (let i = 0; i + 1 < p.length; i++) {
        const [a, b] = [p[i], p[i + 1]];
        const over = main.some((m) => {
          const [x1, x2] = [m.source().position("x"), m.target().position("x")].sort((q, r) => q - r);
          return Math.min(x2, Math.max(a[0], b[0])) - Math.max(x1, Math.min(a[0], b[0])) > 4;
        });
        if (over && Math.abs(a[1] - level) < 4 && Math.abs(b[1] - level) < 4) joins.push(e.data("full"));
      }
    });
  // The amounts as drawn, upright or level with their line, and the pieces of other lines on them.
  const drawn = [];
  const sideways = [];
  cy.edges().forEach((e) => {
    const rs = e._private.rscratch;
    for (const [key, at] of [["label", ""], ["source-label", "source"], ["target-label", "target"]]) {
      const text = e.style(key);
      if (!text) continue;
      const name = (n) => (at ? at + n[0].toUpperCase() + n.slice(1) : n);
      const turn = rs[name("labelAngle")] ?? 0;
      if (Math.abs(Math.sin(turn)) > 0.75) sideways.push(text);
      const rows = String(text).split("\n");
      const [w, h] = [Math.max(...rows.map((l) => l.length)) * 7.4, rows.length * 13];
      const dy = Number.parseFloat(e.style(at ? `${at}-text-margin-y` : "text-margin-y")) || 0;
      drawn.push({ e, text, x: rs[name("labelX")] - dy * Math.sin(turn), y: rs[name("labelY")] + dy * Math.cos(turn), w, h, turn });
    }
  });
  const through = [];
  for (const l of drawn)
    cy.edges().forEach((o) => {
      if (o.id() === l.e.id()) return;
      const p = pts(o);
      for (let i = 0; i + 1 < p.length; i++)
        for (let k = 0; k <= 40; k++) {
          const [x, y] = [p[i][0] + ((p[i + 1][0] - p[i][0]) * k) / 40 - l.x, p[i][1] + ((p[i + 1][1] - p[i][1]) * k) / 40 - l.y];
          const [u, v] = [x * Math.cos(l.turn) + y * Math.sin(l.turn), y * Math.cos(l.turn) - x * Math.sin(l.turn)];
          if (Math.abs(u) < l.w / 2 - 1 && Math.abs(v) < l.h / 2 - 1) {
            through.push(`${o.data("full")} through ${l.text}`);
            return;
          }
        }
    });
  const noAmount = cy.edges().filter((e) => Number(e.data("count")) > 1 && !e.isLoop() && (e.style("label") || e.style("source-label") || e.style("target-label")) && !/^\d[\d,.]*\d/.test(e.data("label")));
  const out = cy.nodes().filter((n) => {
    const b = n.renderedBoundingBox({ includeLabels: true, includeOverlays: false });
    return b.x1 < -1 || b.y1 < -1 || b.x2 > cy.width() + 1 || b.y2 > cy.height() + 1;
  });
  return {
    joins,
    sideways,
    through: [...new Set(through)],
    noAmount: noAmount.map((e) => e.data("label")),
    out: out.map((n) => n.data("label")),
    points: cy.nodes().length,
  };
}
const said = (xs) => xs.map((x) => String(x).replace(/\n/g, " ")).join("; ") || "none";

const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"], { cwd: root, stdio: "ignore" });
try {
  for (let i = 0; i < 60; i++) {
    if (await fetch(BASE).then((r) => r.ok).catch(() => false)) break;
    await new Promise((r) => setTimeout(r, 250));
  }
  const browser = await launchBrowser();
  const open = async (query, width = 1440, height = 900) => {
    const page = await browser.newPage({ viewport: { width, height }, reducedMotion: "reduce" });
    await page.goto(`${BASE}/?mock=1&debug=1#/trace?${query}&run=1`);
    await page.waitForSelector(".view-tabs", { timeout: 30000 });
    await page.getByRole("tab", { name: "Graph", exact: true }).click();
    await page.waitForTimeout(1200);
    return page;
  };

  // ---- As opened ----------------------------------------------------------------------------------
  for (const [name, query] of Object.entries(TRACES))
    for (const [w, h] of [[1440, 900], [1280, 800], [1024, 768]]) {
      const page = await open(query, w, h);
      const g = await page.evaluate(lines);
      check(g.joins.length === 0, `${name}, ${w} px: every side line leaves and reaches its points, none the main line half way (${said(g.joins)})`);
      check(g.through.length === 0 && g.sideways.length === 0, `${name}, ${w} px: no line through another's amount, none on its side (${said([...g.through, ...g.sideways])})`);
      check(g.noAmount.length === 0, `${name}, ${w} px: a line of several transfers says how much (${said(g.noAmount)})`);
      await page.close();
    }

  // ---- The drawing stays under the pointer --------------------------------------------------------
  {
    const page = await open(SDNY);
    // With nothing chosen, the arrow keys begin where the money does.
    await page.evaluate(() => window.__chaintrailCy.container().closest("[aria-label^='Trace graph']")?.focus());
    await page.keyboard.press("ArrowRight");
    await page.waitForTimeout(500);
    const first = await page.evaluate(() => window.__chaintrailCy.nodes(":selected").map((n) => n.hasClass("seed")));
    check(first.length === 1 && first[0], `the first arrow key goes to the start (${JSON.stringify(first)})`);
    await page.close();
  }
  // The arrow keys choose points as a click does: the picture stays, unless the point is out of it,
  // and the route that was lit stays lit while the walk is on it.
  for (const [name, query] of Object.entries({ ...TRACES, "a payment read in part": IN_PART })) {
    const page = await open(query);
    const state = () =>
      page.evaluate(() => {
        const cy = window.__chaintrailCy;
        const out = cy.nodes(":selected").filter((n) => {
          const p = n.renderedPosition();
          return p.x < 0 || p.y < 0 || p.x > cy.width() || p.y > cy.height();
        });
        return { zoom: cy.zoom(), x: cy.pan().x, y: cy.pan().y, lit: cy.edges(".path").length, out: out.length };
      });
    await page.evaluate(() => window.__chaintrailCy.container().closest("[aria-label^='Trace graph']")?.focus());
    await page.keyboard.press("ArrowRight");
    await page.waitForTimeout(700);
    const at = await state();
    const seen = [];
    for (const key of ["ArrowRight", "ArrowRight", "ArrowDown", "ArrowLeft"]) {
      await page.keyboard.press(key);
      await page.waitForTimeout(300);
      seen.push(await state());
    }
    check(at.lit > 0, `${name}: the arrow keys leave the answer's route lit at the start`);
    check(seen.every((s) => s.out === 0 && Math.abs(s.zoom - at.zoom) < 0.001), `${name}: every point the arrow keys reach is in the picture, at the same size (${JSON.stringify([at, ...seen])})`);
    await page.close();
  }
  for (const [name, query] of Object.entries(TRACES).slice(0, 3)) {
    const page = await open(query);
    const cam = () => page.evaluate(() => ({ zoom: window.__chaintrailCy.zoom(), ...window.__chaintrailCy.pan() }));
    const moved = (a, b) => Math.abs(a.zoom - b.zoom) > 0.001 || Math.abs(a.x - b.x) > 1 || Math.abs(a.y - b.y) > 1;
    const id = await page.evaluate(() => window.__chaintrailCy.nodes().not(".seed, .payer").first().id());
    const press = async () => {
      const at = await page.evaluate((n) => {
        const cy = window.__chaintrailCy;
        const p = cy.getElementById(n).renderedPosition();
        const r = cy.container().getBoundingClientRect();
        return { x: r.left + p.x, y: r.top + p.y };
      }, id);
      await page.mouse.click(at.x, at.y);
      await page.waitForTimeout(800);
    };
    await press();
    const before = await cam();
    await page.getByRole("button", { name: "Close", exact: true }).first().click();
    await page.waitForTimeout(600);
    await press();
    const after = await cam();
    check(!moved(before, after), `${name}: a point clicked again after its details were closed leaves the drawing where it is (${JSON.stringify([before, after])})`);
    await page.close();
  }

  // ---- After a change, and back -------------------------------------------------------------------
  {
    const page = await open(SDNY);
    await page.getByLabel("Draw", { exact: true }).selectOption("points");
    await page.waitForTimeout(700);
    let g = await page.evaluate(lines);
    check(g.out.length === 0 && g.sideways.length === 0, `SDNY ungrouped: every point in view, every amount upright (${said([...g.out, ...g.sideways])})`);
    await page.getByLabel("Draw", { exact: true }).selectOption("routes");
    await page.waitForTimeout(700);
    const at = await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const p = cy.nodes().filter((n) => String(n.data("label")).includes("TYNX18"))[0].renderedPosition();
      const r = cy.container().getBoundingClientRect();
      return { x: r.x + p.x, y: r.y + p.y };
    });
    await page.mouse.click(at.x, at.y, { button: "right" });
    await page.getByRole("menuitem", { name: /^Hide what/ }).click();
    await page.waitForTimeout(700);
    g = await page.evaluate(lines);
    check(g.out.length === 0, `SDNY with a branch hidden: every point in view (${said(g.out)})`);
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await page.waitForTimeout(700);
    g = await page.evaluate(lines);
    check(g.out.length === 0 && g.sideways.length === 0, `and after Undo (${said([...g.out, ...g.sideways])})`);
    await page.close();
  }

  // ---- Another end chosen; the trace followed on from the end ---------------------------------------
  {
    const page = await open(COLONIAL);
    for (const b of await page.locator(".group-toggle[aria-expanded='false']").all()) await b.click();
    await page.locator(".lead", { hasText: "15.00%" }).first().click();
    await page.waitForTimeout(700);
    const g = await page.evaluate(lines);
    check(g.sideways.length === 0, `Colonial Pipeline, the 15.00% end chosen: its amounts stay upright (${said(g.sideways)})`);
    await page.locator(".lead", { hasText: "77.72%" }).first().click();
    await page.waitForTimeout(400);
    await page.getByRole("button", { name: "Follow from here, on this board" }).click();
    await page.waitForFunction(() => window.__chaintrailCy.edges(".followed").length > 0, null, { timeout: 20000 });
    await page.waitForTimeout(900);
    const on = await page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const from = cy.nodes("[main]").filter((n) => n.outgoers("edge.followed").length > 0)[0];
      const all = from.outgoers("edge.followed").toArray().filter((e) => !e.isLoop()).sort((a, b) => b.data("amount") - a.data("amount"));
      return { lines: all.length, off: Math.abs(all[0].target().position("y") - from.position("y")) };
    });
    check(on.lines > 1 && on.off < 1, `followed on from the end, the largest line goes straight on (${on.lines} lines, ${on.off.toFixed(0)} off its level)`);
    const f = await page.evaluate(lines);
    check(f.through.length === 0, `and no line runs through an amount (${said(f.through)})`);
    await page.close();
  }

  // The same from the labelled address the money went through: the point has a loop and its route goes on.
  {
    const page = await open(COLONIAL);
    await page.locator(".lead", { hasText: "7.20%" }).first().click();
    await page.waitForTimeout(400);
    await page.getByRole("button", { name: "Follow from here, on this board" }).click();
    await page.waitForFunction(() => window.__chaintrailCy.edges(".followed").length > 0, null, { timeout: 20000 });
    await page.waitForTimeout(900);
    const f = await page.evaluate(lines);
    check(f.through.length === 0, `followed on from a point on the way: no line runs through an amount (${said(f.through)})`);
    await page.close();
  }

  // ---- A large trace ungrouped ---------------------------------------------------------------------
  {
    const page = await open(TRACES["the largest Silk Road trace"]);
    await page.getByLabel("Draw", { exact: true }).selectOption("points");
    await page.waitForTimeout(3000);
    const g = await page.evaluate(lines);
    check(g.points > 20 && g.points <= 120, `the largest trace ungrouped draws the flows that matter, not all 355 addresses (${g.points})`);
    check(await page.getByRole("button", { name: "Show smaller flows" }).isVisible(), "and offers the smaller ones");
    await page.getByLabel("Draw", { exact: true }).selectOption("main");
    await page.waitForTimeout(1500);
    check((await page.getByLabel("Draw", { exact: true }).inputValue()) === "main", "grouped again it is the main route alone, as it opened");
    await page.close();
  }
  await browser.close();
} finally {
  server.kill();
}
if (failures.length) {
  console.error(`\n${failures.length} failed:\n${failures.map((f) => `- ${f}`).join("\n")}`);
  process.exit(1);
}
console.log("\nAll line checks passed.");
