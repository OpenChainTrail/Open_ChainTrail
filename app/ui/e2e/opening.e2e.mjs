#!/usr/bin/env node
// Runs the script that checks an installed app (`app/src-tauri/src/open_check.js`, ADR-0157) in the
// built page, in mock mode (no network). The installers are only opened after a merge, which takes
// half an hour: a button that script presses and that is renamed or gone is found here, before.
// Run after `npm run build`:  npm run e2e -- opening

import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4233); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const TRACE = "#/trace?txid=fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264&vout=1&dir=forward&hops=3&run=1";
const SCRIPT = readFileSync(join(root, "../src-tauri/src/open_check.js"), "utf8");
// What `tools/open_installer.py` waits for (its STEPS).
const STEPS = ["the start page", "a stored trace", "its graph", "a saved report (html)", "a saved report (pdf)"];
const LIMIT_MS = 60_000;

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
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  const steps = [];
  let waiting = "the page";
  let end;
  const ended = new Promise((r) => (end = r));
  // The program's side of it: it hears the steps, and writes down the name of each saved report.
  await page.exposeFunction("openCheckSays", (said) => {
    if (said === "done") end(null);
    else if (said.failed) end(said.failed);
    else if (said.step) steps.push(said.step);
    else if (said.waiting) waiting = said.waiting;
  });
  page.on("download", (d) => page.evaluate((name) => window.__OPEN_CHECK__.saved.push(name), d.suggestedFilename()));
  await page.addInitScript(`if (location.protocol !== "about:") {
    window.__OPEN_CHECK__ = { traceLink: ${JSON.stringify(TRACE)}, saved: [] };
    // Under a name of its own: with Tauri's the page would take itself for the desktop app.
    window.__openCheckInvoke__ = (_, { payload }) => window.openCheckSays(payload);
    ${SCRIPT.replace("window.__TAURI_INTERNALS__.invoke", "window.__openCheckInvoke__")}
  }`);
  await page.goto(`${BASE}/?mock=1#/`);
  let timer;
  const late = new Promise((r) => (timer = setTimeout(() => r(`no answer in ${LIMIT_MS / 1000} seconds, waiting for ${waiting}`), LIMIT_MS)));
  const why = await Promise.race([ended, late]);
  clearTimeout(timer);
  for (const s of STEPS) check(steps.includes(s), `the opening check sees ${s}`);
  check(why === null, `the opening check goes to its end${why ? `: ${why}` : ""}`);
  await browser.close();
} catch (e) {
  check(false, `the script ran to its end: ${e.message}`);
} finally {
  server.kill();
}
console.log(failures.length === 0 ? "\nThe opening check fits the page." : `\n${failures.length} failed`);
process.exit(failures.length === 0 ? 0 : 1);
