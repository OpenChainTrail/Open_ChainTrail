#!/usr/bin/env node
// Browser checks of case files in mock mode (no network): a trace is saved into a new case
// with a note, a note is written on an address, the saved trace reopens as saved (with what
// was on screen and its record), the case page lists it all, PDF reports of the saved trace
// and of the whole case are made (the case's after its check, with the parts picked, as PDF,
// HTML and Excel), and a saved trace runs again from its own settings. Run after `npm run build`:  npm run e2e

import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";
import { readFile, rm, writeFile } from "node:fs/promises";
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFRawStream, decodePDFRawStream } from "pdf-lib";
import { e2ePort, launchBrowser } from "./setup.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
/** The handover report's action (ADR-0089), in the Export menu and the results panel. */
const HANDOVER = "Report to hand over (PDF)";
/** In front of every report made in the demo (lib/demo.ts). */
const DEMO = "DEMO, not a real trace: ";
/** The first press of the handover report asks for page one's details: `page`'s sheet is skipped,
 * and whether it was asked is returned. */
const aboutSheets = new Map();
async function skipAbout(page) {
  const skip = page.locator("[data-about-skip]");
  const shown = await skip.waitFor({ timeout: 3000 }).then(() => true, () => false);
  aboutSheets.set(page, shown);
  if (shown) await skip.click();
  return shown;
}
/** The words a PDF of ours prints: its glyph numbers read through the table each font carries for copying text. */
async function pdfWords(bytes) {
  const doc = await PDFDocument.load(bytes);
  const text = (ref) => {
    const o = doc.context.lookup(ref);
    if (o instanceof PDFArray) return o.asArray().map(text).join("\n");
    return o instanceof PDFRawStream ? Buffer.from(decodePDFRawStream(o).decode()).toString("latin1") : "";
  };
  const u16 = (hex) => String.fromCharCode(...hex.match(/.{4}/g).map((x) => parseInt(x, 16)));
  let words = "";
  for (const page of doc.getPages()) {
    const fonts = new Map();
    for (const [name, ref] of page.node.Resources()?.lookup(PDFName.of("Font"), PDFDict).entries() ?? []) {
      const map = new Map([...text(doc.context.lookup(ref, PDFDict).get(PDFName.of("ToUnicode"))).matchAll(/^<([0-9A-Fa-f]{4})> <([0-9A-Fa-f]+)>$/gm)].map((m) => [m[1].toUpperCase(), u16(m[2])]));
      fonts.set(name.toString(), map);
    }
    let font;
    for (const m of text(page.node.get(PDFName.of("Contents"))).matchAll(/(\/\S+) [\d.]+ Tf|<([0-9A-Fa-f]+)> Tj/g)) {
      if (m[1]) font = fonts.get(m[1]);
      else words += `${m[2].match(/.{4}/g).map((g) => font?.get(g.toUpperCase()) ?? "?").join("")}\n`;
    }
  }
  return words;
}
const PORT = e2ePort(4180);
const BASE = `http://127.0.0.1:${PORT}`;
const TXID = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const TRACE = `txid=${TXID}&vout=1&dir=forward&hops=6`;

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
  // These checks are about the graph: open traces on it, as a returning user who chose it would (ADR-0041).
  await page.addInitScript(() => {
    // The graph is an Advanced view (ADR-0041 point 10).
    localStorage.setItem("chaintrail-level", "advanced");
    localStorage.setItem("chaintrail-board-view", "graph");
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });

  // A live trace, with the second lead selected (`debug`: the graph's zoom and pan are read below).
  await page.goto(`${BASE}/?mock=1&debug=1#/trace?${TRACE}&run=1`);
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await page.waitForTimeout(600);
  await (await page.$$(".lead"))[1].click();
  await page.waitForTimeout(600);
  const selected = await page.$eval(".details h2", (h) => h.textContent);

  // Save it into a new case with a note: from the list of results, which the details stood in for.
  await page.getByRole("button", { name: "Back to results" }).click();
  await page.getByRole("button", { name: "Save to case…" }).click();
  await page.getByLabel("Name of the new case").fill("Colonial Pipeline ransom");
  await page.getByLabel("Note on this trace (optional)").fill("Affidavit trail");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await page.waitForSelector("text=Saved in case", { timeout: 5000 });
  check((await page.textContent(".current-case"))?.includes("Colonial Pipeline ransom"), "the new case becomes the current case");

  await (await page.$$(".lead"))[1].click();
  // A note on the selected address goes into the case, marked as the investigator's own.
  await page.getByRole("button", { name: /^Add a note on this/ }).first().click();
  await page.locator(".own-note textarea").fill("FBI Subject Address");
  await page.getByRole("button", { name: "Save note" }).click();
  await page.waitForSelector(".own-note-text", { timeout: 5000 });
  check((await page.textContent(".own-note"))?.includes("Your note"), "the note shows as the investigator's own");

  // The saved trace reopens as saved: same selection, its record, and no Save button.
  await page.getByRole("button", { name: "Back to results" }).click();
  await page.getByRole("link", { name: "Open the saved trace" }).click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  await page.waitForSelector(".summary-amount", { timeout: 10000 });
  await page.waitForTimeout(600);
  check((await page.textContent(".saved-record"))?.includes("Saved trace, not updated"), "a saved trace says it is not updated");
  await page.locator('.lead[aria-selected="true"]').click();
  check((await page.$eval(".details h2", (h) => h.textContent)) === selected, "the saved trace opens with the lead that was selected");
  check((await page.$$("text=Save to case…")).length === 0, "a saved trace is not offered for saving again");
  check((await page.inputValue(".side-scroll .note-editor textarea")) === "Affidavit trail", "the trace note is kept");
  check((await page.textContent(".own-note-text")) === "FBI Subject Address", "the address note shows on the saved trace");

  // Another lead selected in the saved trace: the case remembers it as where work stopped
  // (ADR-0036), and the top bar says the change reached the case files.
  await page.getByRole("button", { name: "Back to results" }).click();
  await (await page.$$(".lead"))[2].click();
  await page.waitForTimeout(900);
  const selectedLead = () => page.$eval('.lead[aria-selected="true"]', (l) => l.textContent);
  const moved = await selectedLead();
  check(moved !== null && moved !== (await page.$$eval(".lead", (ls) => ls[1].textContent)), "another lead is selected in the saved trace");
  // The graph glides to the new lead, and where it settles is saved too: two writes, the lead's and the camera's.
  // "Saved" after the first can turn back to "Saving…" for the second, so wait until it has held for a second.
  const settled = await page
    .waitForFunction(
      () => {
        const saved = /^Saved \d/.test(document.querySelector(".save-status")?.textContent ?? "");
        if (!saved) window.__savedSince = null;
        else window.__savedSince ??= Date.now();
        return saved && Date.now() - window.__savedSince >= 1000;
      },
      null,
      { timeout: 10000, polling: 50 },
    )
    .then(() => true, () => false);
  check(settled, "the top bar says the work is saved");
  // The graph zoomed and moved: the case keeps that too, as the graph's middle point and zoom.
  const camera = () =>
    page.evaluate(() => {
      const cy = window.__chaintrailCy;
      const z = cy.zoom();
      return { zoom: z, x: (cy.width() / 2 - cy.pan().x) / z, y: (cy.height() / 2 - cy.pan().y) / z };
    });
  await page.evaluate(() => {
    const cy = window.__chaintrailCy;
    cy.stop();
    cy.viewport({ zoom: 1.7, pan: { x: cy.pan().x - 150, y: cy.pan().y + 80 } });
  });
  const leftAt = await camera();
  await page.waitForTimeout(900);

  // The report of the saved trace: a PDF that loads, with its pages numbered.
  const saved = async (button) => {
    // Exports sit in the trace's Export menu: open it first. The
    // handover report is in the results panel too: the menu's is pressed.
    const target = () => (button === HANDOVER ? page.locator(".export-items [data-handover-report]") : page.getByRole("button", { name: button }));
    if (!(await target().isVisible())) await page.locator(".export-menu > summary").click();
    const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 30000 }), target().click().then(() => (button === HANDOVER ? skipAbout(page) : false))]);
    const bytes = await readFile(await dl.path());
    // CT_E2E_PDF_DIR=<folder> keeps the reports, to read them (e.g. with pdftotext).
    if (process.env.CT_E2E_PDF_DIR) await writeFile(join(process.env.CT_E2E_PDF_DIR, dl.suggestedFilename()), bytes);
    return { name: dl.suggestedFilename(), bytes };
  };
  const pdfOf = async (button) => {
    const file = await saved(button);
    return { ...file, doc: await PDFDocument.load(file.bytes) };
  };
  // The evidence bundle (ADR-0060): one stored ZIP whose checksum file lists every other file
  // with its SHA-256, and whose name and the message carry the bundle's fingerprint.
  const evidenceBundle = async () => {
    const zip = await saved("Save evidence bundle (ZIP)");
    // Stored entries one after another: a 30-byte header (sizes at 18, name length at 26),
    // the name, then the bytes.
    const entries = new Map();
    for (let at = 0; zip.bytes.readUInt32LE(at) === 0x04034b50; ) {
      const size = zip.bytes.readUInt32LE(at + 18);
      const nameLen = zip.bytes.readUInt16LE(at + 26);
      const start = at + 30 + nameLen;
      entries.set(zip.bytes.subarray(at + 30, start).toString("utf8"), zip.bytes.subarray(start, start + size));
      at = start + size;
    }
    const sha = (b) => createHash("sha256").update(b).digest("hex");
    const sums = entries.get("SHA256SUMS") ?? Buffer.alloc(0);
    const lines = sums.toString("utf8").trimEnd().split("\n");
    const fileOk = lines.length === entries.size - 1 && lines.every((line) => {
      const [hash, name] = line.split("  ");
      return entries.has(name) && sha(entries.get(name)) === hash;
    });
    const text = (entries.get("README.txt") ?? Buffer.alloc(0)).toString("utf8");
    const fingerprint = sha(sums);
    check(zip.name.endsWith(`-evidence-${fingerprint.slice(0, 16)}.zip`) && zip.bytes.subarray(0, 2).toString() === "PK", "the evidence bundle is a ZIP named by its fingerprint");
    check(lines.length >= 4 && fileOk, `every file of the bundle has its SHA-256 in SHA256SUMS (${lines.length} files)`);
    check(["README.txt", "report.pdf", "report.html", "trace.json", "leads.csv"].every((n) => lines.some((l) => l.endsWith(`  ${n}`))), "the bundle holds the readme, the report, the result and the leads");
    check(text.includes("That the trace is right. A checksum says a file was not changed"), "the bundle's readme says what a checksum does not show");
    const shown = fingerprint.match(/.{8}/g).join(" ");
    const said = await page.locator(".saved-note:visible", { hasText: shown }).first().waitFor({ timeout: 10000 }).then(() => true, () => false);
    check(said, "the app shows the bundle's fingerprint when it is saved");
  };
  await evidenceBundle();
  // "Report…" on the case page (ADR-0036 stage 5): the panel, once its check has run.
  const report = page.locator(".report-panel");
  const openReport = async () => {
    await page.getByRole("button", { name: "Report…" }).click();
    await report.locator(".report-checks").waitFor({ timeout: 15000 });
  };
  const pointedOut = (kind) => report.locator(`li[data-check="${kind}"]`);
  const tracePdf = await pdfOf("Save full report (PDF)");
  check(tracePdf.name.endsWith(".pdf") && tracePdf.bytes.subarray(0, 5).toString() === "%PDF-", "a saved trace saves a PDF report");
  check(tracePdf.doc.getPageCount() >= 2 && tracePdf.doc.getTitle() === `${DEMO}Trace report`, "the trace report has its pages and title");
  // (The handover report, the short one, is saved from a live trace below: it checks the facts
  // first, and the case report's check here is about a saved trace never checked.)
  // The same report as an Excel workbook (ADR-0037): stored, so its XML reads in the bytes.
  const traceXlsx = await saved("Save report (Excel)");
  const traceXml = traceXlsx.bytes.toString("utf8");
  check(
    traceXlsx.name.endsWith(".xlsx") && traceXlsx.bytes.subarray(0, 2).toString() === "PK" && traceXml.includes(`<dc:title>${DEMO}Trace report</dc:title>`),
    "a saved trace saves an Excel workbook",
  );
  check(
    ["Report", "Leads", "Small branches", "Transfers", "Labels"].every((n) => traceXml.includes(`<sheet name="${n}"`)) && traceXml.includes("Not to be handed over"),
    "the workbook has the report and the trace's tables",
  );
  // The Export menu in groups (ADR-0085): each group's choices under its own actions.
  if (!(await page.locator(".export-items").isVisible())) await page.locator(".export-menu > summary").click();
  const groups = await page.locator(".export-group").evaluateAll((els) =>
    els.map((g) => ({
      head: g.querySelector(".export-head")?.textContent?.trim(),
      named: !!g.getAttribute("aria-labelledby") && document.getElementById(g.getAttribute("aria-labelledby"))?.textContent?.trim() === g.querySelector(".export-head")?.textContent?.trim(),
      actions: [...g.querySelectorAll(":scope > .btn")].map((b) => b.textContent.trim()),
      options: [...g.querySelectorAll(":scope > .export-options > *")].length,
    })),
  );
  check(
    groups.map((g) => g.head).join(",") === "To hand over,Full reports,Data,Evidence,Picture" && groups.every((g) => g.named),
    `the Export menu is grouped as To hand over, Full reports, Data, Evidence and Picture (${groups.map((g) => g.head).join(",")})`,
  );
  check(
    groups[0]?.actions.join("|") === "Report to hand over (PDF)" &&
      groups[1]?.actions.join("|") === "Save full report (PDF)|Save report (HTML)|Save report (Excel)" &&
      groups[2]?.actions.join("|") === "Save report (JSON)|Save leads (CSV)",
    "the handover report comes first, alone; then the full reports; Data the JSON and CSV",
  );
  check(
    (await page.locator(".export-items .export-check").count()) === 4 && (await page.locator(".export-items .export-options .export-check").count()) === 4,
    "every option sits under its own group's actions, none between them",
  );
  check(!(await page.locator(".export-items [data-with-notes]").isChecked()), "notes go into a report only once asked for");
  await page.keyboard.press("Escape");
  // The same report as one HTML file, for a screen reader (ADR-0085): it loads and runs nothing.
  const traceHtml = await saved("Save report (HTML)");
  const traceHtmlText = traceHtml.bytes.toString("utf8");
  check(
    traceHtml.name.startsWith("DEMO-OpenChainTrail-report") && traceHtml.name.endsWith(".html") && traceHtmlText.startsWith("<!doctype html>") && traceHtmlText.includes("Content-Security-Policy") && !/<script/i.test(traceHtmlText),
    "a saved trace saves its report as one HTML file that loads nothing",
  );
  check(traceHtmlText.includes(`<title>${DEMO}Trace report</title>`) && traceHtmlText.includes("Leads are leads, not proof") && /<h2[^>]*>/.test(traceHtmlText), "the HTML report has the trace report's title, headings and disclaimer");

  // The case page lists the trace and the note; case notes save.
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Colonial Pipeline ransom/ }).first().click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  check((await page.$$(".case-trace")).length === 1, "the case lists one saved trace");
  check((await page.$$(".case-note")).length === 1, "the case lists one note on an address");
  await page.locator(".note-editor textarea").first().fill("Victim: Colonial Pipeline.\nRecords asked from Exchange X.");
  await page.getByRole("button", { name: "Save note" }).first().click();
  await page.waitForSelector("text=Saved.", { timeout: 5000 });
  await page.reload();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  check((await page.inputValue(".note-editor textarea")).includes("Records asked"), "case notes are kept");
  // Before a report: the check lists what to know, and stops nothing.
  await openReport();
  check(
    ((await pointedOut("trace_unverified").textContent()) ?? "").includes("No check of its facts is recorded"),
    "before a report, the check says the saved trace's facts were never verified",
  );
  check(
    ((await report.locator(".report-checks").textContent()) ?? "").includes("nothing is left out because of it"),
    "the check says the report can still be made, with nothing left out",
  );
  // The parts only: the 3D picture is a choice of its own, off unless chosen (ADR-0068).
  check((await report.locator(".report-part").getByRole("checkbox").count()) === 11 && (await report.locator(".report-part").getByRole("checkbox", { checked: true }).count()) === 9, "every part of the report is in to begin with but the person's own notes");
  check(!(await report.getByRole("checkbox", { name: /^Case notes/ }).isChecked()) && !(await report.getByRole("checkbox", { name: /^Notes on traces/ }).isChecked()), "notes written for oneself go into a report only when ticked");
  check(!(await report.locator(".report-scene").getByRole("checkbox").isChecked()), "the 3D picture is not in a report unless chosen");
  const casePdf = await pdfOf("Save as PDF");
  check(casePdf.name.startsWith("DEMO-OpenChainTrail-case-") && casePdf.doc.getPageCount() >= 3, "the case saves a PDF report with every trace");
  check(casePdf.doc.getTitle() === `${DEMO}Case report: Colonial Pipeline ransom`, "the case report is titled with the case");

  // Resume: the case offers the trace left open, and opens it as it was left.
  const resume = (await page.textContent(".resume")) ?? "";
  check(resume.includes("Last open") && resume.includes("BTC paid"), "the case offers the saved trace left open");
  await page.getByRole("link", { name: "Open it as you left it" }).click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  await page.waitForTimeout(600);
  check((await selectedLead()) === moved, "resuming opens the lead that was last selected");
  const resumedAt = await camera();
  check(
    Math.abs(resumedAt.zoom - leftAt.zoom) < 0.001 && Math.abs(resumedAt.x - leftAt.x) < 1 && Math.abs(resumedAt.y - leftAt.y) < 1,
    "and the graph where it was zoomed and moved to",
  );

  // A mark and a pin of the person's own, made on the saved trace: there again when the case is opened anew.
  const point = await page.evaluate(() => {
    const cy = window.__chaintrailCy;
    const n = cy.nodes(".lead").filter((x) => !x.isParent())[0] ?? cy.nodes()[0];
    cy.center(n);
    const p = n.renderedPosition();
    const box = cy.container().getBoundingClientRect();
    return { id: n.id(), x: box.left + p.x, y: box.top + p.y };
  });
  for (const pick of [page.getByRole("menuitemradio", { name: "Mark red" }), page.getByRole("menuitem", { name: "Pin it here" })]) {
    await page.mouse.click(point.x, point.y, { button: "right" });
    await pick.click();
    await page.waitForTimeout(200);
  }
  const own = (id) =>
    page.evaluate((i) => {
      const n = window.__chaintrailCy.getElementById(i);
      return `${n.hasClass("mark-red")} ${n.hasClass("pinned")}`;
    }, id);
  check((await own(point.id)) === "true true", "a point of the saved trace is marked and pinned");
  await page.waitForTimeout(1500);
  const savedAt = page.url();
  await page.goto(`${BASE}/?mock=1&away=1`);
  await page.goto(savedAt);
  await page.waitForSelector(".board .canvas", { timeout: 30000 });
  await page.waitForTimeout(900);
  check((await own(point.id)) === "true true", "the saved trace opens again with the mark and the pin");

  // Findings and bookmarks (ADR-0036 stage 2), from the details of the saved trace: the
  // selected address or transaction is bookmarked, then added to a new finding with its lead.
  // (Resumed as it was left, on the list or on the details: the selected lead's details open.)
  if (!(await page.locator(".details h2").first().isVisible())) await page.locator('.lead[aria-selected="true"]').click();
  const memory = page.locator(".details .memory-actions");
  await memory.getByRole("button", { name: "Bookmark", exact: true }).first().click();
  await memory.getByRole("button", { name: "Save bookmark" }).click();
  await memory.getByText(/^Bookmarked as/).first().waitFor({ timeout: 5000 });
  check(true, "an address or transaction is bookmarked from the trace's details");
  await memory.getByRole("button", { name: "Add to a finding…" }).click();
  await memory.getByLabel("Title").fill("Ransom moved to a deposit");
  check(await memory.getByRole("checkbox").isChecked(), "the selected lead is offered with it");
  await memory.getByRole("button", { name: /^Add the / }).click();
  // `.first()`: the note is also in a status line for screen readers.
  await memory.getByText(/^Added as finding f1/).first().waitFor({ timeout: 5000 });
  check(true, "it is added as a new finding");

  // The case page: the finding with its two records, written up and kept apart from the assessment.
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Colonial Pipeline ransom/ }).first().click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  const finding = page.locator(".finding").first();
  check((await finding.locator(".record-list li").count()) === 2, "the finding lists the address or transaction and the lead");
  await finding.getByRole("button", { name: "Edit" }).click();
  const editor = page.locator(".finding-editor");
  await editor.getByLabel("Observation", { exact: true }).fill("The lead ends at this address after 3 hops.");
  await editor.getByLabel("Assessment", { exact: true }).fill("Probably an exchange deposit; records to be asked.");
  await editor.getByLabel("Your confidence in the assessment").selectOption("moderate");
  await editor.getByRole("button", { name: "Save finding" }).click();
  await finding.getByText("Your confidence: Moderate").waitFor({ timeout: 5000 });
  // The editor goes, the focus goes back to its Edit button (never to the page's start).
  check((await page.evaluate(() => document.activeElement?.textContent ?? "")) === "Edit", "after Save finding the focus is back on Edit");
  const findingText = (await finding.textContent()) ?? "";
  check(
    findingText.includes("Observation") && findingText.includes("Assessment") && findingText.includes("yours, not computed by OpenChainTrail"),
    "the finding shows the observation apart from the assessment, which is marked as the investigator's",
  );
  await finding.getByRole("button", { name: "Earlier versions" }).click();
  await finding.locator(".history-list li").first().waitFor({ timeout: 5000 });
  check((await finding.locator(".history-list li").count()) === 1, "the finding keeps the version its edit replaced");
  check((await page.locator(".bookmarks li").count()) === 1, "the case lists the bookmark");

  // The activity log: what was done, newest first, including the reports made.
  const activity = (await page.locator(".activity-list").textContent()) ?? "";
  check(
    ["Finding f1 changed", "Finding f1 added", "Bookmark “", "Trace saved as t1", "Case notes changed", "Case report saved (PDF; left out: Case notes, Notes on traces, addresses and transactions)", "Report on saved trace t1", "Evidence bundle of saved trace t1 made"].every(
      (t) => activity.includes(t),
    ),
    "the case's activity lists traces, notes, findings, bookmarks and reports",
  );

  // Case notes: the earlier version (empty) can be put back, and the current one then becomes an earlier one.
  const notesPanel = page.locator("section", { has: page.getByRole("heading", { name: "Case notes" }) });
  await notesPanel.getByRole("button", { name: "Earlier versions" }).click();
  await notesPanel.getByRole("button", { name: "Put this version back" }).first().click();
  await notesPanel.getByText("Put back.").first().waitFor({ timeout: 5000 });
  check((await notesPanel.locator(".note-editor textarea").inputValue()) === "", "an earlier version of the case notes is put back");
  check((await notesPanel.locator(".history-list li").count()) === 2, "the replaced notes are kept as an earlier version too");
  await notesPanel.getByRole("button", { name: "Put this version back" }).first().click();
  await page.waitForTimeout(400);
  check((await notesPanel.locator(".note-editor textarea").inputValue()).includes("Records asked"), "and can be put back in turn");

  // A lead record opens the saved trace with that lead selected.
  await finding.locator(".record-list a").filter({ hasText: /^Lead / }).click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  await page.waitForTimeout(600);
  check((await selectedLead()) === moved, "a lead in a finding opens the saved trace on that lead");
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Colonial Pipeline ransom/ }).first().click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });

  // A removed finding can be added again from the activity log.
  await page.locator(".finding").first().getByRole("button", { name: "Remove…" }).click();
  await page.getByRole("button", { name: "Remove finding" }).click();
  await page.waitForTimeout(300);
  check((await page.locator(".finding").count()) === 0, "a finding can be removed");
  await page.getByRole("button", { name: "Removed findings" }).click();
  await page.getByRole("button", { name: "Add it again as a new finding" }).click();
  check((await page.locator(".finding-editor").getByLabel("Title").inputValue()) === "Ransom moved to a deposit", "a removed finding comes back in the editor");
  await page.getByRole("button", { name: "Add finding" }).click();
  await page.locator(".finding").first().waitFor({ timeout: 5000 });
  check(((await page.locator(".finding h3").first().textContent()) ?? "").startsWith("f2"), "it is added again as a new finding, under a new id");
  // A finding with nothing under it is pointed out, and the line leads to the finding.
  await page.getByRole("button", { name: "New finding" }).click();
  await page.locator(".finding-editor").getByLabel("Title").fill("Operator is known");
  await page.getByRole("button", { name: "Add finding" }).click();
  await page.locator(".finding").nth(1).waitFor({ timeout: 5000 });
  await openReport();
  check(((await pointedOut("finding_no_records").textContent()) ?? "").includes("Operator is known"), "a finding with no records under it is pointed out");
  await pointedOut("finding_no_records").getByRole("button").click();
  check(
    ((await page.evaluate(() => document.activeElement?.textContent)) ?? "").includes("Operator is known"),
    "the line leads to the finding on the page",
  );
  const casePdf2 = await pdfOf("Save as PDF");
  check(casePdf2.doc.getPageCount() >= casePdf.doc.getPageCount(), "the case report is made with the findings in it");

  // A part left out: the panel says the report will say so, and the HTML report does. The
  // file is one page that asks the network for nothing and runs nothing.
  await report.getByRole("checkbox", { name: /^Case notes/ }).check();
  await report.getByRole("checkbox", { name: /^Notes on traces/ }).check();
  await report.getByRole("checkbox", { name: /^Method/ }).uncheck();
  check(((await report.locator(".report-kept").textContent()) ?? "").includes("this part was left out: Method"), "leaving a part out is said before the report is made");
  const html = await saved("Save as HTML");
  const htmlText = html.bytes.toString("utf8");
  check(html.name.startsWith("DEMO-OpenChainTrail-case-") && html.name.endsWith(".html") && htmlText.startsWith("<!doctype html>"), "the case saves an HTML report");
  // A picture would be in the file itself (the 3D scene as data), and a link goes only to a part of the same page.
  check(
    !/<script|<link|<iframe|\son[a-z]+=|url\(|@import|https?:\/\//i.test(htmlText) &&
      (htmlText.match(/<img\b[^>]*>/g) ?? []).every((t) => /\ssrc="data:image\/png;base64,[A-Za-z0-9+/=]+"/.test(t)) &&
      (htmlText.match(/\shref="[^"]*"/g) ?? []).every((t) => /^\shref="#part-\d+"$/.test(t)),
    "the HTML report holds no script, no link out and nothing to load",
  );
  check(/<svg class="picture"/.test(htmlText) && /<nav class="contents"/.test(htmlText), "the HTML report draws each trace's graph and lists its parts");
  const sheet = await browser.newPage({ viewport: { width: 1100, height: 900 } });
  const asked = [];
  sheet.on("request", (r) => asked.push(r.url()));
  const htmlPath = join(tmpdir(), `chaintrail-e2e-report-${process.pid}.html`);
  await writeFile(htmlPath, html.bytes);
  await sheet.goto(pathToFileURL(htmlPath).href);
  const sheetText = (await sheet.textContent("body")) ?? "";
  check(asked.length === 1 && asked[0].startsWith("file:"), "opening the HTML report asks the network for nothing");
  check(
    (await sheet.title()) === `${DEMO}Case report: Colonial Pipeline ransom` &&
      ["Limits of this report", "Findings", "Operator is known", "Leads are leads, not proof"].every((t) => sheetText.includes(t)),
    "the HTML report reads as the case report: its limits, findings and the leads-are-not-proof line",
  );
  check(
    sheetText.includes("Left out of this report: Method.") && !sheetText.includes("the rules behind this report's verdicts"),
    "the HTML report says which part was left out, and leaves only that out",
  );
  check(sheetText.includes("has no records linked to it"), "the HTML report says under its limits what the check pointed out");
  check(
    (await sheet.locator("h1").count()) === 1 && (await sheet.locator("h3").count()) >= 4 && (await sheet.locator("table").count()) >= 1,
    "the HTML report has its headings and tables",
  );
  await sheet.close();
  await rm(htmlPath, { force: true });
  check(
    await page
      .locator(".activity-list")
      .getByText("Case report saved (HTML; left out: Method)")
      .waitFor({ timeout: 5000 })
      .then(
        () => true,
        () => false,
      ),
    "the case's activity notes the HTML report and the part left out",
  );
  // The same report as Excel: the report sheet says which part was left out.
  const caseXlsx = await saved("Save as Excel");
  const caseXml = caseXlsx.bytes.toString("utf8");
  check(
    caseXlsx.name.startsWith("DEMO-OpenChainTrail-case-") &&
      caseXlsx.name.endsWith(".xlsx") &&
      caseXml.includes(`<dc:title>${DEMO}Case report: Colonial Pipeline ransom</dc:title>`) &&
      caseXml.includes("Left out of this report: Method.") &&
      !caseXml.includes("the rules behind this report's verdicts"),
    "the case saves an Excel workbook that says which part was left out, and leaves only that out",
  );
  check(
    await page
      .locator(".activity-list")
      .getByText("Case report saved (Excel; left out: Method)")
      .waitFor({ timeout: 5000 })
      .then(
        () => true,
        () => false,
      ),
    "the case's activity notes the Excel report",
  );
  // The choice of parts is remembered for the next report in this window; put Method back.
  await page.reload();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  await openReport();
  check(!(await report.getByRole("checkbox", { name: /^Method/ }).isChecked()), "the parts picked are remembered for the next report");
  await report.getByRole("checkbox", { name: /^Method/ }).check();
  await report.getByRole("button", { name: "Close" }).click();
  check((await report.count()) === 0, "the report panel closes");
  check((await page.evaluate(() => document.activeElement?.textContent ?? "")) === "Report…", "closing the report panel gives the focus back to its button");

  // A check of the saved trace's facts is recorded in the case, and the next report's check
  // reads it: in demo mode nothing is checked, so it says incomplete, never verified.
  await page.locator(".case-trace a").first().click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  // The link went with the case page; the focus is in the new page's
  // content (not back at the start of the document), and the window's title names the page.
  check(await page.evaluate(() => !!document.activeElement && document.activeElement !== document.body && !!document.getElementById("main")?.contains(document.activeElement)), "after a link to another page the focus is in the page's content");
  check((await page.title()) === "Saved trace · OpenChainTrail", "the window's title names the page");
  // Opened as it was left: the details stand over the list the check's result is in.
  if (await page.getByRole("button", { name: "Back to results" }).isVisible()) await page.getByRole("button", { name: "Back to results" }).click();
  await page.getByRole("button", { name: "Verify facts" }).click();
  await page.waitForSelector(".verify-panel", { timeout: 10000 });
  await page.locator(".current-case, .breadcrumbs a").filter({ hasText: /Colonial Pipeline ransom/ }).first().click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  await openReport();
  check(
    (await pointedOut("trace_unverified").count()) === 1 && /no fact could be checked/.test((await pointedOut("trace_unverified").textContent()) ?? ""),
    "after a check that could check nothing (the demo's), the saved trace is still said as not checked",
  );
  await report.getByRole("button", { name: "Close" }).click();

  // Search (ADR-0036 stage 3): Ctrl+K from anywhere; words find the case notes, an id is
  // looked up on its chain or found in the saved trace it started.
  await page.keyboard.press("Control+k");
  const searchBox = page.getByRole("combobox", { name: "Search" });
  check(await searchBox.evaluate((e) => e === document.activeElement), "Ctrl+K goes to the search box");
  await searchBox.fill("records asked");
  const results = page.locator(".search-results");
  await results.getByText(/ match/).waitFor({ timeout: 5000 });
  const resultsText = (await results.textContent()) ?? "";
  check(resultsText.includes("Case: Colonial Pipeline ransom") && resultsText.includes("Case notes"), "words find the case notes, naming the case");
  check((await results.locator("mark").first().textContent()) === "Records asked", "the match is marked in its context");
  await searchBox.press("Escape");
  check((await results.count()) === 0, "Escape closes the results");
  await searchBox.fill(TXID);
  await results.getByText(/ match/).waitFor({ timeout: 5000 });
  const options = results.getByRole("option");
  check(((await options.first().textContent()) ?? "").startsWith("Look up"), "an id is offered for look-up on its chain first");
  check(((await options.nth(1).textContent()) ?? "").includes("where it started · Bitcoin"), "and found as where a saved trace started, on its chain");
  await searchBox.press("ArrowDown");
  await searchBox.press("Enter");
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  const crumbs = (await page.locator('nav[aria-label="Breadcrumb"]').textContent()) ?? "";
  check(crumbs === "CasesColonial Pipeline ransomSaved trace t1", "a saved trace shows where it sits: cases, case, trace");
  await page.locator('nav[aria-label="Breadcrumb"]').getByRole("link", { name: "Colonial Pipeline ransom" }).click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  check((await page.locator(".imported-trace").count()) === 0, "a trace made here carries no imported mark");

  // A case file brought in from elsewhere: its traces say so until Verify facts passes here.
  const ownCase = page.url();
  const exported = await saved("Export case file");
  const bundlePath = join(tmpdir(), `chaintrail-e2e-${process.pid}.json`);
  await writeFile(bundlePath, exported.bytes);
  await page.getByRole("link", { name: "Cases", exact: true }).first().click();
  await page.getByLabel("Case file (.json)").setInputFiles(bundlePath);
  await page.waitForSelector(".case-trace .imported-trace", { timeout: 10000 });
  check(
    ((await page.locator(".case-trace .imported-trace").first().textContent()) ?? "").includes("Imported from another case file: not checked on this computer"),
    "an imported case marks its traces as not checked on this computer",
  );
  await page.locator(".case-trace").first().getByRole("link", { name: "Open as saved" }).click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  const mark = page.locator(".continuation.imported-trace");
  check((await mark.count()) === 1, "the imported trace's page carries the mark");
  check(exported.bytes.toString("utf8").includes('"usd_micros"') && (await page.locator(".story-worth").count()) === 0, "a worth inside somebody else's case file is not shown");
  // Every report on it says so on its first page (ADR-0088 part B): the HTML file prints the
  // blocks the PDFs and the Excel report sheet print.
  const importedHtml = (await saved("Save report (HTML)")).bytes.toString("utf8");
  check(importedHtml.includes("Imported from another case file: not checked on this computer"), "the imported trace's report carries the mark");
  await page.keyboard.press("Escape");
  await mark.getByRole("button", { name: "Verify facts" }).click();
  await page.waitForSelector(".verify-panel", { timeout: 10000 });
  check((await mark.count()) === 1, "a check that does not pass (demo mode) leaves the mark");

  // A label in it that would read as another name (a text-direction character) is refused, in
  // words, and nothing is imported (ADR-0090).
  const tampered = JSON.parse(exported.bytes.toString("utf8"));
  const viewText = JSON.stringify(tampered.traces[0].view);
  const labelAt = viewText.indexOf('"entity":"') + '"entity":"'.length;
  check(labelAt > 20, "the exported trace names a label");
  tampered.traces[0].view = JSON.parse(`${viewText.slice(0, labelAt)}\u202E${viewText.slice(labelAt)}`);
  await writeFile(bundlePath, JSON.stringify(tampered));
  await page.getByRole("link", { name: "Cases", exact: true }).first().click();
  const rows = page.locator("table.ledger tbody tr");
  await rows.first().waitFor({ timeout: 5000 });
  const before = await rows.count();
  await page.getByLabel("Case file (.json)").setInputFiles(bundlePath);
  const refused = page.locator(".error[role=alert]").filter({ hasText: "was not imported" });
  await refused.waitFor({ timeout: 10000 });
  const refusedText = (await refused.textContent()) ?? "";
  check(
    /trace t1 \(at .*entity\) holds a text-direction character \(U\+202E\)\. Such a character can make text read as something it is not/.test(refusedText) && !refusedText.includes("\u202E"),
    `a label that would read as another name is refused in words, naming where (${refusedText.slice(0, 120)})`,
  );
  check((await rows.count()) === before, "and no case is imported");
  await rm(bundlePath, { force: true });
  await page.goto(ownCase);
  await page.waitForSelector(".case-trace", { timeout: 10000 });

  // Run again: the live trace page with the saved settings (6 hops), started at once.
  await page.getByRole("link", { name: "Run again with current data" }).click();
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  const url = new URL(page.url());
  check(url.hash.includes("hops=6") && url.hash.includes("vout=1"), "running again keeps the saved settings");

  // The start page lists what was opened, to pick again.
  await page.goto(`${BASE}/?mock=1#/`);
  await page.waitForSelector(".recent-list", { timeout: 5000 });
  const recentText = (await page.textContent(".recent-list")) ?? "";
  check(recentText.includes("Saved trace") && recentText.includes("Trace, Bitcoin"), "the start page lists recent traces and saved traces");
  const recentTrace = await page.locator(".recent-list a").filter({ hasText: /^Forward from/ }).first().getAttribute("href");
  check(!!recentTrace && !recentTrace.includes("run="), "a recent trace reopens with its settings, without running");

  // At 1024 x 768 with its case open, the bars above a saved trace leave the board most of the
  // window (ADR-0085): the top bar one row (the breadcrumb names the case), the record one line.
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.goto(`${BASE}/?mock=1#/cases`);
  await page.getByRole("link", { name: "Colonial Pipeline ransom", exact: true }).first().click();
  await page.waitForSelector(".case-trace", { timeout: 5000 });
  await page.locator(".case-trace a").first().click();
  await page.waitForSelector(".saved-record", { timeout: 10000 });
  await page.waitForTimeout(500);
  const chrome = await page.evaluate(() => ({
    bar: document.querySelector(".topbar").getBoundingClientRect().height,
    record: document.querySelector(".saved-record").getBoundingClientRect().height,
    // An imported copy adds its own one-line mark; the rest is measured without it.
    board: document.querySelector('[role="tablist"]').getBoundingClientRect().top - (document.querySelector(".continuation.imported-trace")?.getBoundingClientRect().height ?? 0),
    imported: Math.round(document.querySelector(".continuation.imported-trace")?.getBoundingClientRect().height ?? 0),
    chip: document.querySelectorAll(".current-case").length,
    crumb: [...document.querySelectorAll(".breadcrumbs a")].some((a) => a.textContent === "Colonial Pipeline ransom"),
  }));
  check(chrome.chip === 0 && chrome.crumb && chrome.bar < 60, `the top bar stays one row, the case named in the breadcrumb (${JSON.stringify(chrome)})`);
  check(chrome.record < 50 && chrome.imported < 50 && chrome.board < 260, `the saved trace's notes are one line each, and the board starts in the top third (${JSON.stringify(chrome)})`);
  await page.locator(".saved-record summary").click();
  check((await page.locator(".saved-record details").textContent()).includes("Saved into the case"), "the record's details open in place");

  // A narrow window keeps the current case reachable.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`${BASE}/?mock=1#/cases`);
  await page.waitForTimeout(500);
  const box = await page.$eval(".current-case", (e) => {
    const r = e.getBoundingClientRect();
    return { right: r.right, width: window.innerWidth };
  });
  check(box.right <= box.width + 1, "the current case fits a narrow window");

  // "Verify facts" (ADR-0016) on a live trace: in demo mode nothing is checked, and the
  // result says so instead of passing.
  await page.goto(`${BASE}/?mock=1#/trace?${TRACE}&run=1`);
  await page.waitForSelector(".summary-amount", { timeout: 30000 });
  await page.getByRole("button", { name: "Verify facts" }).click();
  await page.waitForSelector(".verify-panel", { timeout: 10000 });
  const panel = (await page.textContent(".verify-panel")) ?? "";
  check(panel.includes("no fact could be checked") && panel.includes("demo mode"), "Verify facts shows its result, and demo mode does not pass");
  // The verdict is said in one sentence from a status line that was there before;
  // the panel itself is not a live region (it would be read whole).
  check((await page.locator(".verify-panel").getAttribute("role")) === null, "the result panel is not a live region");
  check(
    await page.locator('.side .sr-only[role="status"]').evaluateAll((els) => els.some((e) => (e.textContent ?? "").startsWith("Verify facts finished: Not checked"))),
    "the verdict is said once, in a sentence",
  );
  // "Report to hand over" (ADR-0089): the short report (ADR-0061), the same trace on two pages
  // at most. Its facts are checked here already: it is saved at once, with that check's result.
  const shortPdf = await pdfOf(HANDOVER);
  check(aboutSheets.get(page) === true, "the first press of the handover report asks for the details of its first page, with a way to skip them");
  {
    const again = await pdfOf(HANDOVER);
    check(aboutSheets.get(page) === false && again.name === shortPdf.name, "a second press makes the report at once: the details are asked once for a trace");
  }
  check(
    shortPdf.name.startsWith("DEMO-OpenChainTrail-short-report") && shortPdf.doc.getPageCount() <= 2 && shortPdf.doc.getTitle() === `${DEMO}Short trace report`,
    "the handover report is the short report, of two pages at most",
  );
  const handoverSaid = await page
    .locator(".handover-status")
    .filter({ hasText: "The report says its facts were not checked: the check could confirm none." })
    .first()
    .waitFor({ timeout: 10000 })
    .then(() => true, () => false);
  check((await page.locator("[data-check-again]:visible").count()) === 1, "a check on record is printed, and a new one is the person's choice");
  check(handoverSaid, "after Verify facts, the handover report is saved with the check's result, and the line says so");
  {
    // Not checked yet: it runs the check first, says so with the check's progress, and can be
    // saved before the check ends: that copy says its facts were not checked, and is the only one.
    const slow = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await slow.goto(`${BASE}/?mock=1&delay=3000#/trace?${TRACE}&run=1`);
    await slow.waitForSelector(".story-headline", { timeout: 30000 });
    await slow.locator(".story-todo [data-handover-report]").click();
    const asked = await slow.locator("aside.side [data-handover-waiting]").waitFor({ timeout: 5000 }).then(() => true, () => false);
    check(asked, "while the form for page one is open, the place of the check's progress says it waits for the answer");
    await skipAbout(slow);
    check((await slow.locator("[data-handover-waiting]").count()) === 0, "and no longer once it is answered");
    // Skipped before the check's plan has come (a tenth of a second), it says "that matter most": as right.
    const waiting = await slow.locator(".handover-status").filter({ hasText: /Checking the facts (first|that matter most)/ }).waitFor({ timeout: 5000 }).then(() => true, () => false);
    check(waiting, "the handover report on a trace not checked yet waits for the check, and says so");
    // One line with a bar, in one place on the page; the reasons are behind a fold.
    const line = slow.locator("aside.side .verify-progress");
    await line.waitFor({ timeout: 5000 });
    check((await line.count()) === 1 && (await line.locator("progress").count()) === 1, "the check's progress is one line with a bar");
    check((await slow.locator(".handover-status").textContent()).match(/\d+ of \d+ checked/) === null, "and the report's line does not repeat it");
    check(!(await line.locator("details").evaluate((d) => d.open)) && (await line.locator("summary").textContent()) === "Why does it take this long?", "why it takes this long is behind a fold");
    const [early] = await Promise.all([slow.waitForEvent("download", { timeout: 15000 }), slow.getByRole("button", { name: "Save it now, without the check" }).click()]);
    check(early.suggestedFilename().startsWith("DEMO-OpenChainTrail-short-report"), "it can be saved at once, without waiting for the check");
    check(early.suggestedFilename().includes("-not-checked"), "and its name says it is not checked");
    let second = false;
    slow.on("download", () => (second = true));
    await line.waitFor({ state: "detached", timeout: 20000 });
    await slow.waitForTimeout(1500);
    check(!second, "one press gives one file: none follows when the check ends");
    const after = await slow.locator(".handover-status").filter({ hasText: "Its facts were not checked: it was saved without waiting for the check." }).count();
    check(after === 1, "and the line says that copy's facts were not checked");
    await slow.close();
  }
  // By keyboard the focus stays with the action: never dropped to the top of the page because its
  // button was switched off, moved to the panel that opened, or its menu closed.
  for (const [width, view] of [[1440, null], [1024, "Graph"]]) {
    const where = `${width} px, ${view ?? "Story"}`;
    const kb = await browser.newPage({ viewport: { width, height: 900 } });
    await kb.goto(`${BASE}/?mock=1&delay=1500#/trace?${TRACE}&run=1`);
    await kb.waitForSelector(".story-headline", { timeout: 30000 });
    if (view) await kb.getByRole("tab", { name: view, exact: true }).click();
    const on = (selector) =>
      kb.waitForFunction((x) => document.activeElement?.matches(x) && document.activeElement.getClientRects().length > 0, selector, { timeout: 4000 }).then(() => true, () => false);
    const press = async (locator) => {
      await locator.focus();
      await kb.keyboard.press("Enter");
    };
    const REPORT = "[data-handover-report]";
    const VERIFY = "[data-verify-facts]";
    // The details form, then the report without waiting for its check.
    await press(kb.locator(`${REPORT}:visible`));
    await press(kb.locator("[data-about-skip]"));
    const early = kb.getByRole("button", { name: "Save it now, without the check" });
    await early.waitFor({ timeout: 5000 });
    check(await on(REPORT), `${where}: while the report waits for its check, the focus is on the report's button`);
    const [file] = await Promise.all([kb.waitForEvent("download", { timeout: 20000 }), press(early)]);
    check(!!file && (await on(REPORT)), `${where}: once the report is saved, it is there again`);
    await kb.locator(".verify-progress").waitFor({ state: "detached", timeout: 20000 });
    await press(kb.locator(`${VERIFY}:visible`));
    await kb.locator(".verify-progress:visible").waitFor({ timeout: 5000 });
    check(await on(VERIFY), `${where}: while the facts are checked, the focus is on "Verify facts"`);
    await kb.locator(".verify-progress").waitFor({ state: "detached", timeout: 20000 });
    await kb.waitForTimeout(300);
    check(await on(VERIFY), `${where}: and still when the check has ended`);
    await press(kb.locator(".export-menu > summary"));
    await Promise.all([kb.waitForEvent("download", { timeout: 30000 }), press(kb.getByRole("button", { name: "Save full report (PDF)" }))]);
    check(await on(".export-menu > summary"), `${where}: after a report from the Export menu, the focus is on the menu's button`);
    await kb.close();
  }
  {
    // An account trace (ADR-0093 point 5): the check of the answer's facts runs, the report is
    // saved with it once, and checking every fact is offered, never started.
    const acct = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await acct.goto(
      `${BASE}/?mock=1&delay=3000#/trace?chain=ethereum&hash=0xd4fb772dab980fe6d6d59e2f414e7b499cddd8616e6edb272316fc8e57a73635&to=0x57efff6c3ef1891662c04adfd0fb92aeda736456&token=0xdac17f958d2ee523a2206206994597c13d831ec7&dir=forward&run=1`,
    );
    await acct.waitForSelector(".story-headline", { timeout: 30000 });
    const before = acct.locator("aside.side .check-time");
    await before.waitFor({ timeout: 5000 });
    check((await before.textContent()) === "Checking every fact takes 1 to 3 minutes. Check only the facts behind the answer (under a minute).", "before a check starts, the panel says how long it takes and offers the check of the answer's facts");
    const status = (text) => acct.locator(".handover-status").filter({ hasText: text }).first().waitFor({ timeout: 8000 }).then(() => true, () => false);
    const first = acct.waitForEvent("download", { timeout: 20000 }).then((d) => d, () => null);
    await acct.locator(".story-todo [data-handover-report]").click();
    await skipAbout(acct);
    check(await status("Checking the facts that matter most; the report is saved when that ends."), "on an account trace the handover report starts with the short check, and says so");
    const quickCopy = await first;
    check(quickCopy !== null && quickCopy.suggestedFilename().startsWith("DEMO-OpenChainTrail-short-report"), "the report is saved as soon as that check is in");
    let more = false;
    acct.on("download", () => (more = true));
    // The demo's check confirms nothing, and the line says so plainly: never "checked (Not checked)".
    check(await status("the check could confirm none"), "its line says what the check of the answer's facts found");
    const all = acct.locator(".handover-status").getByRole("button", { name: "Check every fact too" }).first();
    check((await all.count()) === 1 && (await acct.locator(".verify-progress").count()) === 0, "checking every fact is offered beside it, not started");
    await all.click();
    const running = acct.locator("aside.side .verify-progress");
    await running.waitFor({ timeout: 5000 });
    check(((await running.textContent()) ?? "").startsWith("Every fact"), "pressing it starts the check of every fact");
    await running.getByRole("button", { name: "Stop", exact: true }).click();
    check(await running.getByRole("button", { name: "Stopping…" }).waitFor({ timeout: 500 }).then(() => true, () => false), "Stop says at once that it is stopping");
    await running.waitFor({ state: "detached", timeout: 20000 });
    check(!more, "and no second report is saved by itself");
    await acct.close();
  }

  // Settings: for each key, one of the wrong shape is refused; a key is kept, shown only by
  // its end, and removed. Each key has its own section.
  // Settings has its own gear in the top bar too.
  check(
    (await page.locator(".topbar > a.settings-open").getAttribute("href")) === "#/settings" && (await page.locator(".topbar > a.settings-open").textContent()) === "Settings",
    "a gear in the top bar opens Settings",
  );
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Settings", exact: true }).click();
  await page.waitForSelector("text=Alchemy key", { timeout: 10000 });
  for (const k of [
    { id: "alchemy-key", label: "Alchemy API key", shape: "20 to 64 letters", good: "alch_ABCDEFGHIJKLMNOPQRSTUV9876", end: "76", name: "Alchemy" },
    { id: "infura-key", label: "Infura API key", shape: "32 letters a-f", good: "0123456789abcdef0123456789ab5678", end: "78", name: "Infura" },
    { id: "trongrid-key", label: "TronGrid API key", shape: "20 to 64 letters", good: "0b2c4d6e-1a3b-4c5d-8e9f-0a1b2c3dAAAA", end: "AA", name: "TronGrid" },
    { id: "tronscan-key", label: "Tronscan API key", shape: "20 to 64 letters", good: "9f8e7d6c-5b4a-4c3d-8e2f-1a0b9c8dBBBB", end: "BB", name: "Tronscan" },
    { id: "fastnear-key", label: "FastNEAR API key", shape: "16 to 200 letters", good: "not-a-real-fastnear-key-CC", end: "CC", name: "FastNEAR" },
  ]) {
    const sec = page.locator(`details[aria-labelledby="${k.id}"]`);
    check(!(await sec.getByLabel(k.label).isVisible()), `the ${k.name} key's part is folded to its title`);
    await sec.locator("> summary").click();
    await sec.getByLabel(k.label).fill("not a key");
    await sec.getByRole("button", { name: "Save", exact: true }).click();
    await sec.locator(".error").waitFor({ timeout: 5000 });
    check((await sec.locator(".error").textContent())?.includes(k.shape), `a ${k.name} key of the wrong shape is refused`);
    await sec.getByLabel(k.label).fill(k.good);
    await sec.getByRole("button", { name: "Save", exact: true }).click();
    await sec.getByText("A key ending in").waitFor({ timeout: 5000 });
    const shown = (await page.textContent(".page")) ?? "";
    check(shown.includes(`…${k.end}`) && !shown.includes(k.good.slice(0, 10)), `a saved ${k.name} key shows only its last two characters`);
    await sec.getByRole("button", { name: "Remove key" }).click();
    await sec.getByText("No key saved").first().waitFor({ timeout: 5000 });
    check(true, `the ${k.name} key can be removed`);
  }

  // The Tron sections say how to get a key, and what each service's terms ask of the user.
  const tronscanText = (await page.locator('details[aria-labelledby="tronscan-key"]').textContent()) ?? "";
  check(
    tronscanText.includes("open Developer, then API") && tronscanText.includes("Create API Key"),
    "the Tronscan section gives the Developer → API → Create API Key steps",
  );
  check(
    tronscanText.includes("sanctioned parties") && tronscanText.includes("with or without a key"),
    "the Tronscan section says whom its terms exclude",
  );
  const trongridText = (await page.locator('details[aria-labelledby="trongrid-key"]').textContent()) ?? "";
  check(trongridText.includes("allowlists and JWT off"), "the TronGrid section says to leave allowlists and JWT off");

  // Two payments in one case (ADR-0068 addendum): the second one's report asks for its own details
  // and never prints the first one's address and account.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
    const two = await ctx.newPage();
    two.on("pageerror", (e) => errors.push(String(e)));
    const OWN = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    const STORY = "The first payment went to a false exchange.";
    const save = async (hash) => {
      await two.goto(`${BASE}/?mock=1#/trace?${hash}&run=1`);
      await two.getByRole("button", { name: "Save to case…" }).waitFor({ timeout: 30000 });
      await two.getByRole("button", { name: "Save to case…" }).click();
      const name = two.getByLabel("Name of the new case");
      if (await name.isVisible().catch(() => false)) await name.fill("Two payments");
      await two.getByRole("button", { name: "Save", exact: true }).click();
      await two.getByRole("link", { name: "Open the saved trace" }).click();
      await two.waitForSelector(".saved-record", { timeout: 10000 });
    };
    const html = async () => {
      await two.locator(".export-menu summary, summary", { hasText: /^Export/ }).first().click();
      const [d] = await Promise.all([two.waitForEvent("download"), two.getByRole("button", { name: "Save report (HTML)" }).click()]);
      return readFile(await d.path(), "utf8");
    };
    const sheet = two.locator(".about-sheet");
    await save(TRACE);
    await two.locator("summary", { hasText: /^Export/ }).first().click();
    await two.getByRole("button", { name: /^Details for page one/ }).click();
    await sheet.getByLabel("Victim or complainant (optional)").fill("A. Person");
    await sheet.getByLabel("Own address (paid from) (optional)").fill("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t");
    check(/a Tron address, but the payment traced here was made on Bitcoin/.test((await sheet.textContent()) ?? ""), "an own address of another chain is noticed in the form");
    await sheet.getByLabel("Own address (paid from) (optional)").fill(OWN);
    await sheet.getByLabel("What happened (optional)").fill(STORY);
    await sheet.getByRole("button", { name: "Keep these details" }).click();
    await sheet.waitFor({ state: "detached" });
    const first = await html();
    check(first.includes(OWN) && first.includes(STORY) && first.includes("Do not hand it over"), "the first payment's report prints its own details, and that it is a demo");
    await save(TRACE.replace("vout=1", "vout=0"));
    await two.locator("[data-handover-report]:visible").first().click();
    await sheet.waitFor({ timeout: 5000 });
    check(
      (await sheet.getByLabel("Victim or complainant (optional)").inputValue()) === "A. Person" &&
        (await sheet.getByLabel("Own address (paid from) (optional)").inputValue()) === "" &&
        (await sheet.getByLabel("What happened (optional)").inputValue()) === "",
      "the second payment's report asks for its own address and account, the name kept from the case",
    );
    await two.keyboard.press("Escape");
    const second = await html();
    check(second.includes("A. Person") && !second.includes(OWN) && !second.includes(STORY), "the second payment's report prints none of the first one's");
    const secondPage = two.url();
    // The case file leaves out what was given for the reports when the person asks for it.
    await two.locator('nav[aria-label="Breadcrumb"]').getByRole("link").nth(1).click(); // Cases, then the case
    const bare = two.getByLabel("Leave the name, addresses and account out");
    await bare.waitFor({ timeout: 5000 });
    const caseFile = async () => {
      const [d] = await Promise.all([two.waitForEvent("download"), two.getByRole("button", { name: "Export case file" }).click()]);
      return readFile(await d.path(), "utf8");
    };
    const whole = await caseFile();
    await bare.check();
    const without = await caseFile();
    check([OWN, STORY, "A. Person"].every((x) => whole.includes(x) && !without.includes(x)), "a case file leaves out the name, own address and account when asked to");
    // The case's own name is left out too where the report is asked for without the details, or with the fields emptied.
    const handover = async (answer) => {
      await two.goto(`${BASE}/?mock=1#/`);
      await two.goto(secondPage);
      await two.reload();
      await two.locator("[data-handover-report]:visible").first().click();
      await sheet.waitFor({ timeout: 10000 });
      const [d] = await Promise.all([two.waitForEvent("download", { timeout: 30000 }), answer()]);
      return pdfWords(await readFile(await d.path()));
    };
    const name = sheet.getByLabel("Victim or complainant (optional)");
    const keep = sheet.getByRole("button", { name: "Keep these and make the report" });
    const kept = await handover(() => keep.click());
    check(kept.includes("A. Person"), "a handover report made with the case's name prints it");
    const skippedReport = await handover(() => sheet.locator("[data-about-skip]").click());
    check(skippedReport.includes("Short trace report") && !skippedReport.includes("A. Person"), "\"Skip\" leaves the case's own name out of the handover report");
    const emptied = await handover(async () => {
      await name.fill("");
      await keep.click();
    });
    check(emptied.includes("Short trace report") && !emptied.includes("A. Person"), "a name taken out of the form is not in the handover report");
    await ctx.close();
  }

  // Two payments outside a case: the second form says the name is the last report's, and clears it.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const two = await ctx.newPage();
    two.on("pageerror", (e) => errors.push(String(e)));
    const sheet = two.locator(".about-sheet");
    const name = sheet.getByLabel("Victim or complainant (optional)");
    const open = async (hash) => {
      // By way of the start page, so the menu waited for is the new trace's.
      await two.goto(`${BASE}/?mock=1#/`);
      await two.locator(".example-link").first().waitFor();
      await two.goto(`${BASE}/?mock=1#/trace?${hash}&run=1`);
      await two.locator(".export-menu > summary").waitFor({ timeout: 30000 });
      await two.locator(".export-menu > summary").click();
      await two.getByRole("button", { name: /^Details for page one/ }).click();
      await sheet.waitFor();
    };
    const OTHER = "txid=3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd&vout=0&dir=backward";
    await open(TRACE);
    check((await sheet.locator(".about-carried").count()) === 0, "the first report's form says nothing of an earlier one");
    await name.fill("A. Person");
    await sheet.getByRole("button", { name: "Keep these details" }).click();
    await sheet.waitFor({ state: "detached" });
    await open(OTHER);
    check((await name.inputValue()) === "A. Person" && /from your last report/.test((await sheet.locator(".about-carried").textContent()) ?? ""), "a second report's form says whose name it opens with");
    if (process.env.CT_E2E_SHOTS) await two.screenshot({ path: join(process.env.CT_E2E_SHOTS, "about-carried.png") });
    await sheet.getByRole("button", { name: "Clear them" }).click();
    check((await name.inputValue()) === "" && (await sheet.locator(".about-carried").count()) === 0, "\"Clear them\" empties the name and the reference");
    await ctx.close();
  }

  // What is typed is never lost, and a report made right after saving says whose it is.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
    const p = await ctx.newPage();
    p.on("pageerror", (e) => errors.push(String(e)));
    await p.goto(`${BASE}/?mock=1#/cases`);
    await p.getByLabel(/title|name/i).first().fill("Stolen savings");
    await p.getByRole("button", { name: /^(Create|New|Start).*case/i }).first().click();
    await p.getByRole("button", { name: "New finding" }).waitFor();
    const casePage = p.url();
    const editor = p.locator(".finding-editor");
    const notes = p.locator("section", { has: p.getByRole("heading", { name: "Case notes" }) }).locator("textarea");
    await p.getByRole("button", { name: "New finding" }).click();
    await editor.getByRole("button", { name: "Add finding" }).click();
    check(((await editor.getByRole("alert").textContent()) ?? "").includes("Write a title"), "an empty finding says what is missing");
    await editor.getByLabel("What happened, in your words").fill("They promised me ten percent a week. Then the site was gone.");
    await notes.fill("Call the exchange on Monday");
    const away = async () => {
      await p.goto(`${BASE}/?mock=1#/`);
      await p.locator(".example-link").first().waitFor();
      await p.goto(casePage);
      await p.reload();
      await p.getByRole("heading", { name: "Case notes" }).waitFor();
    };
    await away();
    check((await editor.getByLabel("What happened, in your words").inputValue()).includes("Then the site was gone"), "a finding typed and not added is back after leaving the page");
    check((await notes.inputValue()) === "Call the exchange on Monday" && (await p.locator(".draft-back").count()) === 2, "so is a case note, and both say so");
    await editor.getByRole("button", { name: "Add finding" }).click();
    await p.locator(".finding").first().waitFor();
    check(((await p.locator(".finding h3").first().textContent()) ?? "").includes("They promised me ten percent a week."), "a finding without a title takes its first words");
    await p.locator(".note-editor", { has: p.getByLabel(/What the case is about/) }).getByRole("button", { name: "Save note" }).click();
    await p.waitForTimeout(400);
    await away();
    check((await editor.count()) === 0 && (await p.locator(".draft-back").count()) === 0, "saved, neither comes back as unsaved");
    // The case names the person; a trace saved into it is reported from its own page.
    await p.evaluate(() => {
      const k = Object.keys(sessionStorage).find((x) => (sessionStorage.getItem(x) ?? "").includes("Stolen savings"));
      const v = JSON.parse(sessionStorage.getItem(k));
      const put = (o) => {
        if (o && typeof o === "object") {
          if (o.title === "Stolen savings" && Array.isArray(o.traces)) o.about = { name: "A. Person", reference: "R-77", own_address: "", what_happened: "" };
          Object.values(o).forEach(put);
        }
      };
      put(v);
      sessionStorage.setItem(k, JSON.stringify(v));
    });
    await p.reload();
    await p.goto(`${BASE}/?mock=1#/trace?${TRACE}&run=1`);
    await p.getByRole("button", { name: "Save to case…" }).first().click();
    await p.locator(".save-to-case button[type=submit]").click();
    await p.getByRole("link", { name: /Open the saved trace/ }).waitFor();
    const summary = p.locator(".export-menu > summary");
    await summary.click();
    await p.getByRole("button", { name: /^Details for page one/ }).click();
    const sheet = p.locator(".about-sheet");
    check((await sheet.getByLabel("Victim or complainant (optional)").inputValue()) === "A. Person", "after saving to a case, the report's form has the case's name");
    await sheet.getByLabel("What happened (optional)").fill("Paid to a fake exchange");
    await p.keyboard.press("Escape");
    await summary.click();
    await p.getByRole("button", { name: /^Details for page one/ }).click();
    check((await sheet.getByLabel("What happened (optional)").inputValue()) === "Paid to a fake exchange", "details typed before the form was closed are back in it");
    await sheet.getByRole("button", { name: "Keep these details" }).click();
    await sheet.waitFor({ state: "detached" });
    await summary.click();
    const [d] = await Promise.all([p.waitForEvent("download"), p.getByRole("button", { name: /HTML|web page/i }).first().click()]);
    const html = await readFile(await d.path(), "utf8");
    check(["A. Person", "R-77", "Stolen savings", "Paid to a fake exchange"].every((x) => html.includes(x)), "a report made on the page the trace was saved from names the person and the case");
    // What the payment was worth (ADR-0164) is in the report, and the saved trace shows the same value again.
    const worth = (await p.locator(".story-worth").textContent()) ?? "";
    check(/worth (about|roughly) \$[\d,.]+/.test(worth), `the Story says what the payment was worth (${worth})`);
    check(html.includes("Worth when paid"), "the report says what the payment was worth");
    await p.getByRole("link", { name: /Open the saved trace/ }).click();
    await p.locator(".saved-record").waitFor();
    check((await p.locator(".story-worth").textContent()) === worth, "a saved trace shows the same worth when it is reopened");
    // Unsaved text goes with its case (PRIVACY.md).
    const drafts = () => p.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("chaintrail-draft:case:")).length);
    await p.goto(casePage);
    await p.getByRole("button", { name: "New finding" }).click();
    await editor.getByLabel("What happened, in your words").fill("Not saved yet");
    await p.waitForTimeout(200);
    check((await drafts()) > 0, "a finding being typed is kept on this computer");
    await p.getByRole("button", { name: "Delete case…" }).click();
    await p.getByRole("button", { name: "Delete for good" }).click();
    await p.waitForFunction(() => location.hash === "#/cases");
    check((await drafts()) === 0, "deleting the case deletes what was typed into it and not saved");
    await ctx.close();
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
console.log("\nCase checks passed.");
