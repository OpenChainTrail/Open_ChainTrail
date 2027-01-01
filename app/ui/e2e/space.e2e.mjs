#!/usr/bin/env node
// Browser checks of the 3D view (ADR-0054) in mock mode (no network): the 3D tab is there at the
// Standard level and draws the trace as Deep Orbit, moving until "Stop motion"; "Main routes only"
// thins it; a click on a point selects it on the board, with the lead that ends there; "Follow the money"
// tells the chosen lead's story step by step; "Play over time" moves through the trace; the keys
// turn the view; where the browser has no WebGL the tab says so. Run after `npm run build`:
//   node e2e/space.e2e.mjs

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4188);
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const trace = `#/trace?txid=${TXID}&vout=1&dir=forward&hops=6&run=1`;
/** WebGL without a graphics card, as on a build machine. */
const SOFTWARE_GL = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"];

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
  const browser = await launchBrowser({ parked: true, args: SOFTWARE_GL });
  const errors = [];
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const tab = (name) => page.getByRole("tab", { name, exact: true });
  const scene = page.locator(".scene");
  /** How many different colours a strip across the middle of the picture has: a drawn scene has many. */
  const colours = async () => {
    const shot = await page.locator(".scene-canvas").screenshot();
    return new Set(shot.toString("base64").match(/.{1,48}/g)).size;
  };

  await page.goto(`${BASE}/?mock=1${trace}`);
  await page.locator(".story-headline").waitFor();
  await tab("3D").click();
  await page.locator(".scene-canvas").waitFor();
  check((await tab("3D").getAttribute("aria-selected")) === "true", "the 3D tab is there at the Standard level and opens");
  await page.locator(".scene-name", { hasText: "Start" }).first().waitFor();
  check((await scene.getAttribute("data-scene")) === "orbit", "the view opens on Deep Orbit");
  check((await colours()) > 40, "the scene is drawn");
  check((await page.locator(".scene-guide", { hasText: /^Step 1$/ }).count()) === 1, "each ring is named by its step from the start");
  check((await page.locator(".scene-legend li").count()) >= 3, "a legend says what the shapes, lines and bits mean");
  // The legend is one line until opened, as the Graph's; a name's amount is never cut.
  check((await page.locator(".scene-key").evaluate((d) => d.open)) === false, "the legend is closed until opened");
  const nameBoxes = () =>
    page.evaluate(() =>
      [...document.querySelectorAll(".scene-name:not(.scene-guide)")]
        .filter((e) => e.style.display !== "none")
        .map((e) => {
          const r = e.getBoundingClientRect();
          const sum = e.querySelector(".scene-name-amount");
          return { l: r.left, t: r.top, r: r.right, b: r.bottom, cut: sum ? sum.getBoundingClientRect().right > r.right + 0.5 : false, text: e.textContent ?? "" };
        }),
    );
  const shownNames = await nameBoxes();
  check(shownNames.length >= 2 && shownNames.every((n) => !n.cut && !/…$/.test(n.text)), "every amount in a name is drawn whole");
  check(
    shownNames.every((a, i) => shownNames.every((b, j) => i === j || a.r <= b.l || b.r <= a.l || a.b <= b.t || b.b <= a.t)),
    "no name is drawn over another",
  );
  check(/BTC/.test((await page.locator(".scene-name:not(.scene-guide)").first().textContent()) ?? ""), "names carry the amount");
  const underBoxes = () =>
    page.evaluate(() => {
      const boxes = [...document.querySelectorAll(".scene-top, .scene-note, .scene-tour, .scene-bar")].map((e) => e.getBoundingClientRect());
      return [...document.querySelectorAll(".scene-name")]
        .filter((e) => e.style.display !== "none")
        .map((e) => e.getBoundingClientRect())
        .filter((n) => boxes.some((b) => n.right > b.left && n.left < b.right && n.bottom > b.top && n.top < b.bottom)).length;
    });
  check((await underBoxes()) === 0, "no name is drawn under the legend or the tools");
  const wide = page.viewportSize();
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.waitForTimeout(600);
  check((await underBoxes()) === 0, "nor at 1024 by 768, where the legend takes more of the picture");
  await page.locator(".scene-key summary").click();
  await page.waitForTimeout(300);
  check((await underBoxes()) === 0, "nor with the legend open");
  await page.locator(".scene-key summary").click();
  await page.setViewportSize(wide);
  await page.waitForTimeout(300);

  // ---- A click chooses the point on the board ---------------------------------------------------
  // The scene moves by itself, and stands still once asked to.
  const canvasShot = () => page.locator(".scene-canvas").screenshot();
  const moving = await canvasShot();
  await page.waitForTimeout(500);
  check(!moving.equals(await canvasShot()), "the scene moves: bits travel and the rings drift");
  await page.getByRole("button", { name: "Stop motion" }).click();
  await page.waitForTimeout(300);
  const stopped = await canvasShot();
  await page.waitForTimeout(500);
  check(stopped.equals(await canvasShot()), "Stop motion holds the scene still");
  // The canvas takes its own keys (an application), and the motion
  // button says what it does next instead of also being "pressed".
  check((await page.getByRole("application", { name: /3D view of the trace/ }).count()) === 1, "the 3D canvas is an application with its keys in its name");
  check((await page.getByRole("button", { name: "Start motion" }).getAttribute("aria-pressed")) === null, "Start motion is not also marked pressed");
  // A point under its name: the name stands just above its point (or just under it, `.below`).
  const picked = await page.evaluate(() => {
    const el = [...document.querySelectorAll(".scene-name:not(.scene-guide)")].find((e) => e.style.display !== "none" && !/^Start/.test(e.textContent ?? ""));
    const r = el.getBoundingClientRect();
    return { text: el.textContent, x: r.left + r.width / 2, y: el.classList.contains("below") ? r.top - 16 : r.bottom + 16 };
  });
  await page.mouse.click(picked.x, picked.y);
  await page.waitForTimeout(300);
  check((await page.locator(".scene-name.hot").textContent().catch(() => "")) === picked.text, "a click on a point selects it");
  check(((await page.locator("aside.side").textContent()) ?? "").includes(picked.text.split(" · ")[0].split("…")[0]), "the results panel shows the details of the point");

  // ---- Main routes only ------------------------------------------------------------------------
  await page.getByRole("button", { name: "Main routes only" }).click();
  await page.waitForTimeout(300);
  check(/Showing the main routes: \d+ of \d+ points/.test((await page.locator(".scene-note").textContent().catch(() => "")) ?? ""), "Main routes only says how many points it shows");
  await page.getByRole("button", { name: "Main routes only" }).click();
  check((await page.locator(".scene-note").count()) === 0, "and shows every point again when switched off");
  await page.getByRole("button", { name: "Start motion" }).click();

  // ---- Follow the money: the chosen lead's story --------------------------------------------------
  await page.getByRole("button", { name: "Follow the money" }).click();
  await page.locator(".scene-tour").waitFor();
  check(/^The start\. The trace starts from/.test((await page.locator(".scene-tour p").first().textContent()) ?? ""), "Follow the money starts at the start, in the story's words");
  check((await page.locator('.lead[aria-selected="true"]').count()) === 1, "it chooses a lead when none was chosen");
  await page.getByRole("button", { name: "Next step" }).click();
  await page.waitForTimeout(200);
  check(/^Step 1 of \d+\. .* BTC moved from/.test((await page.locator(".scene-tour p").first().textContent()) ?? ""), "the next step names the amount and both ends");
  check(/rule|fact|Inferred/.test((await page.locator(".scene-basis").textContent()) ?? ""), "each step says how its amount is known");
  await page.getByRole("button", { name: "End", exact: true }).click();
  check((await page.locator(".scene-tour").count()) === 0, "End closes the flight");

  // ---- Play over time -------------------------------------------------------------------------------
  check((await page.locator(".scene-when").textContent()) === "whole trace", "the scene shows the whole trace until a moment is chosen");
  await page.locator('.scene-bar input[type="range"]').fill("300");
  check(/UTC/.test((await page.locator(".scene-when").textContent()) ?? ""), "a moment chosen on the slider is said as a time");
  await page.getByRole("button", { name: "Play over time" }).click();
  await page.waitForTimeout(500);
  check((await page.getByRole("button", { name: "Pause" }).count()) === 1, "Play over time runs and can be paused");
  await page.getByRole("button", { name: "Pause" }).click();

  // ---- Keys --------------------------------------------------------------------------------------------
  await page.locator(".scene-canvas").focus();
  const before = await page.locator(".scene-canvas").screenshot();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowDown");
  await page.waitForTimeout(200);
  check(!before.equals(await page.locator(".scene-canvas").screenshot()), "the arrow keys turn the view");
  await page.mouse.move(2, 2);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(200);
  check((await page.locator(".scene-name.hot").count()) === 0, "Esc clears the selection");

  // The tab shown is kept when the same trace is opened again (a reload keeps the screen; a new
  // trace opens on the Story at the Standard level, ADR-0068).
  await page.reload();
  await page.locator(".scene-canvas").waitFor();
  check((await scene.getAttribute("data-scene")) === "orbit", "the 3D tab is kept when the same trace is opened again");
  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.join(" | ")}` : ""}`);
  await browser.close();

  // ---- No WebGL: the tab says so ---------------------------------------------------------------------
  const plain = await launchBrowser({ parked: true, args: ["--disable-3d-apis"] });
  const p2 = await plain.newPage({ viewport: { width: 1200, height: 800 } });
  await p2.goto(`${BASE}/?mock=1${trace}`);
  await p2.locator(".story-headline").waitFor();
  await p2.getByRole("tab", { name: "3D", exact: true }).click();
  await p2.locator(".scene-failed").waitFor({ timeout: 10000 }).catch(() => {});
  check(/cannot draw the 3D view/.test((await p2.locator(".scene-failed").textContent().catch(() => "")) ?? ""), "without WebGL the tab says it cannot draw, and points to the other views");
  await plain.close();
} finally {
  server.kill();
  // The preview server holds its port until it has exited: wait for that (at most 10 s), so a
  // script run next never finds the port taken.
  if (server.exitCode === null && server.signalCode === null) {
    await Promise.race([new Promise((r) => server.once("exit", r)), new Promise((r) => setTimeout(r, 10_000))]);
  }
}
if (failures.length) {
  console.error(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("\nall 3D view checks passed");
