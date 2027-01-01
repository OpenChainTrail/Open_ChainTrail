#!/usr/bin/env node
// Browser checks of the 3D view's first-person ways (ADR-0076) in mock mode (no network): the
// mode switch (Orbit, Fly, Ride); Fly moves with the keys, looks with a drag, shows the map and the
// compass to the start, and Esc goes back out; Ride goes from the start of the chosen lead's route
// to its end with Space, its card saying what the Route tab says of each stop (the amount, its
// share and how it is known, a label as a label); "reduce motion" makes a ride jump from stop to
// stop; on a touch screen Fly has two thumb sticks. Run after `npm run build`:
//   node e2e/fp.e2e.mjs

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4196); // its own port: none of the other scripts uses it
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

/** A page on the 3D tab of the recorded trace. */
async function open(browser, options = {}) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, ...options });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.goto(`${BASE}/?mock=1${trace}`);
  await page.locator(".story-headline").waitFor();
  await page.getByRole("tab", { name: "3D", exact: true }).click();
  await page.locator(".scene-canvas").waitFor();
  await page.locator(".scene-name", { hasText: "Start" }).first().waitFor();
  return { context, page, errors };
}

try {
  await waitForServer();
  const browser = await launchBrowser({ parked: true, args: SOFTWARE_GL });
  const { page, errors } = await open(browser);
  const scene = page.locator(".scene");
  const canvas = page.locator(".scene-canvas");
  const shot = () => canvas.screenshot();
  const modes = page.getByRole("group", { name: "How to move through the scene" });
  const mode = (name) => modes.getByRole("button", { name, exact: true });
  const card = page.locator('[data-act="ride-card"]');

  // ---- The mode switch ----------------------------------------------------------------------------
  check((await modes.getByRole("button").count()) === 3, "the 3D view offers three ways to move: Orbit, Fly and Ride");
  check((await mode("Orbit").getAttribute("aria-pressed")) === "true" && (await scene.getAttribute("data-mode")) === "orbit", "it opens on Orbit, the view as it was");
  check(await page.locator(".fp-hud").evaluate((e) => e.hidden), "the map and the compass are shown only inside the scene");
  // The bits stand still, so a change in the picture is the eye's.
  await page.getByRole("button", { name: "Stop motion" }).click();

  // ---- Fly ----------------------------------------------------------------------------------------
  await mode("Fly").click();
  await page.waitForTimeout(300);
  check((await scene.getAttribute("data-mode")) === "fly" && (await mode("Fly").getAttribute("aria-pressed")) === "true", "Fly is chosen");
  check(await canvas.evaluate((e) => e === document.activeElement), "the keys go to the scene at once");
  check(/W A S D or the arrow keys move/.test((await page.locator(".fp-note").textContent()) ?? ""), "a note says how to fly and how to get back out");
  check(/flying through it.*Escape goes back/.test((await canvas.getAttribute("aria-label")) ?? ""), "the scene's name says how to fly, for a screen reader");
  check(!(await page.locator(".fp-hud").evaluate((e) => e.hidden)), "the map of the whole trace and the compass are shown");
  check((await page.getByRole("button", { name: "Follow the money" }).count()) === 0, "Follow the money is Orbit's, not offered while flying");
  const compass = page.locator(".fp-compass");
  check(/^Compass: the start is straight ahead$/.test((await compass.getAttribute("aria-label")) ?? ""), "the compass points to the start, said in words");
  const still = await shot();
  await page.waitForTimeout(300);
  check(still.equals(await shot()), "the eye stays where it is while nothing is pressed (no bobbing)");
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(800);
  await page.keyboard.up("KeyW");
  const flown = await shot();
  check(!still.equals(flown), "W flies ahead");
  await page.waitForTimeout(300);
  check(flown.equals(await shot()), "and the eye stops when the key is let go");
  await page.keyboard.down("ArrowLeft");
  await page.waitForTimeout(1200);
  await page.keyboard.up("ArrowLeft");
  await page.waitForTimeout(200);
  check(/^Compass: the start is (ahead on the right|to the right|behind on the right)$/.test((await compass.getAttribute("aria-label")) ?? ""), "turning left puts the start on the right of the compass");
  const turned = await shot();
  const box = await canvas.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 160, box.y + box.height / 2, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(200);
  check(!turned.equals(await shot()), "a drag looks around");
  // The names keep clear of the boxes over the scene, the map and the compass among them.
  const underBoxes = () =>
    page.evaluate(() => {
      const boxes = [...document.querySelectorAll(".scene-top, .scene-note, .scene-tour, .scene-bar, .fp-hud")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0);
      return [...document.querySelectorAll(".scene-name")]
        .filter((e) => e.style.display !== "none")
        .map((e) => e.getBoundingClientRect())
        .filter((n) => boxes.some((b) => n.right > b.left && n.left < b.right && n.bottom > b.top && n.top < b.bottom)).length;
    });
  check((await underBoxes()) === 0, "no name is drawn under the note, the tools, the map or the compass");
  // A snip while flying is a picture of the scene from where the eye is.
  await page.getByRole("button", { name: "Snip" }).click();
  await page.locator(".snip-sheet").waitFor();
  check((await page.locator(".snip-sheet img").count()) >= 1, "Snip takes the scene from where the eye is");
  await page.getByRole("button", { name: "Discard" }).click();
  await canvas.focus();
  await page.keyboard.press("Escape");
  await page.waitForTimeout(200);
  check((await scene.getAttribute("data-mode")) === "orbit", "Esc goes back to Orbit");
  check((await page.getByRole("button", { name: "Follow the money" }).count()) === 1, "and Follow the money is offered again");

  // ---- Ride ---------------------------------------------------------------------------------------
  await mode("Ride").click();
  await card.waitFor();
  check((await page.locator('.lead[aria-selected="true"]').count()) === 1, "Ride chooses a lead when none was chosen, the largest end");
  check(/^The start/.test((await card.locator(".fp-where").textContent()) ?? ""), "the ride begins at the start of the trace");
  check(/^Traced from here: [\d.]+ BTC/.test((await card.locator(".fp-amount").textContent()) ?? ""), "the start's card gives the traced amount");
  check(/^Labelled .+, (low|medium|high) confidence: a lead, not proof\.$/.test((await card.locator(".fp-label").textContent().catch(() => "")) ?? ""), "a label is said as a label, with its confidence, and nothing of where it is from");
  check((await card.getByRole("button", { name: "Back" }).isDisabled()) === true, "there is no stop before the start");
  check((await card.getAttribute("aria-live")) === "polite", "each stop's card is read out as it comes");
  await canvas.focus();
  await page.keyboard.press("Space");
  await page.waitForTimeout(200);
  const where = (await card.locator(".fp-where").textContent()) ?? "";
  const stops = Number(/of (\d+)/.exec(where)?.[1] ?? 0);
  check(/^Stop 1 of \d+ · step 1$/.test(where), "Space goes to the next stop, with its place on the route and its step");
  const stop1 = (await card.locator(".fp-amount").textContent()) ?? "";
  check(/^Still followed: [\d.]+ BTC · [\d.]+% of the traced amount$/.test(stop1), "a stop's card gives the amount still followed and its share");
  check(/^(On-chain fact|Proportional share)/.test((await card.locator(".scene-basis").first().textContent()) ?? ""), "and how that amount is known");
  check((await underBoxes()) === 0, "no name is drawn under the ride's card");
  await page.keyboard.press("Backspace");
  await page.waitForTimeout(100);
  check(/^The start/.test((await card.locator(".fp-where").textContent()) ?? ""), "Backspace goes back a stop");
  for (let i = 0; i < stops; i++) await page.keyboard.press("Space");
  await page.waitForTimeout(200);
  check((await card.locator(".fp-where").textContent()) === `The end: stop ${stops} of ${stops} · step ${stops}`, "the ride ends at the lead's end");
  check(/Not followed: step limit reached\. .*limit of the trace, not an endpoint/.test((await card.textContent()) ?? ""), "the last card says what the end is, as the Story does");
  check((await card.getByRole("button", { name: "Next stop" }).isDisabled()) === true, "there is no stop after the end");
  // The card says what the Route tab says: the amount at the first stop is the route's first row's.
  await page.keyboard.press("Escape");
  check((await scene.getAttribute("data-mode")) === "orbit" && (await card.count()) === 0, "Esc leaves the ride");
  await page.getByRole("tab", { name: "Route", exact: true }).click();
  const amount1 = /Still followed: ([\d.]+ BTC)/.exec(stop1)?.[1] ?? "?";
  await page.locator(".route-table, table").first().waitFor();
  check(((await page.locator("table").first().textContent()) ?? "").includes(amount1.split(" ")[0]), "the first stop's amount is the Route tab's first transfer");
  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.join(" | ")}` : ""}`);

  // ---- Reduce motion: a ride jumps from stop to stop -------------------------------------------------
  const calm = await open(browser, { reducedMotion: "reduce" });
  await calm.page.getByRole("group", { name: "How to move through the scene" }).getByRole("button", { name: "Ride", exact: true }).click();
  await calm.page.locator('[data-act="ride-card"]').waitFor();
  await calm.page.locator(".scene-canvas").focus();
  await calm.page.keyboard.press("Space");
  await calm.page.waitForTimeout(150);
  const first = await calm.page.locator(".scene-canvas").screenshot();
  await calm.page.waitForTimeout(500);
  check(first.equals(await calm.page.locator(".scene-canvas").screenshot()), "with reduce motion a ride jumps to the next stop instead of gliding");
  // And without it the eye glides there, slowly.
  await page.getByRole("tab", { name: "3D", exact: true }).click();
  await page.locator(".scene-canvas").waitFor();
  await page.getByRole("group", { name: "How to move through the scene" }).getByRole("button", { name: "Ride", exact: true }).click();
  await card.waitFor();
  await page.waitForTimeout(2000);
  await canvas.focus();
  await page.keyboard.press("Space");
  await page.waitForTimeout(150);
  const gliding = await shot();
  await page.waitForTimeout(500);
  check(!gliding.equals(await shot()), "without it the eye glides from one stop to the next");
  check(calm.errors.length === 0, "no errors with reduce motion");
  await calm.context.close();

  // ---- A touch screen: two thumb sticks ----------------------------------------------------------------
  const touch = await open(browser, { hasTouch: true, viewport: { width: 1024, height: 768 } });
  const tp = touch.page;
  await tp.getByRole("button", { name: "Stop motion" }).click();
  await tp.getByRole("group", { name: "How to move through the scene" }).getByRole("button", { name: "Fly", exact: true }).click();
  await tp.waitForTimeout(300);
  check((await tp.locator(".fp-stick").count()) === 2, "on a touch screen Fly has a stick to move and one to look");
  check(/left thumb moves/.test((await tp.locator(".fp-note").textContent()) ?? ""), "and its note says so");
  const before = await tp.locator(".scene-canvas").screenshot();
  const stick = await tp.locator(".fp-stick-move").boundingBox();
  // A thumb held up on the move stick flies ahead (pointer events, as a finger sends them).
  await tp.locator(".fp-stick-move").dispatchEvent("pointerdown", { pointerId: 7, clientX: stick.x + stick.width / 2, clientY: stick.y + 6, isPrimary: true, pointerType: "touch" });
  await tp.waitForTimeout(700);
  await tp.locator(".fp-stick-move").dispatchEvent("pointerup", { pointerId: 7, clientX: stick.x + stick.width / 2, clientY: stick.y + 6, isPrimary: true, pointerType: "touch" });
  await tp.waitForTimeout(200);
  check(!before.equals(await tp.locator(".scene-canvas").screenshot()), "a thumb on the move stick flies");
  check(touch.errors.length === 0, `no errors on a touch screen${touch.errors.length ? `: ${touch.errors.join(" | ")}` : ""}`);
  await touch.context.close();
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
  console.error(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("\nall first-person 3D checks passed");
