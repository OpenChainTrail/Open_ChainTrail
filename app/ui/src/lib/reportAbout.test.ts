import { describe, expect, it } from "vitest";
import type { CaseAbout, CaseFile, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { fontFiles } from "./fonts";
import { renderHtml } from "./html";
import { renderPdfCounted } from "./pdf";
import { type Block, caseReport, traceReport } from "./report";
import { ABOUT_GUIDE, EMPTY_ABOUT, aboutBlocks, aboutEmpty, sameAbout, sessionAbout, setSessionAbout } from "./reportAbout";
import { SHORT_FITS, SHORT_PAGES, shortReport } from "./reportShort";
import { summarySheet } from "./workbook";

const when = new Date(Date.UTC(2026, 0, 1));
const view = colonial as unknown as TraceView;
const about: CaseAbout = {
  name: "A. Person",
  reference: "CR-2026-0042",
  own_address: "bc1qexampleownaddress",
  what_happened: "I sent the coins to a site that said it was an exchange. It stopped answering.",
};

function file(a?: CaseAbout): CaseFile {
  return {
    format: "chaintrail-case",
    version: a ? 3 : 2,
    id: "2026-12-19-abc123",
    title: "Case",
    notes: "",
    created_at: 0,
    updated_at: 0,
    next_trace: 1,
    traces: [],
    annotations: [],
    next_finding: 1,
    findings: [],
    next_bookmark: 1,
    bookmarks: [],
    ...(a ? { about: a } : {}),
  };
}

const headingAt = (blocks: Block[]) => blocks.findIndex((b) => b.kind === "heading" && b.text === "About this report");

describe("details for a report's first page (review 5, m7; ADR-0068)", () => {
  it("are said as the person's own words, only the fields given", () => {
    expect(aboutBlocks(null)).toEqual([]);
    expect(aboutBlocks({ ...EMPTY_ABOUT, name: "  " })).toEqual([]);
    const blocks = aboutBlocks({ ...about, reference: "" });
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "About this report" });
    expect(blocks[1]).toEqual({
      kind: "fields",
      rows: [
        { label: "Victim or complainant", value: "A. Person" },
        { label: "Own address the funds left from", value: "bc1qexampleownaddress", mono: true },
      ],
    });
    expect(blocks[2]).toMatchObject({ kind: "note", text: about.what_happened });
    expect(blocks.at(-1)).toEqual({ kind: "text", style: "small", text: ABOUT_GUIDE });
    expect(ABOUT_GUIDE).toContain("did not check");
  });

  it("come right after the cover of the full, short and case reports, and nowhere without them", () => {
    for (const blocks of [traceReport(view, { about }, when).blocks, shortReport(view, { about }, when).blocks]) {
      expect(blocks[0]!.kind).toBe("cover");
      expect(headingAt(blocks)).toBe(1);
    }
    const c = caseReport(file(about), [], when).blocks;
    expect(c[0]!.kind).toBe("cover");
    expect(headingAt(c)).toBe(1);
    expect(headingAt(traceReport(view, {}, when).blocks)).toBe(-1);
    expect(headingAt(shortReport(view, {}, when).blocks)).toBe(-1);
    expect(headingAt(caseReport(file(), [], when).blocks)).toBe(-1);
  });

  it("are printed by every writer: PDF, HTML and Excel", async () => {
    const doc = traceReport(view, { about }, when);
    expect(renderHtml(doc)).toContain("CR-2026-0042");
    // The Excel report sheet keeps only the answer and key figures (ADR-0067), and these details.
    const sheet = JSON.stringify(summarySheet(doc).rows);
    expect(sheet).toContain("bc1qexampleownaddress");
    expect(sheet).toContain(about.what_happened);
    const pdf = await renderPdfCounted(doc, fontFiles());
    expect(pdf.pages).toBeGreaterThan(0);
  }, 60_000);

  it("leave the short report on two pages", async () => {
    let pages = Infinity;
    for (const fit of SHORT_FITS) {
      pages = (await renderPdfCounted(shortReport(view, { about }, when, fit), fontFiles())).pages;
      if (pages <= SHORT_PAGES) break;
    }
    expect(pages).toBeLessThanOrEqual(SHORT_PAGES);
  }, 60_000);

  it("outside a case are kept in this window only, trimmed", () => {
    expect(aboutEmpty(sessionAbout())).toBe(true);
    setSessionAbout({ ...about, name: "  A. Person  " });
    expect(sessionAbout().name).toBe("A. Person");
    expect(sameAbout(sessionAbout(), about)).toBe(true);
    expect(sameAbout(undefined, EMPTY_ABOUT)).toBe(true);
    setSessionAbout(EMPTY_ABOUT);
  });
});
