import { describe, expect, it } from "vitest";
import type { TraceView, Verification } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { jsonExportText, leadsCsvWithProvenance, provenance } from "./export";
import { type BundleParts, bundleReadme } from "./bundle";
import { renderHtml } from "./html";
import { IMPORTED_BADGE, IMPORTED_CHECKED_BADGE, clearsImported, importedBundleText, importedMark, isImported, isImportedChecked } from "./imported";
import { toTrace } from "./model";
import type { Block } from "./report";
import { paperReport } from "./reportPaper";
import { shortReport } from "./reportShort";
import { traceWorkbook } from "./workbook";

const v = (over: Partial<Verification>): Verification =>
  ({ findings: [], gaps: [], checked: {}, verified_at: 0, ...over }) as unknown as Verification;

describe("imported traces", () => {
  it("is marked only when the entry says so", () => {
    expect(isImported({ imported: true })).toBe(true);
    expect(isImported({})).toBe(false);
    expect(isImported({ imported: false })).toBe(false);
  });

  it("after a pass, says the facts were checked here and the result is the file's", () => {
    expect(isImportedChecked({ imported_checked: true })).toBe(true);
    expect(isImportedChecked({ imported: true, imported_checked: true })).toBe(false);
    expect(isImportedChecked({})).toBe(false);
    expect(IMPORTED_CHECKED_BADGE).toContain("its facts were checked here; its result is the file's");
  });

  it("loses the mark only on a full pass", () => {
    expect(clearsImported(v({}))).toBe(true);
    expect(clearsImported(v({ gaps: ["tokens"] as never }))).toBe(false);
    expect(clearsImported(v({ findings: [{ severity: "unverified" }] as never }))).toBe(false);
    expect(clearsImported(v({ findings: [{ severity: "mismatch" }] as never }))).toBe(false);
  });
});

describe("the mark in every report (ADR-0088 part B)", () => {
  const t = toTrace(colonial as unknown as TraceView);
  const when = new Date(Date.UTC(2026, 11, 20));
  const text = (blocks: Block[]) => JSON.stringify(blocks);

  it("is the entry's", () => {
    expect(importedMark({ imported: true })).toBe("not_checked");
    expect(importedMark({ imported_checked: true })).toBe("checked");
    expect(importedMark({})).toBeUndefined();
  });

  it("is printed in the full and the short report, the HTML file and the Excel report sheet", () => {
    for (const [mark, words] of [
      ["not_checked", IMPORTED_BADGE],
      ["checked", IMPORTED_CHECKED_BADGE],
    ] as const) {
      const full = paperReport(t, { imported: mark }, when);
      expect(text(full.blocks)).toContain(words);
      expect(text(shortReport(t, { imported: mark }, when).blocks)).toContain(words);
      // The HTML file escapes the apostrophe.
      expect(renderHtml(full)).toContain(words.split("'")[0]);
      const { sheets } = traceWorkbook(t, { imported: mark }, provenance(t, null, when), when);
      expect(JSON.stringify(sheets[0]?.rows)).toContain(words);
    }
    // A trace made on this computer carries none.
    expect(text(paperReport(t, {}, when).blocks)).not.toContain("Imported from another case file");
  });

  it("is in the data files too: JSON, every row of the CSV, the bundle's README", () => {
    for (const [mark, words] of [
      ["not_checked", IMPORTED_BADGE],
      ["checked", IMPORTED_CHECKED_BADGE],
    ] as const) {
      expect(JSON.parse(jsonExportText(t, null, null, when, mark)).chaintrail_export.imported).toContain(words);
      const rows = leadsCsvWithProvenance(t, provenance(t, null, when, false, mark)).trim().split("\r\n").slice(1);
      expect(rows.length).toBeGreaterThan(0);
      for (const row of rows) expect(row).toContain(words);
      const parts = { app: "", subject: "", made: when, facts: null, traceRequests: null, check: null, imported: importedBundleText(mark) } as unknown as BundleParts;
      expect(bundleReadme(parts).replace(/\s+/g, " ")).toContain(words);
      expect(bundleReadme(parts).indexOf("Imported")).toBeLessThan(bundleReadme(parts).indexOf("What is in this bundle"));
    }
    expect(jsonExportText(t, null, null, when)).not.toContain("Imported from another case file");
    expect(leadsCsvWithProvenance(t, provenance(t, null, when, false))).not.toContain("Imported");
  });
});
