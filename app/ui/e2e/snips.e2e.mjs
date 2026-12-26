#!/usr/bin/env node
// Browser checks of snips (ADR-0075), in mock mode (no network): Snip on the Graph with a lead
// chosen opens the sheet with the app's caption, Keep keeps it, and Export lists it in the tray
// after the main route; the Excel report prints it on its Pictures sheet; River and 3D take a
// picture too, the Story says why it has none, and Ctrl+Shift+S does what the button does; Save to
// case takes the pictures into the case, whose page lists them in report order, leaves one out and
// adds a picture from a file with the person's words (a phone's photo without the details its file
// hides, unless the person keeps the original); the case's HTML report prints those in a part of
// their own, and the saved trace's evidence bundle holds each picture with its checksum.
// Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = e2ePort(4194); // its own port: none of the other scripts uses it
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const TRACE = `txid=${TXID}&vout=1&dir=forward&hops=6`;

/** A small PNG of one colour, as a screenshot from elsewhere would be. */
function png(width, height) {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (b) => {
    let c = 0xffffffff;
    for (const x of b) c = crcTable[(c ^ x) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const sum = Buffer.alloc(4);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([len, body, sum]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr.set([8, 2, 0, 0, 0], 8);
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) raw.set([200, 120, 40], y * (width * 3 + 1) + 1 + x * 3);
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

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
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  await page.addInitScript(() => {
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const download = async (button) => {
    if (!(await page.getByRole("button", { name: button }).isVisible())) await page.locator(".export-menu > summary").click();
    const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 30000 }), page.getByRole("button", { name: button }).click()]);
    return { name: dl.suggestedFilename(), bytes: await readFile(await dl.path()) };
  };
  const tab = (name) => page.getByRole("tab", { name, exact: true });
  // CT_E2E_SHOTS=<folder> keeps a picture of each step, to look at.
  const shot = async (name) => {
    if (process.env.CT_E2E_SHOTS) await page.screenshot({ path: join(process.env.CT_E2E_SHOTS, `snips-${name}.png`) });
  };
  const sheet = page.locator(".snip-sheet");
  const keep = async (words) => {
    await sheet.waitFor({ timeout: 10000 });
    if (words) await sheet.getByLabel("Your words (optional)").fill(words);
    await sheet.locator("[data-act=snip-keep]").click();
    await sheet.waitFor({ state: "detached", timeout: 10000 });
  };

  await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await page.waitForFunction(() => window.__chaintrailCy?.nodes().length > 0);
  await page.waitForTimeout(800);

  // ---- Snip on the Graph, the largest lead chosen ----------------------------------------------
  await page.locator(".side-scroll li.lead").first().click();
  await page.waitForTimeout(600);
  await page.locator("[data-act=snip]").click();
  await sheet.waitFor({ timeout: 10000 });
  const caption = (await sheet.locator("[data-act=snip-caption]").textContent()) ?? "";
  check(/^Graph, lead 1 \(.+, [\d.,]+% of the traced amount\), taken /.test(caption), `the sheet shows the app's caption: “${caption.slice(0, 70)}…”`);
  check(await sheet.locator(".crop-picker img").isVisible(), "the sheet shows the picture, to drag out a part of it");
  await shot("sheet");
  await keep("The first hops after the start");
  check(/Picture kept \(1 of this trace\)/.test((await page.locator(".snip-note").textContent()) ?? ""), "Keep says it was kept, and where to find it");

  // ---- Export lists it, after the main route ---------------------------------------------------
  await page.locator(".export-menu > summary").click();
  await page.locator("[data-act=your-pictures]").click();
  const tray = page.locator(".pictures-sheet [data-act=picture-tray]");
  await tray.waitFor({ timeout: 5000 });
  check(/^After the main route to lead 1 /.test((await tray.locator(".tray-part h4").first().textContent()) ?? ""), "the tray lists it after the main route to lead 1");
  check((await tray.locator(".tray-item").count()) === 1 && (await tray.locator(".tray-item textarea").inputValue()) === "The first hops after the start", "with the words given");
  await shot("tray");
  await page.locator(".pictures-sheet").getByRole("button", { name: "Close" }).click();

  const xlsx = await download("Save report (Excel)");
  const xml = xlsx.bytes.toString("utf8");
  check(xml.includes('<sheet name="Pictures"') && /: the main route/.test(xml) && xml.includes("The first hops after the start"), "the Excel report lists it on its Pictures sheet, in the main route's part");

  // ---- River, 3D, the Story and the key -------------------------------------------------------
  await tab("River").click();
  await page.locator("svg.river-svg").waitFor({ timeout: 10000 });
  await page.waitForTimeout(500);
  await page.locator(".river-layer").focus().catch(() => {});
  await page.keyboard.press("Control+Shift+S");
  await sheet.waitFor({ timeout: 10000 });
  check(/^River/.test((await sheet.locator("[data-act=snip-caption]").textContent()) ?? ""), "Ctrl+Shift+S on the River takes its picture");
  await keep("");
  await tab("3D").click();
  await page.locator(".scene-canvas").waitFor({ timeout: 15000 });
  await page.waitForTimeout(1500);
  await page.locator("[data-act=snip]").click();
  const space = await sheet.waitFor({ timeout: 8000 }).then(
    () => true,
    () => false,
  );
  if (space) {
    check(/^3D/.test((await sheet.locator("[data-act=snip-caption]").textContent()) ?? ""), "the 3D view takes its picture");
    await keep("");
  } else check(/3D view cannot be drawn/.test((await page.locator(".snip-note").textContent()) ?? ""), "the 3D view says it has no picture where it cannot be drawn");
  await tab("Story").click();
  await page.waitForTimeout(300);
  // Greyed on the Story with its reason in sight and tied to the button, not only in a hover title.
  const whyShown = await page.locator("[data-snip-why]").isVisible().catch(() => false);
  const tied = await page.evaluate(() => {
    const b = document.querySelector("[data-act=snip]");
    const d = b?.getAttribute("aria-describedby");
    return !!d && (document.getElementById(d)?.textContent ?? "").includes("The Story is words");
  });
  check(whyShown && tied, "Snip, greyed on the Story, shows why beside it and says so to a screen reader");
  // Marked as not available (aria-disabled), it still answers a press with why.
  await page.locator("[data-act=snip]").click({ force: true });
  await shot("story");
  check(/^The Story is words/.test((await page.locator(".snip-note").textContent()) ?? "") && !(await sheet.isVisible()), "the Story says why it has no picture");
  const kept = space ? 3 : 2;
  check((await page.locator("[data-act=your-pictures]").textContent())?.includes(`(${kept})`), `Export counts the ${kept} pictures`);

  // ---- Save to case: the pictures go with the trace ---------------------------------------------
  const back = page.getByRole("button", { name: "Back to results" });
  if (await back.isVisible()) await back.click();
  await page.getByRole("button", { name: "Save to case…" }).click();
  await page.getByLabel("Name of the new case").fill("Snips case");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await page.waitForSelector("text=Saved in case", { timeout: 10000 });
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Snips case/ }).first().click();
  const pics = page.locator("[data-act=case-pictures]");
  await pics.locator(".tray-item").first().waitFor({ timeout: 10000 });
  check((await pics.locator(".tray-item").count()) === kept, `the case page lists the ${kept} pictures`);
  const parts = await pics.locator(".tray-part h4").allTextContents();
  check(/: after the main route to lead 1 /.test(parts[0] ?? ""), "first, the one after the main route");

  // Left out: it moves to its own part, and stays in the case.
  const river = pics.locator(".tray-item", { hasText: "River" }).first();
  await river.locator("[data-act=picture-leave-out]").click();
  await pics.locator(".tray-part[data-part$='left-out']").waitFor({ timeout: 5000 });
  check((await pics.locator(".tray-part[data-part$='left-out'] .tray-item").count()) === 1, "a picture left out of the reports moves to “Left out of the reports”");

  // A picture from elsewhere, with the person's words.
  await page.locator("[data-act=add-picture-file]").setInputFiles({ name: "reply.png", mimeType: "image/png", buffer: png(60, 40) });
  await sheet.waitFor({ timeout: 5000 });
  await sheet.locator("[data-act=supplied-keep]").click();
  check(/Say what the picture shows/.test((await sheet.textContent()) ?? ""), "a supplied picture needs the person's words");
  await sheet.locator("[data-act=supplied-words]").fill("The exchange's reply, page 2");
  await sheet.locator("[data-act=supplied-keep]").click();
  await sheet.waitFor({ state: "detached", timeout: 10000 });
  await pics.locator(".tray-part[data-part=supplied] .tray-item").waitFor({ timeout: 5000 });
  await pics.scrollIntoViewIfNeeded();
  await shot("case");
  check((await pics.locator(".tray-part[data-part=supplied] h4").textContent()) === "Pictures supplied by the person making this report", "it is listed in a part of its own, as supplied");
  check((await pics.locator("[data-act=picture-hidden]").count()) === 0, "a file that hid nothing says nothing of hidden details");

  // A phone's photo hides where it was taken and with what (ADR-0090): the sheet says so, and the
  // case keeps it without them unless the person ticks the box, which starts unticked.
  const phone = await readFile(join(root, "../../crates/ct-service/tests/fixtures/pictures/phone.jpg"));
  check(phone.includes("FixtureCam") && phone.includes("Fixture Artist"), "the phone's photo holds its camera and a name");
  const addPhone = async (keepOriginal, words) => {
    await page.locator("[data-act=add-picture-file]").setInputFiles({ name: "photo.jpg", mimeType: "image/jpeg", buffer: phone });
    await sheet.waitFor({ timeout: 5000 });
    const note = (await sheet.locator("[data-act=hidden-details]").textContent()) ?? "";
    check(/This file also holds where it was taken, the camera or phone, a name and other details\./.test(note), `the sheet says what the file hides (${note.slice(0, 90)})`);
    check(!(await sheet.locator("[data-act=keep-details]").isChecked()), "keeping the original is not ticked to begin with");
    if (!keepOriginal) await shot("hidden-details");
    if (keepOriginal) await sheet.locator("[data-act=keep-details]").check();
    await sheet.locator("[data-act=supplied-words]").fill(words);
    await sheet.locator("[data-act=supplied-keep]").click();
    await sheet.waitFor({ state: "detached", timeout: 10000 });
    await pics.locator(".tray-part[data-part=supplied] .tray-item", { hasText: words }).waitFor({ timeout: 5000 });
    return ((await pics.locator(".tray-part[data-part=supplied] .tray-item", { hasText: words }).locator("[data-act=picture-hidden]").textContent()) ?? "");
  };
  const cleanedSaid = await addPhone(false, "A photo of the cash machine");
  check(/^The details its file hid \(where it was taken, the camera or phone, a name and other details\) were taken out/.test(cleanedSaid), `the tray says they were taken out (${cleanedSaid})`);
  const keptSaid = await addPhone(true, "The same photo, as it came");
  check(/^Kept with the details its file hides .* as you chose/.test(keptSaid), `the tray says the original was kept, as chosen (${keptSaid})`);

  // The trace's removal says its pictures go with it (and nothing is removed here).
  await page.locator(".case-trace").getByRole("button", { name: "Remove…" }).click();
  check(new RegExp(`Its ${kept} pictures go with it`).test((await page.locator(".case-trace").textContent()) ?? ""), "removing the trace says its pictures go with it");
  await page.locator(".case-trace").getByRole("button", { name: "Keep it" }).click();

  // ---- The case's HTML report -----------------------------------------------------------------
  await page.getByRole("button", { name: "Report…" }).click();
  await page.locator(".report-panel .report-checks").waitFor({ timeout: 15000 });
  const html = (await download("Save as HTML")).bytes.toString("utf8");
  const supplied = html.indexOf("Pictures supplied by the person making this report");
  check(supplied > 0 && html.indexOf("reply, page 2") > supplied, "the HTML report prints the supplied picture in its own part, with the person's words");
  check(html.includes("In the words of the person who took it: The first hops after the start") && html.includes('src="data:image/png;base64,'), "and the snip with its caption, as a picture in the file");
  check(!html.includes("River,"), "the picture left out is not in it");
  const jpegs = [...html.matchAll(/src="data:image\/jpeg;base64,([A-Za-z0-9+/=]+)"/g)].map((m) => Buffer.from(m[1], "base64"));
  const hiding = jpegs.filter((b) => b.includes("FixtureCam") || b.includes("Fixture Artist") || b.includes("FixturePhone"));
  check(jpegs.length === 2 && hiding.length === 1, `the report's photos: the one added without its details hides nothing, the original kept by choice still does (${jpegs.length} photos, ${hiding.length} with details)`);
  check(
    html.includes("OpenChainTrail took out the details a camera or phone hides in a file") && html.includes(`SHA-256 of the file as added: ${createHash("sha256").update(phone).digest("hex")}`),
    "the report says the details were taken out, and gives the fingerprint of the file as added too",
  );
  check(html.includes("as the person making this report chose"), "and that the other kept them, as chosen");

  // Removed only after a second press; the part goes with its last picture.
  const suppliedItems = pics.locator(".tray-part[data-part=supplied] .tray-item");
  for (let n = await suppliedItems.count(); n > 0; n--) {
    const first = suppliedItems.first();
    await first.getByRole("button", { name: "Remove…" }).click();
    await first.locator("[data-act=picture-remove]").click();
    if (n > 1) await page.waitForFunction((left) => document.querySelectorAll("[data-act=case-pictures] .tray-part[data-part=supplied] .tray-item").length === left, n - 1, { timeout: 5000 });
  }
  await pics.locator(".tray-part[data-part=supplied]").waitFor({ state: "detached", timeout: 5000 });
  check((await pics.locator(".tray-item").count()) === kept, "a picture is removed after a second press, and the others stay");

  // ---- The saved trace's evidence bundle ---------------------------------------------------------
  await page.getByRole("link", { name: "Open as saved" }).click();
  await page.waitForSelector(".summary-amount", { timeout: 15000 });
  const zip = (await download("Save evidence bundle (ZIP)")).bytes;
  const entries = new Map();
  for (let at = 0; zip.readUInt32LE(at) === 0x04034b50; ) {
    const size = zip.readUInt32LE(at + 18);
    const nameLen = zip.readUInt16LE(at + 26);
    const start = at + 30 + nameLen;
    entries.set(zip.subarray(at + 30, start).toString("utf8"), zip.subarray(start, start + size));
    at = start + size;
  }
  const sums = (entries.get("SHA256SUMS") ?? Buffer.alloc(0)).toString("utf8");
  const files = [...entries.keys()].filter((n) => n.startsWith("pictures/"));
  const sha = (b) => createHash("sha256").update(b).digest("hex");
  check(files.length === kept - 1 && entries.has("pictures.csv"), `the evidence bundle holds the ${kept - 1} pictures the report prints, and pictures.csv`);
  check(files.every((n) => sums.includes(`${sha(entries.get(n))}  ${n}`)), "each with its SHA-256 in SHA256SUMS");

  check(errors.length === 0, `no errors in the page${errors.length ? `: ${errors.slice(0, 3).join(" | ")}` : ""}`);
  await browser.close();
} catch (e) {
  failures.push(String(e));
  console.log(`FAIL ${e}`);
} finally {
  server.kill();
}
if (failures.length) {
  console.log(`\n${failures.length} snip check(s) failed`);
  process.exit(1);
}
console.log("\nall snip checks passed");
