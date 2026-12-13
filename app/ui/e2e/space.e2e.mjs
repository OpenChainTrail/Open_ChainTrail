#!/usr/bin/env node
// Browser checks of the 3D view (ADR-0043) in mock mode (no network): the 3D tab is there at the
// Standard level and draws the trace as a skyline; Orbits and "Flatten to 2D" change the scene;
// a click on a point selects it on the board, with the lead that ends there; "Follow the money"
// tells the chosen lead's story step by step; "Play over time" moves through the trace; the keys
// turn the view; where the browser has no WebGL the tab says so. Run after `npm run build`:
//   node e2e/space.e2e.mjs

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = 4188;
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const trace = `#/trace?txid=${TXID}&vout=1&dir=forward&hops=6&run=1`;
/** WebGL without a graphics card, as on a build machine. */
const SOFTWARE_GL = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"];

async function waitForServer() {
  for (let i = 0; i < 100; i++) {
    try {
      if ((await fetch(BASE)).ok) return;
    } catch {
      // not up yet
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("vite preview did not start");
}

const server = spawn("npx", ["vite", "preview", "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"], {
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
  const browser = await chromium.launch({ args: SOFTWARE_GL });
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
  check((await scene.getAttribute("data-scene")) === "skyline", "the view opens on the skyline");
  check((await colours()) > 40, "the scene is drawn");
  check((await page.locator(".scene-guide", { hasText: /^Step 1$/ }).count()) === 1, "the ground names each step from the start");
  check((await page.locator(".scene-legend li").count()) >= 3, "a legend says what the shapes and lines mean");
  check(/BTC/.test((await page.locator(".scene-name:not(.scene-guide)").first().textContent()) ?? ""), "names on the skyline carry the amount");
  const underBoxes = () =>
    page.evaluate(() => {
      const boxes = [...document.querySelectorAll(".scene-top, .scene-hint, .scene-note, .scene-tour, .scene-bar")].map((e) => e.getBoundingClientRect());
      return [...document.querySelectorAll(".scene-name")]
        .filter((e) => e.style.display !== "none")
        .map((e) => e.getBoundingClientRect())
        .filter((n) => boxes.some((b) => n.right > b.left && n.left < b.right && n.bottom > b.top && n.top < b.bottom)).length;
    });
  check((await underBoxes()) === 0, "no name is drawn under the legend, the scene choice or the tools");
  const wide = page.viewportSize();
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.waitForTimeout(600);
  check((await underBoxes()) === 0, "nor at 1024 by 768, where the legend takes more of the picture");
  await page.setViewportSize(wide);
  await page.waitForTimeout(300);

  // ---- A click chooses the point on the board ---------------------------------------------------
  await page.waitForTimeout(400);
  // A tower under a name: the name stands over the top of its tower.
  const name = page.locator(".scene-name:not(.scene-guide)", { hasText: /^3EYkxQSU/ }).first();
  const at = await name.boundingBox();
  await page.mouse.click(at.x + at.width / 2, at.y + at.height + 30);
  await page.waitForTimeout(300);
  check(/^3EYkxQSU/.test((await page.locator(".scene-name.hot").textContent().catch(() => "")) ?? ""), "a click on a tower selects its point");
  check(/3EYkxQSU/.test((await page.locator("aside.side").textContent()) ?? ""), "the results panel shows the details of the point");

  // ---- Orbits, and flat --------------------------------------------------------------------------
  await page.getByRole("button", { name: "Orbits", exact: true }).click();
  await page.waitForTimeout(1300);
  check((await scene.getAttribute("data-scene")) === "orbits", "Orbits changes the scene");
  check(!/BTC/.test((await page.locator(".scene-name:not(.scene-guide)").first().textContent()) ?? "x"), "names in orbits are names alone");
  await page.getByRole("button", { name: "Flatten to 2D" }).click();
  await page.waitForTimeout(1300);
  check((await scene.getAttribute("data-scene")) === "board", "Flatten to 2D lays the scene on the board");
  check((await page.locator(".scene-guide").count()) === 0, "the flat board has no rings or strips");
  await page.getByRole("button", { name: "Lift to 3D" }).click();
  await page.waitForTimeout(600);
  check((await scene.getAttribute("data-scene")) === "orbits", "Lift to 3D brings the scene back");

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
  await page.keyboard.press("Escape");
  await page.waitForTimeout(200);
  check((await page.locator(".scene-name.hot").count()) === 0, "Esc clears the selection");

  // The scene chosen is kept for the next trace.
  await page.reload();
  await page.locator(".scene-canvas").waitFor();
  check((await scene.getAttribute("data-scene")) === "orbits", "the 3D tab and the scene chosen open the next trace");
  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.join(" | ")}` : ""}`);
  await browser.close();

  // ---- No WebGL: the tab says so ---------------------------------------------------------------------
  const plain = await chromium.launch({ args: ["--disable-3d-apis"] });
  const p2 = await plain.newPage({ viewport: { width: 1200, height: 800 } });
  await p2.goto(`${BASE}/?mock=1${trace}`);
  await p2.locator(".story-headline").waitFor();
  await p2.getByRole("tab", { name: "3D", exact: true }).click();
  await p2.locator(".scene-failed").waitFor({ timeout: 10000 }).catch(() => {});
  check(/cannot draw the 3D view/.test((await p2.locator(".scene-failed").textContent().catch(() => "")) ?? ""), "without WebGL the tab says it cannot draw, and points to the other views");
  await plain.close();
} finally {
  server.kill();
}
if (failures.length) {
  console.error(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("\nall 3D view checks passed");
