#!/usr/bin/env node
// Browser checks of the first run without a setup wall (ADR-0042) in mock mode with
// `&nokey=1` (Ethereum answers as before an Alchemy key is saved): the start page says what
// can be traced now and offers the key in place; a trace that needs the key shows its setup
// where the trace stopped (one card, no trip to Settings), takes a pasted endpoint address,
// and runs by itself once the key is saved; Bitcoin and Tron never ask. Run after
// `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4184); // its own port: none of the other scripts uses it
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
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });

  // The start page: what works now, and the one key the rest needs.
  await page.goto(`${BASE}/?mock=1&nokey=1#/`);
  await page.waitForSelector(".readiness-list");
  const states = await page.$$eval(".readiness-list .readiness-state", (els) => els.map((e) => e.textContent));
  check(
    JSON.stringify(states) === JSON.stringify(["Ready", "Ready", "Needs one free key"]),
    `Bitcoin and Tron are ready, Ethereum needs a key (${states.join(", ")})`,
  );
  check((await page.locator(".example-note").count()) === 1, "the Ethereum example says it needs the key");
  const example = await page.locator("a.example-link", { hasText: "Exchange 10" }).getAttribute("href");
  // A card is one link with a short name; its sentences and the key note describe it (ADR-0085).
  const card = page.getByRole("link", { name: /^Exchange 10 hack/ });
  const described = await card.evaluate((a) =>
    (a.getAttribute("aria-describedby") ?? "")
      .split(" ")
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" "),
  );
  check((await card.count()) === 1 && /Needs the free Alchemy key/.test(described), "a documented case's card has a short name and its sentences as description");
  await page.getByRole("button", { name: "Set it up now" }).click();
  check((await page.locator("#ready-setup .key-setup").count()) === 1, "the key's setup opens on the start page");
  await page.waitForTimeout(800);
  const inView = await page.evaluate(() => {
    const r = document.getElementById("ready-setup")?.getBoundingClientRect();
    // Clear of the top bar, not under its edge (ADR-0085).
    const bar = document.querySelector(".topbar")?.getBoundingClientRect().bottom ?? 0;
    return !!r && r.top >= bar + 4 && r.top < window.innerHeight;
  });
  check(inView, "the opened setup is scrolled into view");

  // A look-up that fails is said under the start page's box, tied to it.
  await page.fill("#hero-search", "nonsense");
  await page.locator("#hero-search").press("Enter");
  await page.locator(".search-hero .error").waitFor();
  const tied = await page.evaluate(() => {
    const input = document.getElementById("hero-search");
    const msg = document.querySelector(".search-hero .error");
    const a = input?.getBoundingClientRect();
    const b = msg?.getBoundingClientRect();
    return {
      described: !!msg && input?.getAttribute("aria-describedby") === msg.id && input?.getAttribute("aria-invalid") === "true",
      under: !!a && !!b && b.top >= a.bottom && b.top - a.bottom < 24,
      banner: document.querySelectorAll(".app-main > .search-error").length,
    };
  });
  check(tied.described, "the message describes the box, which is marked invalid");
  check(tied.under && tied.banner === 0, "the message is right under the box, not at the top of the page");

  // A trace that needs the key: its setup where the trace stopped, then the trace by itself.
  await page.goto(`${BASE}/?mock=1&nokey=1${example}`);
  await page.waitForSelector(".key-setup");
  check((await page.locator(".key-setup").count()) === 1, "one key setup where the trace stopped");
  check(!(await page.$(".key-setup + .error, .error[role=alert]")), "no error box beside it");
  await page.fill(".key-setup input", "https://eth-mainnet.g.alchemy.com/v2/abcdefghijklmnopqrstuvwxyz123456");
  await page.getByRole("button", { name: "Save and continue" }).click();
  await page.waitForFunction(() => !document.querySelector(".key-setup input"), null, { timeout: 15000 }).catch(() => null);
  const stillAsks = await page.locator(".key-setup input").count();
  check(stillAsks === 0, "a pasted endpoint address is taken and the setup closes");
  await page.waitForFunction(() => document.querySelector(".side-scroll .lead") !== null, null, {
    timeout: 15000,
  }).catch(() => null);
  check((await page.locator(".side-scroll .lead").count()) > 0, "the trace ran by itself once the key was saved");

  // A recovery phrase never stays in a box, pasted or typed, on the start page or on "connected?".
  const PHRASE = "abandon ability able about above absent absorb abstract absurd abuse access accident";
  for (const [where, box] of [["#/", "header input:not([type=checkbox])"], ["#/connect", "textarea"]]) {
    for (const way of ["pasted", "pasted with words in front", "typed"]) {
      const other = await browser.newPage();
      await other.goto(`${BASE}/?mock=1${where}`);
      await other.waitForSelector(box);
      const input = other.locator(box).first();
      await input.fill("");
      if (way === "typed") await other.keyboard.type(PHRASE);
      else
        await input.evaluate((el, text) => {
          const data = new DataTransfer();
          data.setData("text", text);
          if (el.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }))) el.setRangeText(text);
        }, way === "pasted" ? PHRASE : `my recovery phrase is ${PHRASE}`);
      await other.waitForTimeout(200);
      // Typed, it goes with the twelfth word's third letter; what is typed after that is no phrase.
      check(PHRASE.endsWith(await input.inputValue()) && (await input.inputValue()).length < 6 && (await other.locator("[data-secret-warning]").count()) === 1, `a recovery phrase ${way} at ${where} is taken out again, with a warning (${await input.inputValue()})`);
      if (where === "#/" && way === "pasted") {
        await input.press("Enter");
        await other.waitForTimeout(200);
        check(!(await other.locator("body").innerText()).includes("Paste a transaction id or an address first"), "Enter after it adds no second notice");
        await other.evaluate(() => (location.hash = "#/labels"));
        await other.waitForTimeout(400);
        check((await other.locator("[data-secret-warning]").count()) === 0, "the notice goes with its page");
      }
      await other.close();
    }
  }

  // A settings file that cannot be read: said with its folder, and set aside with one button.
  {
    const other = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    await other.goto(`${BASE}/?mock=1&damaged=1#/settings`);
    const box = other.locator("[data-settings-damaged]");
    await box.waitFor({ timeout: 10000 });
    check(((await box.textContent()) ?? "").includes("nothing is written over it"), "a damaged settings file is said, and that it is kept");
    await box.getByRole("button", { name: "Set it aside and start fresh" }).click();
    await other.locator("[data-settings-aside]").waitFor({ timeout: 5000 });
    check((await box.count()) === 0, "set aside, the page says where it is now and what to do next");
    await other.close();
  }

  // The start page now says Ethereum is ready (the key is kept for this page in demo mode).
  await page.evaluate(() => (location.hash = "#/"));
  await page.waitForSelector(".readiness-list");
  const after = await page.$$eval(".readiness-list .readiness-state", (els) => els.map((e) => e.textContent));
  check(after[2] === "Ready", `Ethereum is ready after the key (${after.join(", ")})`);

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
console.log("\nKey setup checks passed.");
