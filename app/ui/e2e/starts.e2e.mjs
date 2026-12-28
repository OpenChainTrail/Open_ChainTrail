#!/usr/bin/env node
// Browser checks of a trace from several starts (ADR-0095), in mock mode (no network), on the
// made-up Ethereum trace of three payments of which one pays into another: the Story says first
// how many payments and their sum, and that the money that passed from one start into another
// is counted once; the leads panel lists that money apart, its card says why, shows no share and
// offers no trace onward; the graph marks every start; a lead reached in several transfers
// offers one follow-up of all of them, whose link carries the other transfers as more starts and
// opens as one trace; an address page's ticked payments give a link that traces them together;
// the trace form adds a payment row. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4198); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const USDT = "0xdac17f958d2ee523a2206206994597c13d831ec7";
// The three payments of fixtures/synthetic-eth_trace_several.json (made-up; the second pays the
// address the third pays too, with money the first brought).
const STARTS = [
  ["0xc0f02169005f24854de4ad31eafe1613e90ec7f8f71b0c7eeda9f76bc80745b5", "0x9176305c8732df3b2b2f2f2d14938d53db53b606"],
  ["0xf769760803ae3d657e28f4fc859eb2c87e32e26539285a21bdd30069e76c7451", "0xab78f723759c3a2d30da2568a238d137552c20a9"],
  ["0x583f3cd956ed57804b508cf03dfc114e71971044e1ddd2b1664169170a75e526", "0xab78f723759c3a2d30da2568a238d137552c20a9"],
];
// The recorded Tron trace of a documented case, backward (fixtures/tron_trace_sdny.json).
const SDNY =
  "chain=tron&hash=80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6&to=TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&dir=backward&hops=3";
const BTC_TX = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const TRACE = `chain=ethereum&hash=${STARTS[0][0]}&to=${STARTS[0][1]}&dir=forward&token=${USDT}&more=${STARTS.slice(1)
  .map((s) => s.join("~"))
  .join(",")}`;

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
const shot = async (page, name) => {
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, name) });
};
try {
  await waitForServer();
  const browser = await launchBrowser();
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2, colorScheme: "light" });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const text = async (sel) => ((await page.locator(sel).first().textContent()) ?? "").replace(/\s+/g, " ");

  // ---- The Story: the starts first ----------------------------------------------------------------
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const starts = await text(".story-starts-line");
  check(/3 payments, 65,000\.00 USDT in all\./.test(starts), "the Story says first how many payments and their sum");
  check(
    /25,000\.00 USDT of that passed from one start into another, so it is counted once: 40,000\.00 USDT is followed here\./.test(starts),
    "it says what passed from one start into another is counted once",
  );
  const story = await text(".story-headline");
  check(
    (await page.evaluate(() => {
      const a = document.querySelector(".story-starts-line");
      const b = document.querySelector(".story-headline");
      return !!a && !!b && (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
    })) && !/\byour\b/i.test(starts),
    "the starts line comes before the headline and never says “your”",
  );
  check(/87\.5\d?% is still held/.test(story), "shares are of the amount the starts hold once (87.5% still held)");
  check(/\+ 2 more · 3 payments, 65,000\.00 USDT in all/.test(await text(".trace-form-folded .fold-text")), "the folded form names the first start and “+ 2 more”");
  await page.locator(".story-more > summary").click();
  await shot(page, "story-several-starts.png");

  // ---- The money counted at another start: listed apart, no share, no follow-up --------------------
  const leadsFold = page.locator("aside.side details.side-leads > summary");
  if (await leadsFold.count()) await leadsFold.click();
  const toggle = page.getByRole("button", { name: /Counted at another start: 1 payment/ });
  check(await toggle.isVisible(), "the leads panel lists the money counted at another start apart");
  await toggle.click();
  const section = page.locator('section[aria-label="Counted at another start"]');
  check(/It is followed from that start, so it is not counted or followed twice\./.test((await section.textContent()) ?? ""), "its section says why it is not counted twice");
  const row = section.locator("li.lead").first();
  check(!/%/.test((await row.textContent()) ?? ""), "its row shows an amount and no share");
  await row.click();
  await page.waitForTimeout(300);
  const card = page.locator(".side-details");
  const cardText = ((await card.textContent()) ?? "").replace(/\s+/g, " ");
  check(/Counted at another start/.test(cardText) && /This money came from one of the trace's starts and went into a payment that is itself another start\./.test(cardText), "its card says what it is, in the words of the rule");
  check(
    (await card.locator("[data-act=follow]").count()) === 0 && (await card.getByRole("link", { name: /Trace (onward|further)|Start a new trace/ }).count()) === 0,
    "its card offers no trace onward",
  );

  // ---- The graph: every start marked ---------------------------------------------------------------
  await page.getByRole("tab", { name: "Graph", exact: true }).click();
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  const seeds = await page.evaluate(() => window.__chaintrailCy.nodes(".seed").map((n) => String(n.data("label"))));
  check(seeds.length === 2, `the graph marks every start's address (${seeds.length} points for 3 payments to 2 addresses)`);
  check(
    seeds.some((s) => s.includes("30,000.00")) && seeds.some((s) => s.includes("35,000.00")),
    "each start point carries what was paid to it, not the whole sum",
  );

  // ---- A lead reached in several transfers: one follow-up of all of them --------------------------
  // The recorded Tron trace of a court case, traced back: its largest source paid in seven transfers.
  await page.goto(`${BASE}/?mock=1#/trace?${SDNY}&run=1`);
  await page.reload();
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const fold = page.locator("aside.side details.side-leads > summary");
  if (await fold.count()) await fold.click();
  const all = card.getByRole("link", { name: /Trace further back \(all 7 transfers\)/ }).first();
  const rows = page.locator(".side-scroll li.lead");
  for (let i = 0, n = await rows.count(); i < n && !(await all.isVisible()); i++) {
    await rows.nth(i).click();
    await page.waitForTimeout(150);
  }
  check(await all.isVisible(), "a source that paid in seven transfers offers “Trace further back (all 7 transfers)”");
  check(/Follows all 7 transfers together: 8,963,326\.12 USDT\./.test(((await card.textContent()) ?? "").replace(/\s+/g, " ")), "a line says what that follows: all seven, 8,963,326.12 USDT");
  check(!/1 of 7/.test((await card.textContent()) ?? ""), "the card no longer offers “1 of 7”");
  check((await card.locator("details").filter({ hasText: "One transfer on its own" }).count()) > 0, "a single transfer is still offered, in a fold");
  await all.scrollIntoViewIfNeeded();
  await shot(page, "details-all-transfers.png");
  const link = (await all.getAttribute("href")) ?? "";
  const more = new URLSearchParams(link.split("?")[1] ?? "").get("more") ?? "";
  check(more.split(",").length === 6 && more.split(",").every((m) => /^[0-9a-f]{64}~T[1-9A-HJ-NP-Za-km-z]{33}~\d+/.test(m)), "its link carries the other six transfers as more starts, each with its share");
  await all.click();
  await page.waitForFunction(() => /[?&]more=/.test(window.location.hash));
  await page.locator(".trace-form-folded .fold-text, .trace-form").first().waitFor({ timeout: 30000 });
  check(/[?&]more=/.test(page.url()), "the follow-up opens a trace whose link keeps the more starts");

  // ---- The form: add another payment ----------------------------------------------------------------
  await page.goto(`${BASE}/?mock=1#/trace?chain=ethereum&hash=${STARTS[0][0]}&to=${STARTS[0][1]}&token=${USDT}`);
  await page.reload();
  const add = page.locator("[data-act=add-payment]");
  await add.waitFor({ timeout: 15000 });
  await add.click();
  check((await page.locator("[data-field=more-0]").count()) > 0, "“Add another payment” adds a row to the trace form");

  // ---- An address page: tick payments, trace them together -------------------------------------------
  await page.goto(`${BASE}/?mock=1#/ethereum/address/${STARTS[0][1]}`);
  await page.reload();
  const boxes = page.locator("td.tick-cell input[type=checkbox]");
  await boxes.first().waitFor({ timeout: 15000 });
  const n = await boxes.count();
  // Tick payments until two go together (one asset, one direction): the bar then offers the trace.
  const together = page.locator("[data-act=trace-together]");
  let ticked = 0;
  for (let i = 0; i < n && !(await together.isVisible()); i++) {
    await boxes.nth(i).check();
    ticked++;
    if (ticked > 1 && !(await together.isVisible())) {
      await boxes.nth(i).uncheck();
      ticked--;
    }
  }
  check(await together.isVisible(), "two ticked payments of one asset give “Trace these 2 payments together”");
  check(/Trace these 2 payments together/.test((await together.textContent()) ?? ""), "the button says how many");
  check(((await page.locator(".tick-bar-line").textContent()) ?? "").trim().length > 0, "one line says what that traces");
  check(/\bmore=/.test((await together.getAttribute("href")) ?? "") && /dir=forward|^(?!.*dir=backward)/.test((await together.getAttribute("href")) ?? ""), "its link is a forward trace with the second payment as one more start");
  check(
    await boxes.first().evaluate((el) => !!(el.getAttribute("aria-label") || el.closest("label") || el.labels?.length)),
    "each tick box has a name a screen reader says",
  );
  await page.locator(".tick-bar").scrollIntoViewIfNeeded();
  await shot(page, "address-ticked.png");

  // On Bitcoin a payment out can be ticked too: its outputs to other addresses are the starts.
  await page.goto(`${BASE}/?mock=1#/address/bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq`);
  const outs = page.getByRole("checkbox", { name: /^Trace together: the payment out/ });
  await outs.first().waitFor({ timeout: 10000 });
  await outs.nth(0).check();
  await outs.nth(1).check();
  check(/paid other addresses, change to a new address included/.test((await page.locator(".tick-bar").textContent()) ?? ""), "two payments out of a Bitcoin address can be traced together, and the line says what that follows");
  await page.getByRole("checkbox", { name: /^Trace together: the payment in/ }).first().check();
  check(/payments in or payments out, not both/.test((await page.locator(".tick-bar").textContent()) ?? ""), "a payment in beside them is refused with the reason");
  const wide = await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1);
  check(wide, "the page does not scroll sideways with the bar shown");

  // An account transaction's page opens with the box that follows its payment: one transfer,
  // one button with the focus; several transfers, a row each, and ticks of different assets
  // are refused in words.
  await page.goto(`${BASE}/?mock=1#/tron/tx/26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13`);
  await page.waitForSelector(".follow-box", { timeout: 15000 });
  check((await page.locator('.follow-box [data-act="follow"]').count()) === 1, "a transaction of one transfer has one \"Follow it\" button");
  await page.goto(`${BASE}/?mock=1#/ethereum/tx/0xa6af382cafb137182c399f5172663c94e1bad6ccdadf2c495ccf2938d1398b1e`);
  await page.waitForSelector(".follow-box .follow-rows input", { timeout: 15000 });
  const ticks = page.locator(".follow-rows input");
  check((await ticks.count()) >= 2, "a transaction of several transfers lists each with a tick box");
  await ticks.nth(0).check();
  await ticks.nth(1).check();
  check((await page.locator('.follow-box [data-act="trace-together"]').count()) === 0 && ((await page.locator(".follow-box .tick-bar").textContent()) ?? "").trim().length > 0, "ticked transfers of two assets are not traced together, and the box says why");

  // A link opened from outside asks before it traces (mock mode asks only with &ask=1): the form
  // is filled in, one "Trace" button, no result until it is pressed.
  {
    const cold = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    await cold.goto(`${BASE}/?mock=1&ask=1#/trace?${TRACE}&run=1`);
    await cold.waitForSelector(".retrace-ask", { timeout: 15000 });
    check((await cold.locator(".story-headline").count()) === 0, "a trace link opened from outside shows no result and asks first");
    await cold.locator(".retrace-ask button").click();
    check(await cold.waitForSelector(".story-headline", { timeout: 30000 }).then(() => true, () => false), "\"Trace\" then runs it");
    await cold.close();
  }

  // A trace asked for in this window starts by itself, also where an opened link would ask
  // (&ask=1): the link clicked and the trace's full link are spelled differently, and the
  // press still counts.
  {
    const warm = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    const ran = async (what) => {
      const done = await warm.waitForSelector(".story-headline", { timeout: 30000 }).then(() => true, () => false);
      check(done && (await warm.locator(".retrace-ask").count()) === 0, `${what} starts the trace without asking again`);
    };
    await warm.goto(`${BASE}/?mock=1&ask=1#/ethereum/tx/${STARTS[0][0]}`);
    await warm.waitForSelector('.follow-box [data-act="follow"]', { timeout: 15000 });
    await warm.locator('.follow-box [data-act="follow"]').first().click();
    await ran("\"Follow it\" on a transaction page");
    await warm.goto(`${BASE}/?mock=1&ask=1#/`);
    await warm.locator(".example", { hasText: "Run trace" }).first().locator("a.example-link").click();
    await ran("the start page's \"Run trace\"");
    // The start page's "Recently opened" names that trace without running it: its result, still
    // held, is shown again with "Trace again", never an empty form.
    await warm.goto(`${BASE}/?mock=1&ask=1#/`);
    await warm.locator('a[href*="trace?"]:not([href*="run=1"])').first().click();
    const again = await warm.waitForSelector(".story-headline", { timeout: 15000 }).then(() => true, () => false);
    check(again && (await warm.locator(".retrace-ask").count()) === 0 && (await warm.getByText("Trace again").count()) > 0, "a recently opened trace shows its held result again, with \"Trace again\"");
    await warm.goto(`${BASE}/?mock=1&ask=1#/tx/${BTC_TX}`);
    await warm.locator("a", { hasText: "Follow the payment to" }).first().click();
    await ran("Bitcoin's \"Follow the payment to\"");
    await warm.close();
  }

  // A link to another trace that does not run by itself (the start page's recent list, Back to
  // it) never leaves the earlier trace's result under it, on either trace page.
  {
    const p = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    const other = "4a5e1e4baab89f3a32518a88c31bc87f618f76673e2cc77ab2127b7afdeda33b";
    const line = () => p.locator(".fold-text").innerText();
    await p.goto(`${BASE}/?mock=1#/trace?txid=${other}&dir=forward`);
    await p.waitForSelector(".trace-form input[name=txid]");
    await p.fill(".trace-form input[name=txid]", BTC_TX);
    await p.click(".trace-form button[type=submit]");
    await p.waitForSelector(".story-headline");
    check((await line()).includes(BTC_TX.slice(0, 8)), "the line above a result names its own trace");
    await p.goBack();
    await p.waitForSelector(".trace-form input[name=txid]");
    check((await p.locator(".story-headline").count()) === 0, "Back to a trace that was never run shows no other trace's result");
    check((await p.inputValue(".trace-form input[name=txid]")) === other, "and its own transaction in the form");
    await p.goForward();
    await p.waitForSelector(".story-headline");
    check((await line()).includes(BTC_TX.slice(0, 8)), "Forward shows the result again under its own name");
    await p.goto(`${BASE}/?mock=1#/trace?${TRACE}&run=1`);
    await p.waitForSelector(".story-headline");
    await p.goto(`${BASE}/?mock=1#/trace?${SDNY}`);
    await p.waitForSelector(".trace-form input[name=hash]");
    check((await p.locator(".story-headline").count()) === 0, "the same on the page for Ethereum and Tron");
    await p.goto(`${BASE}/?mock=1#/trace?${SDNY}&run=1`);
    await p.waitForSelector(".story-headline");
    await p.goto(`${BASE}/?mock=1#/trace?${SDNY}`);
    await p.waitForTimeout(500);
    check((await p.locator(".story-headline").count()) === 1, "a result stays under its own link");
    await p.close();
  }

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} several-starts check(s) failed`);
  process.exit(1);
}
console.log("\nall several-starts checks passed");
