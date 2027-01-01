#!/usr/bin/env node
// Browser checks of the glossary and of Standard/Advanced view (ADR-0036 stage 4) in mock mode
// (no network): the glossary lists its words by section, filters them, opens at the word a
// link names with that word's rule printed under it, and follows "See also"; the switch in the
// top bar is remembered, shows rule ids and a page's data source only in Advanced view, and
// leaves a page's own content as it was. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4181);
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";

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
  // These checks are about the graph: open traces on it, as a returning user who chose it would (ADR-0041).
  await page.addInitScript(() => localStorage.setItem("chaintrail-board-view", "graph"));
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const inView = (selector) =>
    page.$eval(selector, (e) => {
      const r = e.getBoundingClientRect();
      return r.bottom > 0 && r.top < window.innerHeight;
    });
  const level = () => page.getByRole("switch", { name: "Advanced" });

  // The whole glossary, by section, reached from the top bar.
  await page.goto(`${BASE}/?mock=1#/`);
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("link", { name: "Glossary", exact: true }).click();
  await page.waitForSelector(".glossary-entry");
  const all = await page.$$eval(".glossary-entry", (els) => els.length);
  check(all >= 50, `the glossary lists its words (${all})`);
  check((await page.$$eval(".glossary-group h2", (els) => els.length)) === 6, "in six sections");
  check(
    (await page.locator(".nav-more-list a", { hasText: "Glossary" }).getAttribute("aria-current")) === "page" &&
      (await page.locator(".nav-more-open.current").count()) === 1,
    "the top bar marks the glossary as the page shown (under More)",
  );
  check(!(await page.$(".glossary-entry.current")), "no word is picked out when none was asked for");
  // The short meaning first; the longer text opens in place (ADR-0055, ADR-0085).
  const folds = await page.$$eval(".glossary-more", (els) => ({ n: els.length, open: els.filter((d) => d.open).length }));
  check(folds.n >= 20 && folds.open === 0, `a word's longer text is folded until asked for (${folds.n} folds, ${folds.open} open)`);
  const shown = await page.evaluate(() => document.querySelector(".glossary").innerText.split(/\s+/).filter(Boolean).length);
  check(shown < 3000, `the glossary shows the short form first (${shown} words on screen)`);

  // Finding a word.
  await page.getByLabel("Find a word").fill("peel");
  const peel = await page.$$eval(".glossary-entry h3", (els) => els.map((e) => e.textContent));
  check(peel.includes("Peel chain") && peel.length < all, `typing filters the words (${peel.length} for "peel")`);
  await page.getByLabel("Find a word").fill("zzzz");
  check(
    (await page.$$(".glossary-entry")).length === 0 && (await page.getByText("No word matches.").count()) === 1,
    "and says when none matches",
  );
  await page.getByLabel("Find a word").fill("whirlpool");
  check(
    (await page.$$eval(".glossary-entry h3", (els) => els.map((e) => e.textContent))).includes("CoinJoin"),
    "a word is found by a rule behind it",
  );

  // A link to one word opens the page at it, with its rule as the engine lists it.
  await page.goto(`${BASE}/?mock=1#/glossary/change`);
  await page.waitForSelector("#term-change.current");
  check(await inView("#term-change"), "a link to a word opens the glossary at that word");
  const change = await page.$eval("#term-change", (e) => e.textContent);
  check(
    (await page.$eval("#term-change details", (d) => d.open)) &&
      change.includes("Address reuse (weight 0.95)") &&
      change.includes("What it does not establish") &&
      change.includes("TRACING.md §3.2"),
    "with the rule that decides it: thresholds, limits and where the method is written",
  );
  check(!(await page.$(".rule-id")), "Standard view shows no rule ids");

  // "See also" goes to the other word.
  await page.locator("#term-change").getByRole("link", { name: "Peel chain" }).click();
  await page.waitForSelector("#term-peel-chain.current");
  check(
    (await page.evaluate(() => location.hash)) === "#/glossary/peel-chain" &&
      (await inView("#term-peel-chain")) &&
      !(await page.$("#term-change.current")),
    "“See also” opens the other word",
  );
  await page.goBack();
  await page.waitForSelector("#term-change.current");
  check(await inView("#term-change"), "and Back returns to the first");

  // A word with longer text opens with it shown (ADR-0085).
  await page.goto(`${BASE}/?mock=1#/glossary/fact`);
  await page.waitForSelector("#term-fact.current");
  check(
    (await page.$eval("#term-fact .glossary-more", (d) => d.open)) && (await page.$$eval(".glossary-more[open]", (els) => els.length)) === 1,
    "a link to a word opens its longer text, and only its own",
  );

  // A word that does not exist says so and shows everything.
  await page.goto(`${BASE}/?mock=1#/glossary/no-such-word`);
  await page.waitForSelector(".glossary-entry");
  check((await page.getByText("There is no entry “no-such-word”.").count()) === 1, "an unknown word says so");

  // Advanced view: a switch, remembered, that adds rule ids here.
  await page.goto(`${BASE}/?mock=1#/glossary/change`);
  await page.waitForSelector("#term-change.current");
  check((await level().getAttribute("aria-checked")) === "false", "the Advanced switch starts off");
  await level().focus();
  await page.keyboard.press("Space");
  check((await level().getAttribute("aria-checked")) === "true", "and turns on from the keyboard");
  check(
    (await page.$$eval("#term-change .rule-id", (els) => els.map((e) => e.textContent))).includes("change"),
    "Advanced view shows each rule's id",
  );
  check(
    (await page.$eval("#term-change", (e) => e.textContent.replace(/\s*· rule id change/, ""))) === change,
    "and nothing else about the word changes",
  );
  await page.reload();
  await page.waitForSelector("#term-change.current");
  check((await level().getAttribute("aria-checked")) === "true", "the choice is remembered");

  // A looked-up page says where its data came from, and its output numbers, only in Advanced view; the
  // addresses on it are the same.
  const content = () => page.$$eval(".page-inner .payment-flow a.mono", (els) => els.map((e) => e.textContent).filter((x) => !x.includes("…")).join("\n"));
  await page.goto(`${BASE}/?mock=1#/tx/${TXID}`);
  await page.waitForSelector(".source-line");
  await page.waitForSelector(".page-inner .payment-flow a.mono");
  check(
    /^Data source: .+\. Received \d{4}-\d\d-\d\d \d\d:\d\d UTC/.test(await page.$eval(".source-line", (e) => e.textContent)),
    "Advanced view names a page's data source and when it was received",
  );
  const advancedContent = await content();
  await level().click();
  check((await level().getAttribute("aria-checked")) === "false", "the switch turns off again");
  check(!(await page.$(".source-line")), "Standard view leaves the data source out");
  check(advancedContent !== "" && (await content()) === advancedContent, "the page has the same addresses in both views");
  check(!/#\d|block [\d,]+/.test(await page.locator(".page-inner .payment-flow").innerText()), "Standard view leaves output and block numbers out");
  check((await page.evaluate(() => localStorage.getItem("chaintrail-level"))) === null, "Standard view leaves nothing stored");

  // A word on a page opens its meaning there, and its link goes to the glossary.
  await page.goto(`${BASE}/?mock=1#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&run=1`);
  await page.locator(".story-view .term").first().click({ timeout: 30000 });
  await page.waitForSelector(".term-pop");
  const target = await page.$eval(".term-pop a", (a) => a.getAttribute("href"));
  await page.click(".term-pop a");
  await page.waitForSelector(".glossary-entry.current");
  check((await page.evaluate(() => location.hash)) === target, "a word's meaning links to its glossary entry");
  check(!(await page.$(".term-pop")), "and closes when the link is followed");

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
console.log("\nGlossary checks passed.");
