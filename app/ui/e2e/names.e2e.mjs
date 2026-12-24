#!/usr/bin/env node
// Browser checks of the names ChainTrail reads out of a contract's code (ADR-0127), in mock mode
// (no network), on the demo trace the service's own test writes
// (fixtures/synthetic-eth_trace_deposit_code.json: made-up payments into a contract that has a
// listed code): the Story names the service as inferred, says what ties the contract to it and
// what to do, and never as a fact; the contract's own page says the same with its level, what
// was counted and the rule. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4201); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const PAID = "0x1d6e90b34fa7c258e0b9437d6a1cf825940be37d5f8a62c1047e9bd35a8f60c2";
const WALLET = "0x93ae47d10c6b28f5e0d7431a5fb8c2960e14d7a3";
const CONTRACT = "0x2e70b9c4583fd16a7b0498ecf2d35a61c80fe41d";
const USDT = "0xdac17f958d2ee523a2206206994597c13d831ec7";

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
  if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, name), fullPage: false });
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

  // ---- The Story of a payment into such a contract --------------------------------------------------
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?chain=ethereum&hash=${PAID}&to=${WALLET}&token=${USDT}&dir=forward&run=1`);
  await page.locator(".story-headline").waitFor({ timeout: 30000 });
  const headline = await text(".story-headline");
  check(/reached an address likely one of “Example Exchange”, an exchange \(inferred\)/.test(headline), "the Story's answer names the exchange, as likely and inferred");
  const story = await text(".story-layer");
  check(/its contract code ties it to an address labelled Example Exchange \(inferred, medium confidence\)/.test(story), "what you can do now says the contract's code ties it to the exchange, with the level");
  check(!/how it moved the (funds|money)/.test(story), "it is never said to be known by how it moved the money");
  await shot(page, "code-story.png");

  // ---- The contract's own page --------------------------------------------------------------------
  await page.goto("about:blank");
  await page.goto(`${BASE}/?mock=1&debug=1#/account?chain=ethereum&address=${CONTRACT}`);
  const note = page.locator("section.deposit-code");
  await note.waitFor({ timeout: 15000 });
  const said = await text("section.deposit-code");
  check(/Likely a customer's deposit address at Example Exchange/.test(said), "the contract's page says whose customer's deposit address it likely is");
  check(/Inferred, medium confidence/.test(said) && (await note.locator(".basis.inference").count()) === 1, "it is marked as inferred, with its level");
  await note.locator("details.fold > summary").first().click();
  const more = await text("section.deposit-code details.fold");
  check(/52,400 contracts on Ethereum had exactly this code/.test(more) && /465 of them were seen paying out/.test(more), "the fold says what was counted");
  check(/Anyone can make a contract with the same code, so this is a lead, not proof/.test(more), "and what the code does not show");
  await shot(page, "code-address.png");

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} name check(s) failed`);
  process.exit(1);
}
