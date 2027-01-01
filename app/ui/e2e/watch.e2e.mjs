#!/usr/bin/env node
// Browser checks of watched wallets (ADR-0199), in mock mode (no network): the notice, the start
// page's list, and the button on an address's page.
// Run after `npm run build`:  npm run e2e -- watch

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4232); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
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
  const page = await browser.newPage({ viewport: { width: 1280, height: 860 }, deviceScaleFactor: 2 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  const shot = async (name) => process.env.CT_E2E_SHOTS && page.screenshot({ path: join(process.env.CT_E2E_SHOTS, `${name}.png`) });

  await page.goto(`${BASE}/?mock=1&watch=moved`);
  const notice = page.locator(".watch-notice");
  await notice.waitFor();
  check(/Money left a wallet you watch, .*1,250\.50 ETH to 0x222/.test(await notice.innerText()), "the notice says what left which wallet, and where to");
  const rows = page.locator(".watched");
  await rows.nth(1).waitFor();
  check((await rows.count()) === 2, "the start page lists both wallets");
  check(/1 payment out/.test(await rows.nth(0).innerText()), "the one that paid says so");
  check(/No ETH, USDT or USDC has left/.test(await rows.nth(1).innerText()), "the quiet one names the coins that were looked for");
  const follow = (await rows.nth(0).getByRole("link", { name: "Follow it" }).getAttribute("href")) ?? "";
  check(follow.includes("ab".repeat(32)) && follow.includes("0x2222"), "the payment leads to its trace");
  await shot("watch-start");

  await notice.getByRole("button", { name: "OK" }).click();
  await notice.waitFor({ state: "detached" });
  check((await rows.count()) === 2 && (await page.locator(".watched.moved").count()) === 0, "once seen, the notice goes and the list stays");
  await rows.nth(1).getByRole("button", { name: /Stop watching/ }).click();
  await page.waitForFunction(() => document.querySelectorAll(".watched").length === 1);
  check(true, "a wallet is taken off the list");

  await rows.nth(0).locator(".watched-head a").click();
  const button = page.locator(".watch-this button");
  await button.waitFor();
  check((await button.innerText()) === "Stop watching", "its own page knows that it is watched");
  await button.click();
  await page.getByRole("button", { name: "Watch this wallet" }).click();
  await page.getByText("You will be told when money leaves it.").waitFor();
  check(true, "the button on an address's page puts it on the list again");
  await shot("watch-address");

  await page.goto(`${BASE}/?mock=1`);
  await page.getByRole("heading", { name: "Where did the money go?" }).waitFor();
  check((await page.locator(".watched, .watch-notice").count()) === 0, "nobody who watches nothing sees any of it");

  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto(`${BASE}/?mock=1&watch=moved&phone=1`);
  await rows.nth(1).waitFor();
  const wide = await page.evaluate(() => document.querySelector(".page").scrollWidth - document.querySelector(".page").clientWidth);
  check(wide <= 0, "at 390 px nothing is wider than the window");
  check(errors.length === 0, `no errors in the console${errors.length ? `: ${errors.join("; ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.error(e);
} finally {
  server.kill();
}
if (failures.length) {
  console.error(`${failures.length} failed`);
  process.exit(1);
}
