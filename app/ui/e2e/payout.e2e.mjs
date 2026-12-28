#!/usr/bin/env node
// Browser checks of a payment into SideShift and the payment out possibly made for it (ADR-0134),
// in mock mode (no network), on the demo trace the service's own test writes
// (fixtures/synthetic-eth_trace_payout_match.json: real amounts and times, made-up addresses and
// ids): the Story says it as possible and inferred with its chance, the trace still ends at
// SideShift, nothing is followed before "Follow the …" is pressed, and the trace that starts there
// says first where it comes from. Run after `npm run build`:  npm run e2e -- payout

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4220); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const PAID_IN = "0x22562bfa644a259de9060763a78817b0ea33460c5618374845ba30d5c20e8784";
const GIVEN = "0x6e2a305fff53e5bdbe8734b77feee88535f2c5e5";
// Another payment into SideShift, with a made-up row of its own list of swaps for it (ADR-0143).
const LISTED_IN = "0x84cd7e30f2c1b0d452aeb8075d814baa6c813447461715b37ffba0eee423ac40";
const LISTED_AT = "0x3015fb4516e49b56bbc96cf374fe021aa11cab9a";
const OUT = "7bedb688ea7f5cfeacce01d54498f8de2880fdf4c2c191b1eba062bea30c51d2";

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

  await page.goto(`${BASE}/?mock=1&debug=1&carry=1#/trace?chain=ethereum&hash=${PAID_IN}&to=${GIVEN}&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const note = await text(".payout-match");
  check(/Possibly paid out as 1,436\.55 USDT on Tron, 82 seconds later/.test(note) && (await page.locator(".story-outcomes > li").first().locator(".payout-match .basis.inference").count()) === 1, "the Story has a line on the payment out under SideShift's own row, marked as inferred");
  check(
    /0\.9625 ETH went into SideShift, which swaps one coin for another\. It was possibly paid out as 1,436\.55 USDT on Tron, 82 seconds later, to \S+ \(inferred, 99% likely\)/.test(note),
    "it says possibly, inferred and how likely",
  );
  check(/^>99\.99%\s*SideShift swap service/.test((await text("button.story-outcome")).trim()) && /reached an address labelled SideShift/.test(await text(".story-headline")), "the trace's own end is still SideShift, by its label");
  await page.waitForTimeout(1500);
  check((await page.locator(".carry-on").count()) === 0, "nothing is followed by itself");
  check((await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)) === true, "the page is not wider than the window");
  await shot(page, "payout-story.png");
  await page.locator(".payout-match summary").first().click();
  check(/worked out, not recorded/.test(await text(".payout-match")) && /only its records can/.test(await text(".payout-match")), "the rest on click says what it does not show");
  await shot(page, "payout-story-open.png");

  const wide = await page.locator(".payout-match").evaluate((e) => e.getBoundingClientRect().right <= e.parentElement.getBoundingClientRect().right + 1);
  check(wide, "a whole transaction id does not push the note out of its column");
  await page.getByRole("tab", { name: "Graph" }).click();
  await page.waitForTimeout(1200);
  await shot(page, "payout-graph.png");
  await page.getByRole("tab", { name: "Story" }).click();

  await page.setViewportSize({ width: 390, height: 844 });
  check((await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)) === true, "on a phone's width nothing is cut off");
  await shot(page, "payout-phone.png");
  await page.setViewportSize({ width: 1280, height: 900 });

  await page.locator(".story-todo .main-action .follow-payout").click();
  await page.waitForFunction((h) => window.location.hash.includes(h), OUT, { timeout: 5000 });
  const at = await page.evaluate(() => window.location.hash);
  check(/chain=tron/.test(at) && /via=payout/.test(at), "\"Follow the 1,437 USDT\" is a new trace on Tron that is marked as one from a possible payment");
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  check(/^\s*Starts at a payment only possibly made for this money\./.test(await text(".story-view .look-past")), "the new trace says first where it comes from");
  await shot(page, "payout-followed.png");

  await page.goto(`${BASE}/?mock=1&debug=1&carry=1&listed=1#/trace?chain=ethereum&hash=${LISTED_IN}&to=${LISTED_AT}&dir=forward&run=1`);
  await page.locator(".payout-match").waitFor({ timeout: 30000 });
  const listed = await text(".payout-match");
  check(/It was possibly paid out as 260 USDT on Ethereum, 84 seconds later, to \S+ \(inferred\): SideShift's own list of swaps has one of exactly this amount at that time\./.test(listed), "a swap in the service's own list is said as possible, inferred and on whose word");
  check((await page.locator(".story-todo .main-action .btn.primary.follow-payout").count()) === 1, "and can be followed from there");
  await page.locator(".payout-match summary").first().click();
  check(/names no address and no transaction/.test(await text(".payout-match")), "the rest on click says what the list does not hold");
  await shot(page, "payout-listed.png");

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} payout check(s) failed`);
  process.exit(1);
}
console.log("\nall payout checks passed");
