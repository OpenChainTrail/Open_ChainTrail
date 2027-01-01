#!/usr/bin/env node
// Browser checks of the Accuracy page (ADR-0040) in mock mode (no network): reached from the
// top bar, it has one h1, the three marks, a card for every measured row with its counts as
// measured, never a percentage the measurement withheld, the facts checks and the list of what
// is not measured; a link to one row opens the page at it; a lead's glossary entry
// says how its rule did where it was tested and links to that test. Its numbers are checked
// against the generated files, so a stale copy fails here too. Run after `npm run build`.

import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4183);
const BASE = `http://127.0.0.1:${PORT}`;
// A recorded Bitcoin trace whose leads include a service stopped by its activity.
const rates = JSON.parse(readFileSync(join(root, "src/lib/errorRates.json"), "utf8"));
const checks = JSON.parse(readFileSync(join(root, "src/lib/factChecks.json"), "utf8"));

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
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });

  await page.goto(`${BASE}/?mock=1#/`);
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("link", { name: "Accuracy", exact: true }).click();
  await page.waitForSelector(".acc-row");
  check((await page.locator("h1").count()) === 1, "the page has one h1");
  // The page's own styles apply (a lost brace once nested them all under another rule).
  check((await page.$eval(".acc-bar", (e) => getComputedStyle(e).display)) === "flex", "the page's styles apply");
  check((await page.locator(".acc-kinds .basis").count()) === 3, "it shows the three marks: fact, inferred, label");
  const cards = await page.$$eval(".acc-row", (els) => els.map((e) => ({ id: e.id, text: e.textContent ?? "" })));
  check(cards.length === rates.rows.length, `a card for every measured row (${cards.length} of ${rates.rows.length})`);
  for (const row of rates.rows) {
    const card = cards.find((c) => c.id === `acc-${row.id}`);
    if (!card) {
      check(false, `${row.id}: no card`);
      continue;
    }
    check(card.text.includes(`${row.n - row.errors} of ${row.n}`), `${row.id}: its counts as measured`);
    if (row.rate === null) check(!/\d%/.test(card.text.split("More about this measurement")[0]), `${row.id}: no percentage where none was printed`);
    else check(card.text.includes(`${row.rate.errors_pct}%`), `${row.id}: the printed rate`);
  }
  const total = checks.sets.reduce((a, s) => a + s.traces, 0);
  const facts = await page.locator("#acc-facts").locator("..").textContent();
  check(facts.includes(`${total} recorded traces`), `the facts checks give the set's size (${total})`);
  check(facts.includes("One wrong fact stops the release"), "and say a wrong fact stops a release");
  check((await page.$$(".acc-not dt")).length === rates.not_measured.length, "every decision not measured is listed");

  // A link to one row opens the page at it.
  const id = rates.rows[1].id;
  await page.goto(`${BASE}/?mock=1#/accuracy/${id}`);
  await page.waitForSelector(".acc-row.current");
  check((await page.$eval(".acc-row.current", (e) => e.id)) === `acc-${id}`, "a link to a row marks that row");
  check(
    await page.$eval(".acc-row.current", (e) => {
      const r = e.getBoundingClientRect();
      return r.top >= -2 && r.top < window.innerHeight;
    }),
    "and scrolls it into view",
  );
  check(await page.$eval(".acc-row.current .acc-detail", (d) => d.open), "with its full measurement open");

  // A tested rule's glossary entry says how the rule did, and links to the test (ADR-0188).
  await page.goto(`${BASE}/?mock=1#/glossary`);
  await page.waitForSelector(".acc-tested", { state: "attached" });
  {
    const text = await page.$eval(".acc-tested", (e) => e.textContent ?? "");
    check(text.includes("not the chance that this lead is right"), "the glossary says a test is not one lead's chance");
    const href = await page.$eval(".acc-tested a", (a) => a.getAttribute("href"));
    await page.$eval(".acc-tested a", (a) => a.click());
    await page.waitForSelector(".acc-row.current");
    check((await page.evaluate(() => location.hash)) === href, "and links to the test on the Accuracy page");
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
console.log("\nAccuracy checks passed.");
