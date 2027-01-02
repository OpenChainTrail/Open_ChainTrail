#!/usr/bin/env node
// Browser checks of the story view (ADR-0041) in mock mode (no network): at the Standard level a
// trace opens on the Story tab, which gives the short answer, the route to the chosen end step by
// step with how each step is known, the end with what to do next, and what the trace does not
// establish; the tabs move with the keyboard; a new trace opens on the Story at the Standard level and on the view
// chosen last at Advanced; the
// Advanced level opens on the graph, where the timeline or route table can sit under it; an exchange reached leads the short answer. Run after
// `npm run build`:  node e2e/story.e2e.mjs

import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser, openSteps, showView } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4186);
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
try {
  await waitForServer();
  const browser = await launchBrowser({ parked: true });
  const errors = [];
  const fresh = async () => {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => {
      if (m.type() === "error") errors.push(m.text());
    });
    return page;
  };
  const page = await fresh();
  const tab = (name) => page.getByRole("tab", { name, exact: true });
  // Every aria-controls names an element on the page (an id that is not there is invalid ARIA).
  const dangling = (p) =>
    p.evaluate(() =>
      [...document.querySelectorAll("[aria-controls]")]
        .flatMap((e) => (e.getAttribute("aria-controls") ?? "").split(/\s+/).filter(Boolean))
        .filter((id) => !document.getElementById(id)),
    );
  // The Story at the Standard level keeps the results panel to its actions (ADR-0089): the leads
  // are one click away, in a fold. This opens it where it is closed.
  const openLeads = async (p) => {
    const open = p.locator("[data-show-list]").first();
    if ((await open.count()) > 0 && (await p.locator("aside.side .side-leads").count()) === 0) await open.click();
  };
  const noDangling = async (p, where) => {
    const ids = await dangling(p);
    check(ids.length === 0, `every aria-controls ${where} names an element on the page${ids.length ? `: ${ids.join(", ")}` : ""}`);
  };

  // ---- A first visit: the story first, in plain words ------------------------------------------
  await page.goto(`${BASE}/?mock=1#/`);
  await page.locator("h1").first().waitFor();
  await noDangling(page, "on the start page");
  // "Were you scammed? Start here" (ADR-0089): a few plain steps.
  const scam = page.locator(".scam-start");
  check((await scam.locator("h2").textContent()) === "Were you scammed?", "the start page has a part for a scammed person");
  check(/The answer says who to tell/.test((await scam.textContent()) ?? "") && !(await scam.locator("details").evaluate((d) => d.open)), "it says what to paste, and where the id is in a fold");
  check(/recover/.test((await scam.textContent()) ?? ""), "and it warns of whoever asks money to recover it");

  // ---- "Your payment" only where the person said the payment is theirs ---------------------------
  for (const mine of [true, false]) {
    const p = await fresh();
    await p.goto(`${BASE}/?mock=1#/`);
    const tick = p.locator(".home").getByRole("checkbox", { name: /This is my own payment/ });
    check(!(await tick.isChecked()), "the start page does not take a payment as the person's own by itself");
    // Right under the box, the stop after its button; and with an id typed, nothing covers it.
    await p.locator("#hero-search").focus();
    await p.keyboard.press("Tab");
    await p.keyboard.press("Tab");
    check(await tick.evaluate((el) => el === document.activeElement), "the tick box is the stop after the box and its button");
    await p.locator("#hero-search").fill("26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13");
    await p.waitForTimeout(400);
    check(
      await tick.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        return at === el || el.parentElement.contains(at);
      }),
      "with an id typed the tick box is not covered by the suggestions",
    );
    await p.locator("#hero-search").fill("");
    if (mine) await tick.check();
    await p.locator("#hero-search").fill("26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13");
    await p.keyboard.press("Enter");
    await p.locator(".payment-flow [data-act=follow]").first().click();
    await p.locator(".story-headline").waitFor({ timeout: 30000 });
    const said = (await p.locator(".story-answer").textContent()) ?? "";
    check(/\b(?:your|you) (payment|[\d,.]+ )/.test(said) === mine && /own=1/.test(await p.evaluate(() => location.hash)) === mine, `the Story ${mine ? "says" : "does not say"} "your" (${said.slice(0, 160)})`);
    // Passed over on the start page, it is offered beside the answer: pressed, the same result says "your".
    const offer = p.locator(".story-todo a", { hasText: "This is my own payment" });
    check((await offer.count()) === (mine ? 0 : 1), `the Story ${mine ? "does not offer" : "offers"} "This is my own payment"`);
    if (!mine) {
      await p.locator(".story-more-actions > summary").click();
      await offer.click();
      await p.waitForFunction(() => /\byour (payment|[\d,.]+ )/.test(document.querySelector(".story-answer")?.textContent ?? ""), null, { timeout: 15000 }).catch(() => {});
      const then = (await p.locator(".story-answer").textContent()) ?? "";
      check(/\byour (payment|[\d,.]+ )/.test(then) && /own=1/.test(await p.evaluate(() => location.hash)), `pressed, the Story says "your" (${then.slice(0, 120)})`);
    }
    await p.close();
  }

  // ---- "Not found" on one chain offers the others (ADR-0089) -------------------------------------
  {
    const p = await fresh();
    const HAMAS = "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23";
    await p.goto(`${BASE}/?mock=1#/trace?txid=${HAMAS}&vout=0&dir=forward&run=1`);
    const other = p.locator(".other-chains");
    await other.waitFor({ timeout: 15000 });
    const button = other.getByRole("button", { name: "Look it up on Tron" });
    check((await button.count()) === 1, "a Tron id not found on Bitcoin offers one button to look it up on Tron");
    check(/This tells the data services of Tron about the id.*api\.trongrid\.io/.test((await other.textContent()) ?? ""), "the button says which hosts the lookup tells");
    check(!(await p.evaluate(() => location.hash.startsWith("#/tx/") || location.hash.includes("/tron/"))), "nothing is looked up on another chain before the button is pressed");
    await button.click();
    await p.waitForFunction(() => location.hash.includes("tron") && location.hash.includes("tx"), null, { timeout: 15000 }).catch(() => {});
    check(/tron/.test(await p.evaluate(() => location.hash)), `pressing it opens the transaction on Tron (${await p.evaluate(() => location.hash)})`);
    await p.close();
  }
  await page.goto(`${BASE}/?mock=1${trace()}`);
  await page.locator(".story-headline").waitFor();
  await noDangling(page, "on the Story tab");
  check((await tab("Story").getAttribute("aria-selected")) === "true", "at the Standard level a trace opens on the Story tab");
  check(
    ((await page.locator(".story-headline").textContent()) ?? "").split(" ").length <= 25,
    "the short answer on screen is a few words (ADR-0055: answer first, details on click)",
  );
  // ADR-0089: the answer in the money paid, then one sentence; a court case's payment is not
  // the person's ("the 75 BTC paid", never "your").
  const headline = (await page.locator(".story-headline").textContent()) ?? "";
  check(/^(?:Almost all|Most|All|The largest part) of the money /.test(headline) && headline.split(". ").length === 1, `the headline is one plain sentence ("${headline}")`);
  const figure = (await page.locator(".story-answer .story-figure").textContent()) ?? "";
  check(/^(?:About [\d,.]+ of the )?75 BTC paid · [\d.]+%/.test(figure) && !/\byour\b/.test(figure), `under it the money in the payment's own asset and its share ("${figure}")`);
  // Each caution is one short line with nothing to open, but for a record behind it (ADR-0188).
  const shareNote = page.locator('.story-know p[data-know="shares"]');
  check((await shareNote.textContent()) === "The money was mixed: amounts are estimates.", "“Good to know” says the amounts are shares");
  const lines = page.locator(".story-know > [data-know]");
  check((await lines.evaluateAll((all) => all.every((d) => !d.open && (d.querySelector("summary") ?? d).textContent.length <= 90))) && (await page.locator(".story-know details:not([data-know=document]):not(.story-more)").count()) === 0, "each caution is one short line");
  // The Story has the board's width; the actions are a slim bar under it, the leads one click away.
  {
    const [board, story, bar] = await Promise.all([".board", ".canvas-wrap", "aside.side"].map((s) => page.locator(s).boundingBox()));
    check(story.width > board.width - 2 && bar.y >= story.y + story.height - 1 && bar.height < 130, `the Story has the whole width, the actions a bar under it (${Math.round(bar.height)}px high)`);
    check((await page.locator(".rail-toggle").count()) === 0, "with nothing to hide beside it");
  }
  check(
    (await page.locator("[data-handover-report]:visible").count()) === 1 &&
      (await page.locator("[data-verify-facts]:visible").count()) === 0 &&
      (await page.locator("[data-show-list]").count()) === 1 &&
      (await page.locator("aside.side .side-leads").count()) === 0,
    "the report and saving stand in the bar once; the list of places is one click away",
  );
  check(!(await page.locator(".story-line").first().isVisible()), "the steps in words are one click under the picture (ADR-0202)");
  await openSteps(page);
  check(!(await page.locator(".story-text").first().isVisible()), "a step shows one line until it is clicked");
  await page.locator(".story-line").first().click();
  check(await page.locator(".story-text").first().isVisible(), "clicking a step opens its sentence, basis and transaction");
  const steps = page.locator(".story-steps > li");
  check((await steps.count()) >= 3, "the route to the chosen end is told step by step, with the end last");
  check(/^63\.75 BTC moved from DarkSide/.test((await page.locator(".story-text").nth(1).textContent()) ?? ""), "the first step after the payment names the amount and both ends in words");
  check((await page.locator(".story-steps > li").nth(1).locator(".basis").first().textContent()) === "Share counted by the pro-rata rule", "each step says how its amount is known (here a share, not a fact)");
  check((await page.locator(".story-todo .story-act .btn").first().textContent())?.startsWith("Follow it further (up to "), "what to do now offers the way on");

  // Choosing another end tells its route, and the results panel follows.
  check((await page.locator(".story-outcome").first().getAttribute("aria-pressed")) === "true", "the end being told is marked in the short answer");
  await openLeads(page);
  await page.locator(".lead").nth(1).click();
  await page.waitForTimeout(300);
  check(/^11\.25 BTC moved from DarkSide/.test((await page.locator(".story-text").nth(1).textContent()) ?? ""), "choosing another lead in the results tells the route to it");

  // ---- The money river: bands as wide as their share; a lead's end chooses it -------------------
  await tab("River").click();
  await page.locator(".river-svg").waitFor();
  await noDangling(page, "on the River tab");
  const bands = page.locator(".river-band");
  check((await bands.count()) >= 3, "the river draws the trace as bands");
  check((await page.locator(".river-band.on").count()) >= 1, "the chosen lead's way is drawn in the main route's colour");
  const ends = page.locator(".river-choose");
  // What a button shows is part of its name, said as shown (WCAG 2.5.3).
  const misnamed = await page.evaluate(() =>
    [...document.querySelectorAll(".river-end, .river-choose")].filter((e) => {
      const plain = (t) => (t ?? "").replace(/\s+/g, " ").trim().toLowerCase();
      return !plain(e.getAttribute("aria-label")).startsWith(plain(e.querySelector("strong")?.textContent ?? e.textContent));
    }).length,
  );
  check(misnamed === 0, `every end of the River is named by the words it shows${misnamed ? ` (${misnamed} not)` : ""}`);
  check((await ends.count()) >= 2, "points where leads end can be chosen");
  check(/of the traced amount/.test((await ends.first().getAttribute("aria-label")) ?? ""), "a lead's point says its share in words");
  const label = await page.locator('.river-choose[aria-pressed="false"]').first().getAttribute("aria-label");
  const notChosen = page.locator(`.river-choose[aria-label="${label}"]`);
  await notChosen.focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  check((await notChosen.getAttribute("aria-pressed")) === "true", "Enter on a point chooses its lead");
  check((await page.locator('.lead[aria-selected="true"]').count()) === 1, "the results panel follows the choice");
  const box = await page.locator(".river-svg").boundingBox();
  const pane = await page.locator(".river-layer").boundingBox();
  check(box && pane && box.width <= pane.width + 1, "the river fits the width of its pane");
  // The Stream (ADR-0056): the ends named above the river, the text behind a fold, bits that can be stopped.
  check((await page.locator(".river-end").count()) >= 1, "the strip above the river names the largest ends");
  check((await page.locator('.river-end[aria-pressed="true"]').count()) === 1, "the strip marks the chosen lead's end");
  check(!(await page.locator(".river-help ul").isVisible()), "how to read the river is folded away");
  await page.locator(".river-help summary").click();
  check(/decoration/.test(await page.locator(".river-help").innerText()), "the fold says the lights state nothing");
  // Moving lights state nothing the bands do not: they wait to be asked for.
  check((await page.locator(".river .flow-bits").count()) === 0, "the river opens still");
  // The River can show its main routes only; a small trace opens on all its points.
  check((await page.getByRole("button", { name: "Main routes only" }).getAttribute("aria-pressed")) === "false", "a small trace's River opens on every point, with Main routes only to press");
  const stop = page.locator(".river-tools button", { hasText: /motion/ });
  await stop.click();
  check((await page.locator(".river .flow-bits").count()) === 1 && /Stop motion/.test(await stop.innerText()), "asked for, bits ride the river's bands");
  await stop.click();
  // The button's name says what it does next (no aria-pressed: a pressed "Start motion" contradicts itself).
  check((await stop.getAttribute("aria-pressed")) === null && /Start motion/.test(await stop.innerText()) && !/\bpressed\b/.test((await stop.getAttribute("class")) ?? ""), "the motion can be stopped, and its button never looks switched on");
  // A calmer river (ADR-0085): at rest the lights are gone, and the names never cover each other,
  // a bar or the picture's edge.
  check((await page.locator(".river .flow-bits").count()) === 0, "a still river draws no lights");
  const riverNames = (p) =>
    p.evaluate(() => {
      const svg = document.querySelector(".river-svg").getBoundingClientRect();
      const names = [...document.querySelectorAll(".river-label")].map((t) => t.getBoundingClientRect());
      const bars = [...document.querySelectorAll(".river-bar")].map((r) => r.getBoundingClientRect());
      const meet = (a, b) => a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
      let over = 0;
      names.forEach((a, i) => names.slice(i + 1).forEach((b) => (over += meet(a, b) ? 1 : 0)));
      return {
        count: names.length,
        over,
        onBars: names.filter((n) => bars.some((b) => meet(n, b))).length,
        outside: names.filter((n) => n.left < svg.left - 0.5 || n.right > svg.right + 0.5 || n.top < svg.top - 0.5 || n.bottom > svg.bottom + 0.5).length,
      };
    });
  const named = await riverNames(page);
  const framed = await page.evaluate(() => {
    const frame = document.querySelector(".river-node.chosen .river-hit").getBoundingClientRect();
    const share = document.querySelector(".river-tag.chosen .river-label").getBoundingClientRect();
    return share.left < frame.right + 1 && frame.left < share.right + 1 && share.top < frame.bottom + 1 && frame.top < share.bottom + 1;
  });
  check(!framed, "the chosen end's frame covers nothing of its share or its name");
  check(named.count >= 2 && named.over === 0 && named.onBars === 0 && named.outside === 0, `the river's names stand clear (${JSON.stringify(named)})`);
  {
    // The made-up Ethereum trace, whose names sat on each other and whose bands crossed.
    const eth = await fresh();
    await eth.goto(
      `${BASE}/?mock=1#/trace?chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&run=1`,
    );
    await eth.getByRole("tab", { name: "River", exact: true }).click();
    await eth.locator(".river-svg").waitFor();
    await eth.waitForTimeout(400);
    const n = await riverNames(eth);
    check(n.count >= 8 && n.over === 0 && n.onBars === 0 && n.outside === 0, `every end of a branching trace is named, clear of the others and the edge (${JSON.stringify(n)})`);
    await eth.setViewportSize({ width: 1024, height: 768 });
    await eth.waitForTimeout(400);
    const narrow = await riverNames(eth);
    check(narrow.over === 0 && narrow.onBars === 0 && narrow.outside === 0, `and at 1024 px too (${JSON.stringify(narrow)})`);
    await eth.close();
  }

  // ---- A trace too small for the River and the 3D view says so, and draws them when asked ----------
  {
    const small = await fresh();
    await small.goto(
      `${BASE}/?mock=1#/trace?chain=tron&hash=06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23&to=TL192dbA29m2pyaug7m7gHCurzGbzFnLEx&dir=forward&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&hops=3&addrs=20&run=1`,
    );
    for (const name of ["River", "3D"]) {
      await small.getByRole("tab", { name, exact: true }).click();
      const line = small.locator(".small-trace p");
      check(/^This trace is one step long: the (River|3D view) adds nothing/.test((await line.textContent()) ?? "") && (await small.locator(".river-svg, .scene-canvas").count()) === 0, `${name}: a trace of one step says in a line that it adds nothing, and draws no picture`);
    }
    await small.getByRole("button", { name: "Draw it anyway" }).click();
    await small.locator(".scene-canvas").waitFor({ timeout: 15000 });
    await small.getByRole("tab", { name: "River", exact: true }).click();
    check(await small.locator(".river-svg").waitFor({ timeout: 15000 }).then(() => true, () => false), "asked for once, both are drawn");
    await small.close();
  }

  // ---- Backward, the origin stands above the first step ------------------------------------------
  {
    const p = await fresh();
    await p.goto(
      `${BASE}/?mock=1#/trace?chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&dir=backward&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&hops=3&addrs=20&run=1`,
    );
    await p.locator(".story-headline").waitFor({ timeout: 30000 });
    const lines = await p.locator(".story-route .story-by-step > .story-steps > li").evaluateAll((els) => els.map((e) => e.className));
    check(/story-origin/.test(lines[0]) && /story-asked/.test(lines.at(-1)) && lines.filter((c) => /story-origin|story-asked/.test(c)).length === 2, `a backward route opens with where the money came from and ends with the payment asked about (${lines.join(" | ")})`);
    // The picture of the shares stands over the lines that say them, a part for each.
    const parts = await p.locator(".story-view .exposure-bar > span").count();
    check(parts >= (await p.locator("button.story-outcome").count()), "the share bar has a part for each line of the answer");
    await p.close();
  }

  // ---- Names on the Route map: ends called the same are told apart by their short address ----------
  {
    const alike = await fresh();
    await alike.goto(
      `${BASE}/?mock=1#/trace?chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&dir=backward&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&hops=3&addrs=20&run=1`,
    );
    await alike.getByRole("tab", { name: "Route", exact: true }).click();
    for (const width of [1440, 1024, 700]) {
      await alike.setViewportSize({ width, height: 800 });
      await alike.locator(".transit-svg").waitFor();
      await alike.waitForTimeout(400);
      const ends = await alike.locator(".transit-tag .transit-name").evaluateAll((els) => {
        const svg = document.querySelector(".transit-svg").getBoundingClientRect();
        return els.map((e) => {
          const r = e.getBoundingClientRect();
          return { text: (e.textContent ?? "").trim(), inside: r.left >= svg.left - 1 && r.right <= svg.right + 1 };
        });
      });
      const texts = ends.map((e) => e.text);
      check(ends.length >= 4 && new Set(texts).size === texts.length && ends.every((e) => e.inside), `at ${width} px no two ends of the Route map read the same, and none runs past it (${texts.join(" | ")})`);
    }
    await alike.close();
  }

  // ---- The transit map on the Route tab (ADR-0056): a line per route, its end chooses the lead ----
  await tab("Route").click();
  await page.locator(".transit-svg").waitFor();
  await noDangling(page, "on the Route tab");
  check((await page.locator(".transit-line").count()) >= 2, "the Route tab draws the largest routes as lines");
  check((await page.locator(".transit-line.on").count()) === 1, "the chosen lead's line is lit");
  const stops = page.locator('.transit-end[aria-pressed="false"]');
  check((await stops.count()) >= 1, "the ends of the other lines can be chosen");
  check(
    await stops.evaluateAll((els) => els.every((e) => getComputedStyle(e).opacity === "1")),
    "the ends of the other lines are not dimmed, only their lines",
  );
  const other = await stops.first().getAttribute("aria-label");
  await page.locator(`.transit-end[aria-label="${other}"]`).focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  check((await page.locator(`.transit-end[aria-label="${other}"]`).getAttribute("aria-pressed")) === "true", "Enter on the end of a line chooses its lead");
  check(
    (await page.locator(`.transit-end[aria-label="${other}"] .transit-hit`).evaluate((e) => getComputedStyle(e).strokeDasharray)) !== "none",
    "the focused end has a dashed ring of its own",
  );
  check((await page.locator(".route-table tbody tr").count()) >= 1, "the table under the map has the chosen route's transfers");
  const map = await page.locator(".transit-svg").boundingBox();
  const routePane = await page.locator(".route-layer").boundingBox();
  check(map && routePane && map.width <= routePane.width + 1, "the map fits the width of its pane");
  // ADR-0085: with the results panel open at 1440 px, the table fits its box (how the amount is
  // known goes under the amount), and at 360 px (400% zoom) nothing widens the page.
  const routeFit = await page.evaluate(() => {
    const s = document.querySelector(".route-scroll");
    return { sw: s.scrollWidth, cw: s.clientWidth, known: getComputedStyle(document.querySelector("tbody .route-known-under")).display };
  });
  check(routeFit.sw <= routeFit.cw + 1 && routeFit.known === "block", `the route table fits beside the results panel (${JSON.stringify(routeFit)})`);
  {
    const small = await browser.newPage({ viewport: { width: 360, height: 800 } });
    await small.goto(`${BASE}/?mock=1${trace()}`);
    await small.locator(".story-headline").waitFor({ timeout: 15000 });
    await openSteps(small);
    await small.locator(".story-line").first().click();
    const shortened = await small.evaluate(() => {
      const el = document.querySelector(".story-text .nowrap");
      if (!el) return { found: 0, rects: 0, text: "" };
      const text = el.textContent ?? "";
      return {
        found: /(?:0x)?[A-Za-z0-9]{2,12}\u2026[A-Za-z0-9]{2,12}/.test(text) ? 1 : 0,
        rects: el.getClientRects().length,
        text,
      };
    });
    check(shortened.found === 1 && shortened.rects === 1, `at 360 px a shortened address stays on one line (${JSON.stringify(shortened)})`);
    for (const name of ["Story", "Graph", "Route", "River"]) {
      await small.getByRole("tab", { name, exact: true }).click();
      await small.waitForTimeout(600);
      const over = await small.evaluate(() => {
        const w = window.innerWidth;
        // A table scrolls in its own box, and so does the tab bar.
        return [...document.querySelectorAll(".workspace *")]
          .filter((e) => !e.closest(".route-scroll, .view-tabs") && e.checkVisibility() && e.getBoundingClientRect().width > 0 && e.getBoundingClientRect().right > w + 1)
          .map((e) => String(e.className.baseVal ?? e.className))
          .slice(0, 3);
      });
      check(over.length === 0, `at 360 px the ${name} tab stays inside the window${over.length ? `: ${over.join(", ")}` : ""}`);
    }
    const tabs = await small.evaluate(() => {
      const t = document.querySelector(".view-tabs");
      return { sw: t.scrollWidth, cw: t.clientWidth, overflow: getComputedStyle(t).overflowX };
    });
    check(tabs.cw <= 360 && tabs.overflow === "auto", "and the tab bar scrolls on its own there");
    await small.close();
  }

  // ---- The Standard level: story, graph, route, river and 3D (ADR-0041 point 10, ADR-0043, ADR-0048) -----
  check((await page.getByRole("tab").count()) === 5, "with the parked views shown the Standard level has five tabs: Story, Graph, Route, River and 3D");
  check(
    (await page.getByRole("tab").allTextContents()).join(",") === "Story,Graph,Route,River,3D",
    "the tabs are in the order Story, Graph, Route, River, 3D",
  );
  // ADR-0089: River and 3D sit under "More views" on the same row, one click away, quieter.
  const more = await page.evaluate(() => {
    const label = document.querySelector(".view-tabs .tabs-more-label");
    const tabs = [...document.querySelectorAll('.view-tabs [role="tab"].tab-more')];
    return {
      label: label?.textContent ?? null,
      hidden: label?.getAttribute("aria-hidden") ?? null,
      tabs: tabs.map((t) => t.textContent),
      described: tabs.every((t) => t.getAttribute("aria-describedby") === label?.id),
      visible: tabs.every((t) => t.getBoundingClientRect().width > 0),
    };
  });
  check(more.label === "More views" && more.tabs.join(",") === "Route,River,3D" && more.described && more.visible, `the parked views, when shown, are under "More views" on the tab row (${JSON.stringify(more)})`);
  check((await page.getByRole("tab", { name: "Timeline", exact: true }).count()) === 0, "the timeline stays an Advanced view");
  await tab("Story").click();
  check((await page.locator(".story-route button", { hasText: "Every transfer on this route" }).count()) === 1, "the story offers the Route table at the Standard level");
  check((await page.locator(".story-todo > ol > li").count()) >= 1 && (await page.locator(".story-todo > ol > li").count()) <= 3, "at most three short steps say what can be done now");
  await page.keyboard.press("ArrowRight");
  check((await tab("Graph").getAttribute("aria-selected")) === "true", "ArrowRight moves from Story to Graph");
  await page.keyboard.press("Home");
  check((await tab("Story").getAttribute("aria-selected")) === "true", "Home moves back to the story");
  await page.keyboard.press("End");
  check((await tab("3D").getAttribute("aria-selected")) === "true", "End moves to the last tab");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  check((await tab("Graph").getAttribute("aria-selected")) === "true", "ArrowLeft moves back to the graph");
  await noDangling(page, "on the Graph tab");
  await tab("River").click();
  await page.goto(`${BASE}/?mock=1${trace(5)}`);
  await page.reload();
  await tab("Story").waitFor();
  await page.waitForTimeout(300);
  check((await tab("Story").getAttribute("aria-selected")) === "true", "at the Standard level a new trace opens on the Story, whatever tab was chosen last (ADR-0068)");

  // ---- The Advanced level opens on the graph ----------------------------------------------------
  const adv = await fresh();
  await adv.addInitScript(() => localStorage.setItem("chaintrail-level", "advanced"));
  await adv.goto(`${BASE}/?mock=1${trace()}`);
  await adv.getByRole("tab", { name: "Graph", exact: true }).waitFor();
  await adv.waitForTimeout(500);
  check((await adv.getByRole("tab", { name: "Graph", exact: true }).getAttribute("aria-selected")) === "true", "at the Advanced level a trace opens on the graph");
  check((await adv.getByRole("tab").count()) === 6, "the Advanced level shows all six tabs");

  // ---- The timeline: when the money moved, one lane per point of the route ----------------------
  await adv.getByRole("tab", { name: "Timeline", exact: true }).click();
  await adv.locator(".timeline-svg").waitFor();
  check(/^On the way to .*: \d+ transfers? over /.test((await adv.locator(".timeline-lead").textContent()) ?? ""), "the timeline says the route's transfers and how long they took");
  check((await adv.locator(".timeline-lane").count()) >= 3, "one lane per point of the route");
  check((await adv.locator(".timeline-gap-text").count()) >= 1, "a long wait is written on the axis");
  const mark = adv.locator(".timeline-mark").first();
  await mark.focus();
  await adv.keyboard.press("Enter");
  await adv.waitForTimeout(200);
  check((await mark.getAttribute("aria-pressed")) === "true", "Enter on a transfer selects it");
  check((await adv.locator(".details h2").first().textContent()) === "Funds moved", "the details panel shows the transfer");
  await showView(adv, "Graph");

  // ---- The investigator board: the timeline or the route table under the graph (Advanced) -------
  check((await page.locator('.canvas-tools select:not([aria-label="Draw"])').count()) === 0, "at the Standard level nothing is offered under the graph");
  await adv.locator('.canvas-tools select:not([aria-label="Draw"])').selectOption("timeline");
  await adv.locator(".under-pane .timeline-svg").waitFor();
  check(await adv.locator(".graph-layer").isVisible(), "the graph and the timeline are seen at once");
  const bar = adv.getByRole("separator", { name: "Height of the view under the graph" });
  const before = Number(await bar.getAttribute("aria-valuenow"));
  await bar.focus();
  await adv.keyboard.press("ArrowUp");
  await adv.waitForTimeout(100);
  check(Number(await bar.getAttribute("aria-valuenow")) === before + 5, "the bar above it makes it taller from the keyboard");
  await adv.locator(".under-pane .timeline-mark").first().click();
  await adv.waitForTimeout(200);
  check((await adv.locator(".details h2").first().textContent()) === "Funds moved", "a transfer chosen under the graph is shown in the details");
  await adv.locator('.canvas-tools select:not([aria-label="Draw"])').selectOption("route");
  await adv.locator(".under-pane .route-scroll").waitFor();
  check(await adv.locator(".under-pane .route-scroll").isVisible(), "the route table can be put under the graph instead");
  await adv.reload();
  await adv.locator('.canvas-tools select:not([aria-label="Draw"])').waitFor();
  await adv.waitForTimeout(500);
  check((await adv.locator(".under-pane .route-scroll").count()) === 1, "the choice is kept for the next visit");
  await noDangling(adv, "at the Advanced level, with a pane under the graph");
  await adv.getByRole("tab", { name: "Route", exact: true }).click();
  await adv.goto(`${BASE}/?mock=1${trace(5)}`);
  await adv.reload();
  await adv.getByRole("tab", { name: "Route", exact: true }).waitFor();
  await adv.waitForTimeout(300);
  check((await adv.getByRole("tab", { name: "Route", exact: true }).getAttribute("aria-selected")) === "true", "at the Advanced level the view chosen last opens the next trace");

  // ---- An account trace that reaches an exchange: the short answer leads with it ---------------
  const acct = await fresh();
  await acct.goto(`${BASE}/?mock=1#/`);
  await acct.getByText("Tron: a USDT (TRC-20) payment followed onward").waitFor();
  await acct.locator("a.example-link", { hasText: "Tron: a USDT (TRC-20) payment followed onward" }).click();
  await acct.locator(".story-headline").waitFor();
  check(/reached an address labelled Example Exchange, an exchange/.test(await acct.locator(".story-headline").textContent()), "an exchange reached is the headline, by its name, as a label");
  // The freeze route (ADR-0084): USDT still at the address paid, not frozen, said in one line.
  const freezeLine = acct.locator(".story-view .freeze-route .callout");
  await freezeLine.waitFor({ timeout: 10000 }).catch(() => {});
  check(
    /^The address paid \(.+\) holds 21,836\.00 USDT now, not frozen\. Tether can freeze it on an official request/.test(
      (await freezeLine.textContent().catch(() => "")) ?? "",
    ),
    "the Story says the address paid still holds USDT, not frozen, and that Tether can freeze it on an official request",
  );
  check(
    await acct.evaluate(() => {
      const line = document.querySelector(".story-view .freeze-route");
      const head = document.querySelector(".story-headline");
      return !!line && !!head && !!(line.compareDocumentPosition(head) & Node.DOCUMENT_POSITION_FOLLOWING);
    }),
    "the freeze route stands first, before the headline",
  );
  // The window never scrolls the app away (ADR-0082): after a lead is chosen in the results
  // panel and the wheel turns over the top bar, the page is the window's height, unmoved.
  await openLeads(acct);
  await acct.locator(".side-scroll .lead").first().click();
  await acct.mouse.move(200, 20);
  await acct.mouse.wheel(0, 900);
  await acct.keyboard.press("End");
  await acct.waitForTimeout(300);
  const shell = await acct.evaluate(() => ({ y: window.scrollY, h: document.documentElement.scrollHeight, win: window.innerHeight }));
  check(shell.y === 0 && shell.h <= shell.win + 1, `the app shell does not scroll away (scrollY ${shell.y}, page ${shell.h} px in a ${shell.win} px window)`);

  // ---- An end no label names: an explorer's page and the person's own withdrawal (ADR-0086) -----
  const unnamed = await fresh();
  const ex10 = new URLSearchParams({
    chain: "ethereum",
    hash: "0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b",
    to: "0x8bb65fb263585d04a139d4213cc6a96637fd1fc5",
    dir: "forward",
    token: "0xdac17f958d2ee523a2206206994597c13d831ec7",
    run: "1",
  });
  await unnamed.setViewportSize({ width: 1280, height: 900 });
  await unnamed.goto(`${BASE}/?mock=1#/trace?${ex10}`);
  // How the name is known is a line under the answer; what to report is the main button, in the first screen.
  const offer = unnamed.locator(".story-todo .story-name-offer");
  await offer.waitFor({ state: "attached", timeout: 30000 });
  // Under the picture of the route (ADR-0202): once in sight it is the page's one main button.
  await unnamed.locator(".story-todo .main-action .btn").scrollIntoViewIfNeeded();
  await unnamed.waitForTimeout(300);
  const offerAt = await offer.evaluate((el) => {
    const copy = document.querySelector(".story-todo .main-action .btn");
    return { text: el.querySelector("p").textContent, first: copy.textContent.trim(), main: copy.classList.contains("primary"), bottom: copy.getBoundingClientRect().bottom, win: innerHeight, withdrawals: document.querySelectorAll(".story-view a[href*='withdrawal=']").length };
  });
  check(
    /^No label here names ProBit: a label names another address ProBit, and how the money moved ties this one to it/.test(offerAt.text),
    `the unnamed answer says in one line how its name is known (${JSON.stringify(offerAt)})`,
  );
  // One list of what to do: the words to send are the main button, the report the second one, and the ways to
  // a name stand once, with the end itself.
  check(offerAt.first === "Copy what to report" && offerAt.main && offerAt.bottom < offerAt.win, "the first and main button copies what to report");
  check(offerAt.withdrawals === 0 && (await unnamed.locator(".story-todo .next-steps ol").count()) === 0, "the steps are said once, without a longer text behind them (ADR-0188)");
  check((await unnamed.locator(".board .btn.primary:visible").count()) === 1, "one main button on the screen");
  // The ways to a name are in the end's own details.
  await openLeads(unnamed);
  await unnamed.locator(".side-scroll .lead").first().click();
  await unnamed.locator(".details-fold > summary", { hasText: "What you can do now" }).click();
  const lookups = unnamed.locator(".details .next-steps .lookups").first();
  await lookups.waitFor({ timeout: 30000 });
  const explorer = lookups.locator("a", { hasText: "Look it up on Etherscan" });
  check(
    (await explorer.getAttribute("href")) === "https://etherscan.io/address/0x742b115424ccda93d9228ca9aa56ec2442b94ca9" &&
      (await explorer.getAttribute("target")) === "_blank" &&
      /noopener/.test((await explorer.getAttribute("rel")) ?? ""),
    "an end no label names offers its Etherscan page, opened in the browser",
  );
  check(/a lead, not proof/.test(await lookups.textContent()), "the explorer line says a tag there is a lead, not proof");
  await lookups.locator("a", { hasText: "Label an exchange from your own withdrawal" }).click();
  await unnamed.locator("#withdrawal select").waitFor();
  await unnamed.waitForTimeout(300);
  const seed = await unnamed.evaluate(() => ({
    chain: document.querySelector("#withdrawal select")?.value,
    top: document.querySelector("#withdrawal")?.getBoundingClientRect().top ?? -1,
    focus: document.activeElement?.closest("#withdrawal") !== null,
  }));
  check(seed.chain === "ethereum" && seed.top >= 0 && seed.top < 300 && seed.focus, `the withdrawal form opens in view on the trace's chain (${JSON.stringify(seed)})`);

  // ---- "Suggest a name": a public form, only at an end no label names (ADR-0129) ----------------
  {
    // `&suggest=1` shows the link as the app does; the demo itself opens no public form.
    const batch = "#/trace?txid=628fb3f0cac80a37f14d54ffc7ab9e6c4e531cd58f87b8f8cb32b65d8e92f06a&dir=forward&run=1";
    const forms = "a[href*='/issues/new']";
    const suggest = await fresh();
    await suggest.goto(`${BASE}/?mock=1&suggest=1${batch}`);
    await suggest.locator(".story-todo").waitFor({ timeout: 30000 });
    check((await suggest.locator(".story-view .suggest-name").count()) === 0, "the Story itself asks for no name (ADR-0188)");
    const now = suggest.locator(".details-fold", { hasText: "What you can do now" });
    await openLeads(suggest);
    await suggest.locator(".side-scroll .lead").first().click();
    await now.locator("summary").first().click();
    /** What the link hands over: the page it opens, and each thing it fills in. */
    const handed = async (link) => {
      const u = new URL(await link.getAttribute("href"));
      return JSON.stringify([u.origin + u.pathname + u.hash, ...u.searchParams]);
    };
    const filled = (address) =>
      JSON.stringify(["https://github.com/OpenChainTrail/Open_ChainTrail/issues/new", ["template", "suggest-a-name.yml"], ["address", address], ["chain", "Bitcoin"]]);
    const line = suggest.locator(".details .suggest-name");
    const link = line.locator("a");
    check((await suggest.locator(`.details ${forms}`).count()) === 1 && (await link.textContent())?.trim() === "Suggest a name", "the unnamed answer offers once to suggest a name");
    const gives = await handed(link);
    check(gives === filled("bc1qcef69n436uwnfh2t8xnxznryrracnrqdqfmyyg"), `the link fills in the end's address and its chain, and nothing else (${gives})`);
    check((await link.getAttribute("target")) === "_blank" && /noopener/.test((await link.getAttribute("rel")) ?? ""), "and opens in the browser");
    const warns = (await line.textContent()) ?? "";
    check(/a public form on GitHub: anybody can read this address there/.test(warns), `the line says before the press that the form is public (${warns})`);
    check(await link.evaluate((a) => /anybody can read/.test(document.getElementById(a.getAttribute("aria-describedby"))?.textContent ?? "")), "to a screen reader with the link");
    // A quiet line after the other offers, reached with the keyboard after them; the main button stays the main button.
    check((await suggest.locator(".story-todo .main-action .btn").first().textContent())?.trim() === "Copy what to report" && (await suggest.locator(".story-view .btn.primary:visible").count()) === 1, "what to report comes first, the one dark button");
    await suggest.locator(".details .lookups summary").last().focus();
    await suggest.keyboard.press("Tab");
    check(await link.evaluate((a) => a === document.activeElement), "the Tab key goes on to it after the withdrawal line");
    // Not where a label names the end, nor in a documented case, which everybody opens.
    for (const [what, route, answer] of [
      ["a trace that ends at a named exchange", "#/trace?txid=409803bb5e124fd028c0482027c7722e84ce55b78204b279d3a44aba5e7c1698&dir=forward&run=1", ".story-headline"],
      ["a documented case", `#/trace?${ex10}`, ".story-todo"],
    ]) {
      const p = await fresh();
      await p.goto(`${BASE}/?mock=1&suggest=1${route}`);
      await p.locator(answer).waitFor({ timeout: 30000 });
      await openLeads(p);
      await p.locator(".side-scroll .lead").first().click();
      await p.locator(".details .next-steps").first().waitFor({ state: "attached" });
      check((await p.locator(".suggest-name").count()) === 0 && (await p.locator(forms).count()) === 0, `${what} asks for no name`);
      await p.close();
    }
    // The demo's addresses are recorded or made up: it says what the app offers and opens no form.
    await suggest.goto(`${BASE}/?mock=1${batch}`);
    await suggest.reload();
    await suggest.locator(".story-todo").waitFor({ timeout: 30000 });
    await openLeads(suggest);
    await suggest.locator(".side-scroll .lead").first().click();
    await line.waitFor({ state: "attached", timeout: 30000 });
    check(/Suggest a name \(not in the demo\)$/.test(((await line.textContent()) ?? "").trim()) && (await suggest.locator(forms).count()) === 0, "the demo names the offer and has no link to the public form");
    await suggest.close();
  }

  // ---- Nothing followed past the address paid, and money stopped at the trace's own limit -------
  const stoppedAt = await fresh();
  await stoppedAt.goto(
    `${BASE}/?mock=1&debug=1&busy=stopped#/trace?chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&own=1&run=1`,
  );
  await stoppedAt.locator(".story-headline").waitFor({ timeout: 30000 });
  const said = await stoppedAt.locator(".story-answer").innerText();
  check(/Where your 250,000 USDT went from there is not known: the address has more than the 2,000 movements this trace reads of one address\./.test(said), "a trace stopped at the address paid says so in one sentence");
  check(!/could not go:|was not followed further/.test(said), "and in no second one");
  const readAll = stoppedAt.locator(".story-todo .story-further");
  check((await readAll.count()) === 1 && /^Read all of its movements and go on/.test(await readAll.innerText()), "one button reads on");
  check(/up to 3,000 movements instead of 2,000/.test(await stoppedAt.locator(".story-todo").innerText()), "and says how much more it reads");
  // One point alone is no picture of a payment: who paid stands beside it, and cannot be chosen.
  await showView(stoppedAt, "Graph");
  await stoppedAt.waitForTimeout(1500);
  const payer = await stoppedAt.evaluate(() => {
    const cy = window.__chaintrailCy;
    const [p, s] = [cy.nodes(".payer"), cy.nodes(".seed")];
    return { n: p.length, label: String(p.data("label")), left: p.position("x") < s.position("x"), level: Math.abs(p.position("y") - s.position("y")), at: p.renderedPosition() };
  });
  check(payer.n === 1 && /^Paid by\n0x/.test(payer.label) && payer.left && payer.level < 1, `the graph draws who paid beside the one point (${payer.label.replace("\n", " ")})`);
  const boxOf = (page) => page.evaluate(() => { const r = window.__chaintrailCy.container().getBoundingClientRect(); return { x: r.x, y: r.y }; });
  const board = await boxOf(stoppedAt);
  const listBefore = await stoppedAt.locator(".side").innerText();
  await stoppedAt.mouse.click(board.x + payer.at.x, board.y + payer.at.y);
  await stoppedAt.waitForTimeout(400);
  check((await stoppedAt.locator(".side").innerText()) === listBefore, "and the payer, outside the traced graph, cannot be chosen");
  const same = (listBefore.match(/more movements/g) ?? []).length + (listBefore.match(/same settings/g) ?? []).length;
  check(same <= 1, `the list beside it says once that the wallet has too many movements (${same})`);
  // A point chosen on the lit route leaves that route lit (before: its colour went, so one click changed the picture twice).
  const lit = await fresh();
  await lit.goto(`${BASE}/?mock=1&debug=1#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&hops=3&run=1`);
  await lit.locator(".story-headline").waitFor({ timeout: 30000 });
  await showView(lit, "Graph");
  await lit.waitForTimeout(1500);
  const route = () => lit.evaluate(() => window.__chaintrailCy.edges(".path").map((e) => e.id()).join());
  const litBefore = await route();
  const [base, on] = [await boxOf(lit), await lit.evaluate(() => window.__chaintrailCy.nodes(".path").not(".seed").not(".lead").first().renderedPosition())];
  await lit.mouse.click(base.x + on.x, base.y + on.y);
  await lit.waitForTimeout(500);
  const chosen = await lit.evaluate(() => window.__chaintrailCy.nodes(":selected").length);
  check(chosen === 1 && litBefore !== "" && (await route()) === litBefore, "a point chosen on the lit route leaves the route lit");
  await lit.close();
  const limited = await fresh();
  await limited.goto(`${BASE}/?mock=1#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=0&dir=forward&hops=3&run=1`);
  await limited.locator(".story-further").waitFor({ timeout: 30000 });
  const go = await limited.locator(".story-todo").innerText();
  check(/92\.72% of the money was not followed further: the trace stopped after 3 steps/.test(go) && /Follow it further \(up to 12 steps\)/.test(go), `a real part stopped at the limit has its way on (${go.replace(/\n+/g, " | ")})`);

  // ---- Whom to tell, where no exchange is named; and what a stop at the trace's limit means -------
  {
    const page = await fresh();
    await page.goto(`${BASE}/?mock=1#/trace?chain=tron&hash=5c08b1f7e92da346701bce58d3f94a6207e1bd85c6ea3f1940572bd86cf0a913&to=TFmSAxJXpHdHrB1GD3BGEefyctzSJ7LxJ1&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=forward&run=1`);
    await page.locator(".story-headline").waitFor({ timeout: 30000 });
    check(/If the money was stolen, report it in your country and attach this report\. If you sent it from an exchange or an app, tell them too\./.test(await page.locator(".story-todo").innerText()), "where the trace names no exchange, what to do says whom to tell in one plain line");
    await page.goto(`${BASE}/?mock=1#/trace?chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=backward&hops=3&addrs=20&run=1`);
    await page.locator(".story-headline").waitFor({ timeout: 30000 });
    check(!/report it/.test(await page.locator(".story-todo").innerText()), "and a trace backward tells nobody to report");
    await page.goto(`${BASE}/?mock=1${trace(2)}`);
    const limit = page.locator(".story-outcome", { hasText: "Stopped at an address labelled" }).getByText("it may have moved on").first();
    check(await limit.waitFor({ timeout: 30000 }).then(() => true, () => false), "a stop at the trace's limit says what that means for the money, in sight beside its share");
    await openSteps(page);
    await page.locator(".story-end summary").first().click();
    check(await page.getByText("(this trace's limit was reached here; the money may have moved on)", { exact: false }).first().isVisible(), "and the route's last step says it whole once opened");
    await page.close();
  }

  // ---- Swaps that paid other addresses (ADR-0161): one line under the bars, never above the answer ---
  {
    const swapped = await fresh();
    await swapped.goto(`${BASE}/?mock=1#/trace?chain=tron&hash=0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca&to=THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUE&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=forward&run=1`);
    // Nobody past the address paid is named: the shares and what to do are in sight, the route opens on a press.
    const next = swapped.locator(".story-after");
    await next.waitFor({ timeout: 20000 });
    check((await swapped.locator(".story-view .btn.primary").count()) === 1 && (await swapped.locator(".story-route").count()) === 0 && (await swapped.locator(".story-outcomes").first().isVisible()), "with every owner unknown the shares are in sight, with one main button and no route yet");
    const todo = swapped.locator(".story-todo");
    check(/report it in your country now/.test(await todo.innerText()) && !/whoever runs it/i.test(await todo.innerText()) && (await todo.locator("ol").evaluate((e) => e.getBoundingClientRect().bottom)) < 900 - 60, "what to do can be done by the person, and is on the first screen");
    await next.click();
    await swapped.locator(".story-route").waitFor({ timeout: 5000 }).catch(() => {});
    check((await swapped.locator(".story-route").count()) === 1, "pressed, the route to them is shown");
    const line = swapped.locator(".story-swapped");
    await line.waitFor({ timeout: 20000 });
    const text = (await line.textContent()) ?? "";
    check(/^3\.34% was swapped, and the other coin was paid to 4 other addresses/.test(text) && !/TRX/.test(text), `the swaps are one line, without the whole payments' amounts (${text})`);
    const top = (sel) => swapped.locator(sel).first().evaluate((e) => e.getBoundingClientRect().top);
    check((await top(".story-swapped")) > (await top(".story-outcomes")), "the bars stand above it");
    await line.getByRole("button", { name: "Who was paid" }).click();
    check((await swapped.locator(".swap-payees li a").count()) === 4 && (await swapped.locator(".swap-payees").isVisible()), "pressed, it shows each address with a trace that goes on from it");
    await swapped.close();
  }

  // ---- The address paid is itself a busy wallet (ADR-0066) -------------------------------------
  const busy = await fresh();
  await busy.goto(`${BASE}/?mock=1&busy=1#/`);
  await busy.locator("a.example-link", { hasText: "Tron: a USDT (TRC-20) payment followed onward" }).click();
  // A payment of a token its issuer can freeze: the freeze route leads, its place kept while the
  // address is read, and the busy wallet is a sentence of the answer with its note in a fold.
  await busy.locator(".story-headline").waitFor();
  const top0 = await busy.locator(".story-headline").evaluate((e) => e.getBoundingClientRect().top);
  await busy.locator(".story-view .freeze-route .callout").waitFor({ timeout: 10000 }).catch(() => {});
  const top1 = await busy.locator(".story-headline").evaluate((e) => e.getBoundingClientRect().top);
  check(Math.abs(top1 - top0) <= 40, `the headline keeps its place when the freeze line arrives (moved ${Math.round(top1 - top0)}px)`);
  check((await busy.locator(".callout.busy-start").count()) === 0, "the busy-wallet box does not stand before the freeze route");
  // The answer opens with where the money went, as the report's page one does; the shares come second.
  const clause = (await busy.locator(".story-answer .story-headline").textContent()) ?? "";
  check(/^(Your|The) money went to a busy wallet\. Its owner is not known\.$/.test(clause), `the answer says where the money went, its owner not known (${clause})`);
  const after = (await busy.locator(".story-answer .story-after-busy").textContent()) ?? "";
  check(/^Past that address(, as estimated shares| the trace could not go):/.test(after), `the shares follow as the second sentence (${after.slice(0, 80)})`);
  check(
    await busy.evaluate(() => {
      const line = document.querySelector(".story-view .freeze-route");
      const head = document.querySelector(".story-headline");
      return !!line && !!head && !!(line.compareDocumentPosition(head) & Node.DOCUMENT_POSITION_FOLLOWING);
    }),
    "the freeze route stands before the headline",
  );
  if (process.env.CT_E2E_PDF_DIR) await busy.screenshot({ path: join(process.env.CT_E2E_PDF_DIR, "busy-start-story.png") });

  // The headline says to report the address paid, so its button copies that address, not the details of an
  // end past it. It is the one dark button on the screen; the report to hand over is the second (ADR-0153).
  const buttonsOf = async (p) => {
    // On the screen, so in view: while the answer's own button is under the edge, the same one stands
    // in the bar (components/MainAction.tsx), and never both.
    const inView = () => p.locator(".board .btn.primary:visible").evaluateAll((all) =>
      all.filter((b) => { const r = b.getBoundingClientRect(); const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return top !== null && b.contains(top); }).map((b) => b.textContent ?? ""),
    );
    // The bar takes the button a frame or two after a scroll: up to 3 s on a slow machine.
    const settled = async () => {
      let now = await inView();
      for (let i = 0; i < 15 && now.length !== 1; i++) {
        await p.waitForTimeout(200);
        now = await inView();
      }
      return now;
    };
    const primary = await settled();
    const own = p.locator(".story-view .main-action .btn").first();
    if (await own.count()) {
      await own.scrollIntoViewIfNeeded();
      const now = await settled();
      check(now.length === 1, `one main button too with the answer's own in view (${now.join(" | ")})`);
    }
    await p.evaluate(() => Object.defineProperty(navigator, "clipboard", { value: { writeText: (s) => ((window.__copied = s), Promise.resolve()) }, configurable: true }));
    await p.locator(".story-view .btn:visible", { hasText: "Copy what to report" }).first().click();
    return { primary, copied: (await p.evaluate(() => window.__copied)) ?? "" };
  };
  {
    // At Advanced the board has tabs and no list button: the way past the busy wallet still opens by its own.
    for (const level of ["standard", "advanced"]) {
      const far = await fresh();
      await far.addInitScript((l) => localStorage.setItem("chaintrail-level", l), level);
      await far.goto(`${BASE}/?mock=1#/trace?chain=tron&hash=0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca&to=THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUE&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=forward&run=1`);
      const tab = far.getByRole("tab", { name: "Story", exact: true });
      await far.locator(".canvas, .story-headline").first().waitFor();
      if (await tab.count()) await tab.click();
      await far.locator(".story-headline").waitFor();
      const open = far.getByRole("button", { name: "Show how it got there" });
      const offered = await open.count();
      if (offered) await open.click();
      check(offered === 1 && (await far.locator(".story-route, .way").count()) > 0, `${level}: the way past a busy wallet opens by its button (${offered})`);
      await far.close();
    }
    const over = (await busy.locator(".story-places h2").innerText()).trim();
    check(over === "Where the money may have gone next, as estimated shares", `the shares past a busy wallet are said to be estimates in their heading (${over})`);
    const b = await buttonsOf(busy);
    check(b.primary.length === 1 && /^Copy what to report/.test(b.primary[0]), `one main button at a busy address paid (${b.primary.join(" | ")})`);
    check(/^DEMO, not a real trace[^\n]*\n\nThe payment traced/.test(b.copied) && /Report first: the address paid, T\w{33}/.test(b.copied) && !/Example Exchange/.test(b.copied), "it copies the payment and the address paid, no other end");
    const eth = await fresh();
    await eth.goto(`${BASE}/?mock=1&busy=1#/`);
    await eth.locator("a.example-link", { hasText: /^Ethereum:/ }).first().click();
    await eth.locator(".story-headline").waitFor();
    const e = await buttonsOf(eth);
    check(e.primary.length === 1 && /^Copy what to report/.test(e.primary[0]) && /Report first: the address paid, 0x/i.test(e.copied), `the same on Ethereum (${e.primary.join(" | ")})`);
    await eth.close();
  }

  // ---- A look-alike address at the start of an account trace (ADR-0059) -------------------------
  const alike = await fresh();
  await alike.goto(
    `${BASE}/?mock=1#/trace?chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&run=1`,
  );
  // In sight at once: that the address may be a copy, marked inferred. The two addresses open from it.
  const warned = alike.locator(".story-view .callout", { hasText: "Check the address you copied." }).first();
  await warned.waitFor();
  check(/Possibly a copy of an address this wallet used earlier \(address poisoning\)/.test(await warned.textContent()) && (await warned.locator(".basis.inference").count()) === 1, "a possible copy of an address is said first, marked inferred");
  await warned.getByText("Compare the two addresses").click();
  const notice = alike.locator(".callout.lookalike");
  await notice.waitFor();
  const noticeText = await notice.textContent();
  check(/First 4 and last 7 characters match/.test(noticeText), "the look-alike notice states the shared characters");
  check(/Possibly a copy of an address this wallet used earlier \(address poisoning\)/.test(noticeText) && (await notice.locator(".basis.inference").count()) === 1, "its reading is marked inferred and worded “possibly”");
  check(!/tricked|scam|no look-alike (was )?found/i.test(noticeText), "it never says the user was tricked, nor that no look-alike was found");
  const strong = await notice.locator(".alike").first().locator("strong").allTextContents();
  check(strong.join("|") === "57ef|a736456", "the two addresses are printed in full with the shared start and end set apart");
  if (process.env.CT_E2E_PDF_DIR) await alike.screenshot({ path: join(process.env.CT_E2E_PDF_DIR, "lookalike-story.png") });
  await notice.locator("summary", { hasText: "Details" }).first().click();
  check(/Not shown: which one is the copy/.test(await notice.textContent()), "what it does not establish opens in place");
  if (process.env.CT_E2E_PDF_DIR) await alike.screenshot({ path: join(process.env.CT_E2E_PDF_DIR, "lookalike-story-open.png") });

  // "Look one step past the sweep" only where the trace stopped at a sweep of deposits, never at a
  // busy wallet (ADR-0077: a hot wallet's next payment is the service's own). Where offered it is
  // the Story's main button, shown without opening anything (ADR-0048), and it starts a
  // one-step trace; past a service, nothing asks anyone to hold funds.
  {
    const p = await fresh();
    // A trace that ends at a busy wallet: no look past it; following on through it is marked.
    await p.goto(
      `${BASE}/?mock=1#/trace?txid=f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16&vout=0&dir=forward&run=1`,
    );
    await p.waitForSelector("button.story-outcome", { timeout: 20000 });
    const ends = p.locator("button.story-outcome");
    let offered = 0;
    let through = "";
    for (let i = 0; i < (await ends.count()); i++) {
      await ends.nth(i).click();
      offered += await p.locator(".story-view a", { hasText: "Look one step past the sweep" }).count();
      const on = p.locator(".story-actions a", { hasText: /^Trace onward through this (service|wallet)$/ });
      if (!through && (await on.count()) > 0) through = (await on.first().getAttribute("href")) ?? "";
    }
    check(offered === 0, "a busy wallet's end offers no look past the sweep");
    check(/via=service/.test(through), "“Trace onward through this wallet” starts a trace marked as past a service");
    if (through) {
      await p.goto(`${BASE}/?mock=1${through}`);
      await p.waitForSelector(".story-view", { timeout: 20000 });
      const box = p.locator(".story-view .callout.look-past");
      check(/^Traced on past a service\./.test((await box.first().textContent()) ?? ""), "a trace past a service says first that its ends are the service's own payments");
      const said = (await p.locator(".story-view").textContent()) ?? "";
      check(!/\bhold\b/.test(said), "nothing past a service asks anyone to hold the funds");
      check((await p.locator(".story-view a", { hasText: "Look one step past the sweep" }).count()) === 0, "no look past a sweep from a trace past a service");
    }
    await p.close();
  }
  {
    const p = await fresh();
    // All outputs of a payment: some ends are sweeps of deposits (consolidations), some payouts.
    await p.goto(`${BASE}/?mock=1#/trace?txid=628fb3f0cac80a37f14d54ffc7ab9e6c4e531cd58f87b8f8cb32b65d8e92f06a&dir=forward&run=1`);
    await p.waitForSelector(".story-headline", { timeout: 20000 });
    await openLeads(p);
    const sweep = p.locator(".lead", { hasText: "deposit swept together" }).first();
    await sweep.click();
    await p.waitForTimeout(300);
    const look = p.locator(".story-act a.btn", { hasText: "Look one step past the sweep" });
    check((await look.count()) === 1 && (await look.isVisible()), "an end at a sweep of deposits shows “Look one step past the sweep” as a button");
    const link = (await look.first().getAttribute("href").catch(() => null)) ?? "";
    check(/look=sweep/.test(link) && /hops=1(&|$)/.test(link), "the button starts the short one-step trace marked look=sweep");
    check((await p.locator(".story-view .btn.primary").count()) <= 1, "no second dark button at the end");
    check((await p.locator(".story-view a", { hasText: "Look one step past the sweep" }).count()) === 1, "the Story shows the button once");
    await p.locator(".lead", { hasText: "batch payout" }).first().click();
    await p.waitForTimeout(300);
    check((await p.locator(".story-view a", { hasText: "Look one step past the sweep" }).count()) === 0, "a batch payout's end offers no look past it");
    if (link) {
      await p.goto(`${BASE}/?mock=1${link}`);
      await p.waitForSelector(".story-view .callout.look-past", { timeout: 20000 });
      const said = (await p.locator(".story-view .callout.look-past").textContent()) ?? "";
      check(/^One step past the sweep\. The payment into the deposit address.* was swept/.test(said), `the short trace says where the deposit address was swept (${said.slice(0, 160)})`);
      check(!/\bhold\b/.test((await p.locator(".story-view").textContent()) ?? ""), "it asks no one to hold the funds");
    }
    await p.close();
  }
  // ---- The look past a sweep starts by itself where the answer is an unnamed deposit address (ADR-0077 addendum) ----
  {
    const SWEEP =
      "#/trace?chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&dir=forward&token=0xdac17f958d2ee523a2206206994597c13d831ec7&hops=8&addrs=60&hist=2000&run=1";
    const p = await fresh();
    // `&sweep=1`: the demo's largest end is a deposit address no label names; `&delay`: work takes that long.
    await p.goto(`${BASE}/?mock=1&sweep=1&delay=2500${SWEEP}`);
    await p.waitForSelector(".story-headline", { timeout: 30000 });
    const running = p.locator(".story-view .auto-look", { hasText: "Looking one step past the deposit address" });
    await running.waitFor({ timeout: 10000 });
    check((await running.locator("button", { hasText: "Stop" }).count()) === 1, "the look past the sweep starts by itself and can be stopped where it is said");
    const listed = await p
      .locator(".task-strip li", { hasText: "One step past the sweep, Ethereum" })
      .waitFor({ timeout: 5000 })
      .then(() => true, () => false);
    check(listed, "it is listed with the running work as its own task");
    const line = p.locator(".story-view .auto-look", { hasText: /One step further|Likely run by|emptied into/ });
    await line.waitFor({ timeout: 20000 });
    const said = (await line.textContent()) ?? "";
    check(/^Inferred\s*(One step further|Likely run by|It was emptied into)/.test(said.trim()), `its outcome is one line under the headline, marked inferred (${said.slice(0, 120)})`);
    check(/has no label|wallet labelled |too busy/.test(said), "the line says a label as a label, or that nothing is labelled");
    check((await p.locator(".story-view a", { hasText: "Look one step past the sweep" }).count()) === 0, "the button is not shown a second time at that end");
    check((await p.locator(".story-more .auto-look-read a", { hasText: "Open the short trace" }).count()) === 1, "the short trace itself opens from “Details”");
    const head = (await p.locator(".story-headline").textContent()) ?? "";
    check(!/[Oo]ne step further/.test(head) && /reached unnamed wallets that behave like a service/.test(head), "the trace's own answer is unchanged");
    // Saved into a case, the look is still there (before: gone, with the button offering it again).
    await p.getByRole("button", { name: "Save to case…" }).click();
    await p.getByRole("button", { name: "Save", exact: true }).click();
    await p.getByRole("link", { name: "Open the saved trace" }).click();
    await p.waitForSelector(".saved-record", { timeout: 15000 });
    await showView(p, "Story");
    const again = ((await p.locator(".story-view .auto-look").first().textContent({ timeout: 10000 }).catch(() => "")) ?? "").trim();
    check(again !== "" && again.includes(said.trim().slice(10, 60)), `the saved trace still says what the look found (${again.slice(0, 100)})`);
    check((await p.locator(".story-view a", { hasText: "Look one step past the sweep" }).count()) === 0, "and does not offer the same look again");
    await p.close();
    // Where the answer's end is named, or is a busy wallet, nothing starts.
    const q = await fresh();
    await q.goto(`${BASE}/?mock=1${SWEEP}`);
    await q.waitForSelector(".story-headline", { timeout: 30000 });
    await q.waitForTimeout(800);
    check((await q.locator(".story-view .auto-look").count()) === 0, "no look starts where a label already names the answer's end");
    await q.close();
  }
  // ---- Backward, an end at a likely service offers "Trace further back anyway", marked (ADR-0077 addendum) ----
  {
    const p = await fresh();
    await p.goto(
      `${BASE}/?mock=1#/trace?chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&dir=backward&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&hops=3&addrs=20&hist=2000&run=1`,
    );
    await p.waitForSelector(".story-headline", { timeout: 30000 });
    await openLeads(p);
    const ends = p.locator(".lead", { hasText: "busy wallet" });
    let link = "";
    let title = "";
    for (let i = 0; i < (await ends.count()) && !link; i++) {
      await ends.nth(i).click();
      await p.waitForTimeout(250);
      const a = p.locator(".story-actions a", { hasText: "Trace further back anyway" });
      if ((await a.count()) > 0) {
        link = (await a.first().getAttribute("href")) ?? "";
        title = (await a.first().getAttribute("title")) ?? "";
      }
    }
    check(/dir=backward/.test(link) && /via=service/.test(link), "a backward end at a likely service offers “Trace further back anyway”, marked as past a service");
    check(/mixes many customers' money/.test(title), "with the pooled-funds warning before it is pressed");
    if (link) {
      await p.goto(`${BASE}/?mock=1${link}`);
      await p.waitForSelector(".story-view .callout.look-past", { timeout: 30000 });
      const said = (await p.locator(".story-view .callout.look-past").first().textContent()) ?? "";
      check(/^Traced further back past a service\..*the service wallet's own sources.*not where the traced money came from as separate coins/.test(said), `its result says first what lies behind a service (${said.slice(0, 120)})`);
    }
    await p.close();
  }
  // ---- A trace on from a lead of several transfers, and none where the history limit stops it (ADR-0088 part C) ----
  {
    const p = await fresh();
    // SDNY, backward: the largest open lead came in 7 transfers. The trace on follows all 7 as one
    // trace of several starts (ADR-0095), and offers each single transfer in a fold.
    await p.goto(
      `${BASE}/?mock=1#/trace?chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=backward&hops=3&run=1`,
    );
    await p.waitForSelector("button.story-outcome", { timeout: 20000 });
    // A step of several payments has two dates: each stays whole, on two rows at most, in its column.
    await openSteps(p);
    for (const width of [1440, 1280, 1024]) {
      await p.setViewportSize({ width, height: 900 });
      await p.waitForTimeout(200);
      const dates = await p.locator(".story-line-date").evaluateAll((all) =>
        all.map((d) => {
          const row = parseFloat(getComputedStyle(d).lineHeight);
          const days = [...d.querySelectorAll(".story-line-day")].map((x) => x.getBoundingClientRect());
          const box = d.getBoundingClientRect();
          return { days: days.length, whole: days.every((r) => r.height < row * 1.5 && r.right <= box.right + 1), rows: Math.round(box.height / row) };
        }),
      );
      check(dates.some((d) => d.days === 2) && dates.every((d) => d.whole && d.rows <= 2), `dates of a step stay whole at ${width} px (${JSON.stringify(dates)})`);
    }
    await p.setViewportSize({ width: 1440, height: 900 });
    const ends = p.locator("button.story-outcome");
    let part = null;
    for (let i = 0; i < (await ends.count()) && !part; i++) {
      await ends.nth(i).click();
      const a = p.locator(".story-actions a", { hasText: "Trace further back (all 7 transfers)" });
      if ((await a.count()) > 0) part = (await a.first().getAttribute("href")) ?? "";
    }
    check(
      part !== null && /hash=bdf55993/.test(part) && (new URLSearchParams(part.split("?")[1] ?? "").get("more") ?? "").split(",").length === 6,
      "a lead of 7 transfers is traced further back whole: the largest first, the other 6 as more starts, said as “all 7 transfers”",
    );
    const said = (await p.locator(".story-todo").textContent()) ?? "";
    check(/Follows all 7 transfers together: 8,963,326\.\d\d USDT\./.test(said), "the Story says plainly that the trace takes the whole lead");
    const others = p.locator(".story-todo details.other-transfers");
    await p.locator(".story-more-actions > summary").click();
    await others.locator("summary").click();
    check((await others.locator("summary").textContent()) === "One transfer on its own", "a single transfer is still offered, in a fold");
    check((await others.locator("a").count()) === 7, "each transfer can be traced on its own (7 links)");
    // The lead's card in the results panel says the same.
    await openLeads(p);
    await p.locator(".side-scroll li.lead", { hasText: "8,963,326" }).first().click();
    await p.waitForTimeout(300);
    const card = (await p.locator(".details").first().textContent()) ?? "";
    check(/Trace further back \(all 7 transfers\)/.test(card) && /One transfer on its own/.test(card), "the lead's card says “all 7 transfers” and offers the single ones");
    await p.close();
  }
  {
    const p = await fresh();
    // Exchange 10 as it was recorded before its exchange had a name (fixtures/earlier): its busy wallet
    // counts far more token transfers than the trace reads, so no trace on through it is offered; the
    // form is, to raise the limit first.
    const earlier = await readFile(join(root, "fixtures/earlier/eth_trace_exchange10.json"), "utf8");
    await p.route(/eth_trace_exchange10-[^/]*\.js$/, (r) => r.fulfill({ contentType: "text/javascript", body: `export default ${earlier}` }));
    await p.goto(
      `${BASE}/?mock=1#/trace?chain=ethereum&hash=0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b&to=0x8bb65fb263585d04a139d4213cc6a96637fd1fc5&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&hops=3&run=1`,
    );
    await p.waitForSelector("button.story-outcome", { timeout: 20000 });
    const ends = p.locator("button.story-outcome");
    let busy = "";
    let form = "";
    let through = false;
    for (let i = 0; i < (await ends.count()); i++) {
      await ends.nth(i).click();
      const note = p.locator(".story-todo .too-busy");
      if ((await note.count()) === 0) continue;
      busy = (await note.first().textContent()) ?? "";
      form = (await note.first().locator("a").getAttribute("href").catch(() => null)) ?? "";
      through = (await p.locator(".story-actions a", { hasText: /^Trace onward through this (service|wallet)$/ }).count()) > 0;
    }
    check(/^Most likely too busy to follow: the source counts at least 10,000 token transfers at this address/.test(busy), "a busy wallet past the history limit says it is most likely too busy to follow");
    check(!through, "no trace on through it is offered there");
    check(form !== "" && !/run=1/.test(form) && /via=service/.test(form), "the trace form is offered, filled in and not run");
    await p.close();
  }
  // ---- A transaction with likely change (ADR-0081): the payment is the main choice -------------
  {
    const p = await browser.newPage();
    p.on("pageerror", (e) => errors.push(e.message));
    const tx = "a82d60986dda7b3cde8a480a73d0be6a3b07b4554bfe7a93e87637f5b5ae2c08";
    await p.goto(`${BASE}/?mock=1#/tx/${tx}`);
    await p.waitForSelector(".payment-flow", { timeout: 20000 });
    const main = p.locator(".page a.btn.primary");
    check((await main.count()) === 1 && /^Follow this money: [\d.,]+ BTC to /.test((await main.getAttribute("aria-label")) ?? "") && (await p.locator("h1").textContent()) === "Which address did you pay?", "the transaction page asks which address was paid, the payment its main button");
    check(/vout=0(&|$)/.test((await main.getAttribute("href")) ?? ""), "and that button traces the payment output alone, not the likely change");
    check((await p.locator(".page a.btn.primary", { hasText: "Follow it" }).count()) === 0, "every output is no longer the main button");
    check((await p.locator(".tx-ways a", { hasText: "the likely change too" }).count()) === 1, "every output is still there, said as including the change");
    const box = (await p.locator(".page-head, .page header").first().textContent()) ?? "";
    check(/likely the sender’s own change/.test(box) && !/Output #/.test(box), "in plain words, the change still said as likely");
    check((await p.locator(".looks-like").count()) === 1 && (await p.locator(".looks-like details").count()) === 0, "and what the transaction looks like in one sentence, the rest at Advanced");
    // The trace form warns when every output, the change too, is asked for.
    await p.goto(`${BASE}/?mock=1#/trace?txid=${tx}&dir=forward`);
    await p.waitForSelector(".change-warning", { timeout: 20000 });
    check(/^Output #1 looks like change back to the sender/.test((await p.locator(".change-warning").textContent()) ?? ""), "the trace form says output #1 is likely change");
    await p.fill('input[data-field="vout"]', "0");
    await p.waitForTimeout(200);
    check((await p.locator(".change-warning").count()) === 0, "and says nothing once one output is chosen");
    await p.close();
  }
  // ---- Names begin with what is shown (as axe's "label-content-name-mismatch") ----
  // Every control named by an aria-label carries its visible words in that name, so a voice
  // control user can say what they see; and no fold's line holds a button.
  {
    const p = await fresh();
    const mismatched = () =>
      p.evaluate(() => {
        const norm = (s) => s.toLowerCase().replace(/…/g, " ").replace(/\s+/g, " ").trim();
        const words = (e) => {
          const parts = [];
          const walk = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
          for (let n = walk.nextNode(); n; n = walk.nextNode()) {
            const el = n.parentElement;
            if (el?.closest("[aria-hidden='true'], .sr-only, title")) continue;
            parts.push(n.textContent ?? "");
          }
          return norm(parts.join(" "));
        };
        const controls = "button, a[href], summary, [role=button], [role=link], [role=option], [role=tab], [role=menuitem], [role=checkbox], [role=radio], [role=switch]";
        const out = [];
        for (const e of document.querySelectorAll("[aria-label]")) {
          if (!e.matches(controls) || !e.getClientRects().length) continue;
          const seen = words(e);
          if (!seen) continue;
          const name = norm(e.getAttribute("aria-label") ?? "");
          // Every visible piece, in the order drawn, is in the name.
          let at = 0;
          const ok = seen.split(/ (?=\S)/).every((w) => {
            const k = name.indexOf(w, at);
            if (k < 0) return false;
            at = k + w.length;
            return true;
          });
          if (!ok) out.push(`${e.tagName.toLowerCase()} “${seen.slice(0, 40)}” named “${name.slice(0, 60)}”`);
        }
        for (const s of document.querySelectorAll("summary")) if (s.querySelector("button, a[href]")) out.push(`a button inside the line of a fold: “${(s.textContent ?? "").slice(0, 40)}”`);
        return out;
      });
    for (const [what, url] of [
      ["Bitcoin forward", trace()],
      ["Tron backward", "#/trace?chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=backward&hops=3&addrs=20&run=1"],
    ]) {
      for (const level of ["standard", "advanced"]) {
        await p.goto(`${BASE}/?mock=1${url}`);
        await p.evaluate((l) => localStorage.setItem("chaintrail-level", l), level);
        await p.reload();
        await p.locator("[data-handover-report]:visible").first().waitFor({ timeout: 20000 });
        const bad = [];
        for (const name of level === "advanced" ? ["Story", "Graph", "Route", "River", "Timeline"] : ["Story", "Graph", "Route", "River"]) {
          await p.getByRole("tab", { name, exact: true }).click();
          await p.waitForTimeout(500);
          bad.push(...(await mismatched()).map((x) => `${name}: ${x}`));
        }
        check(bad.length === 0, `${what}, ${level}: every control's name holds its visible words, and no fold's line holds a button${bad.length ? `: ${bad.slice(0, 4).join(" | ")}` : ""}`);
      }
    }
    await p.close();
  }

  {
    // Small windows: the answer and the head of its picture stay in view (ADR-0202), the closed
    // panel counts what the Story counts, and "Edit" shows the settings of the answer on screen.
    const p = await fresh();
    const card = `#/trace?txid=${TXID}&vout=1&dir=forward&hops=2&run=1`;
    const pictureHead = async () => (await p.locator(".story-route h2").first().boundingBox()) ?? { y: 1e6, height: 0 };
    for (const [w, h] of [
      [1280, 800],
      [1024, 768],
    ]) {
      await p.setViewportSize({ width: w, height: h });
      await p.goto(`${BASE}/?mock=1${card}`);
      await p.reload();
      await p.locator(".story-outcomes li").first().waitFor({ timeout: 20000 });
      let bar = await pictureHead();
      check(bar.y + bar.height <= h, `${w} x ${h}: the answer and the head of its picture are in view when the trace opens`);
      await p.locator("[data-handover-report]:visible").first().click();
      await p.locator("[data-about-skip]").click();
      await p.locator(".verify-panel, .verdict").first().waitFor({ timeout: 20000 });
      await p.waitForTimeout(1500);
      bar = await pictureHead();
      check(bar.y + bar.height <= h, `${w} x ${h}: and still after the report has asked a second source (its bottom at ${Math.round(bar.y + bar.height)})`);
    }
    // A look-alike address is said before the bars, in one line, and both are on the first screen.
    for (const [w, h] of [
      [1280, 800],
      [1024, 768],
    ]) {
      await p.setViewportSize({ width: w, height: h });
      await p.goto(`${BASE}/?mock=1`);
      await p.getByText("Ethereum: a USDT payment", { exact: false }).first().click();
      await p.locator(".story-outcomes li").first().waitFor({ timeout: 20000 });
      // Both places in one reading: the freeze line above can arrive between two of them.
      const above = await p.evaluate(() => {
        const [alike, bars] = [document.querySelector(".story-alike"), document.querySelector(".story-outcomes li")];
        return /address poisoning/.test(alike?.textContent ?? "") && alike.getBoundingClientRect().bottom <= bars.getBoundingClientRect().top;
      });
      const bar = await pictureHead();
      check(above, `${w} x ${h}: a look-alike address is said before the answer's bars`);
      check(bar.y + bar.height <= h, `${w} x ${h}: and the head of the picture is still in view under it`);
      await p.locator(".story-alike button").click();
      check(await p.locator("#story-lookalike").evaluate((e) => e.contains(document.activeElement) || e === document.activeElement), "its button goes to the two addresses");
      await p.locator("[data-handover-report]:visible").first().click();
      await p.locator("[data-about-skip]").click();
      await p.locator(".verify-panel").first().waitFor({ timeout: 20000 });
      check(/demo/i.test((await p.locator(".verify-panel > h3").first().textContent().catch(() => "")) ?? ""), `${w} x ${h}: a check that confirmed nothing says why without a press`);
    }
    // The closed panel's button at Standard says the Story's count, not the trade's "leads".
    const toggle = p.locator(".rail-toggle");
    await showView(p, "Graph");
    await toggle.waitFor({ timeout: 10000 });
    if ((await toggle.getAttribute("aria-expanded")) === "true") await toggle.click();
    const waiting = (await toggle.textContent()) ?? "";
    check(/place/.test(waiting) && !/\d leads?\b/.test(waiting), `the closed panel names what waits in it in the Story's words: “${waiting.trim()}”`);
    // Another id typed over this one: the demo shows that id's recorded trace, traced back.
    await p.setViewportSize({ width: 1440, height: 900 });
    await p.goto(`${BASE}/?mock=1${card}`);
    await p.reload();
    await p.locator(".fold-line").click();
    await p.locator("form.trace-form input").first().fill("3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd");
    await p.locator('form.trace-form button[type="submit"]').click();
    // The old answer has such a line too: wait for the new one's.
    await p.locator(".fold-text", { hasText: /^\s*Backward/ }).waitFor({ timeout: 20000 });
    const line = (await p.locator(".fold-text").textContent()) ?? "";
    check(/^Backward from 3f036f/.test(line.trim()), `the line over the new answer says how it was traced: “${line.trim().slice(0, 60)}”`);
    await p.locator(".fold-line").click();
    const back = p.locator("form.trace-form").getByRole("button", { name: "Where did it come from?" });
    check((await back.getAttribute("aria-pressed")) === "true", "and Edit opens the form with that direction, not the one typed before");
    await p.close();
  }

  // ---- The line down to another part of the money is whole: no date stands on it ------------------------
  for (const [what, query] of [
    ["a part after the payment", "chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward"],
    ["Colonial Pipeline", "txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&dir=forward&vout=1&hops=2"],
  ])
    for (const width of [1440, 1280]) {
      const p = await browser.newPage({ viewport: { width, height: 900 } });
      await p.goto(`${BASE}/?mock=1#/trace?${query}&run=1`);
      await p.waitForSelector(".way-drop", { state: "attached", timeout: 20000 });
      await p.waitForTimeout(600);
      const seen = await p.evaluate(() => {
        const drops = [...document.querySelectorAll(".way-drop")].map((e) => e.getBoundingClientRect());
        const on = (d, e) => { const r = e.getBoundingClientRect(); return r.left < d.right && r.right > d.left && r.top < d.bottom && r.bottom > d.top; };
        const words = [...document.querySelectorAll(".way-date, .way-leg b, .way-words > *")];
        return { drops: drops.length, over: drops.flatMap((d) => words.filter((e) => on(d, e)).map((e) => e.textContent)) };
      });
      check(seen.drops > 0 && seen.over.length === 0, `${what}, ${width} px: the line to another part is whole (${seen.drops})${seen.over.length ? `; over it: ${seen.over.join(" | ")}` : ""}`);
      await p.close();
    }

  check(errors.length === 0, `no console errors${errors.length ? `: ${errors.slice(0, 2).join(" | ")}` : ""}`);
  await browser.close();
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
console.log("\nStory checks passed.");
