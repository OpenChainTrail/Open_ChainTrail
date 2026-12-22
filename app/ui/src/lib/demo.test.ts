import { afterEach, describe, expect, it, vi } from "vitest";
import type { AccountTraceView, TraceView, Verification } from "../api/types";
import hamas from "../../fixtures/tron_trace_hamas.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { verificationRecord } from "./caseChecks";
import { reportFileName } from "./caseReportData";
import { DEMO_TEXT, DEMO_TITLE } from "./demo";
import { renderHtml } from "./html";
import { graphInline } from "./pdf";
import { shortPdf } from "./pdfExport";
import { factsFigure, finishReport, traceReport } from "./report";
import { shortReport } from "./reportShort";
import { verdict } from "./verification";
import { summarySheet } from "./workbook";

const when = new Date(Date.UTC(2026, 0, 1));
const btc = colonial as unknown as TraceView;
const tron = hamas as unknown as AccountTraceView;
const zero = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
const nothing: Verification = { chain: "bitcoin", sources: [], verified_at: 1, trace_tip: null, transactions: zero, spends: zero, addresses: zero, histories: zero, findings: [], gaps: ["nothing was checked"] };

afterEach(() => vi.unstubAllGlobals());

describe("the other files saved in the demo", () => {
  it("carry the mark in their names (CSV, JSON, PNG, ZIP) and the bundle's README says it first", async () => {
    const { baseName } = await import("./export");
    const { bundleReadme } = await import("./bundle");
    const { toTrace } = await import("./model");
    const t = toTrace(btc);
    expect(baseName(t, false)).toMatch(/^chaintrail-forward-/);
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    expect(baseName(t)).toMatch(/^DEMO-chaintrail-forward-/);
    const parts = { app: "ChainTrail", subject: "x", made: when, pdf: new Uint8Array(), html: "", json: "{}", leads: "", facts: null, traceRequests: null, check: null };
    const readme = bundleReadme({ ...parts, demo: true } as never);
    expect(readme.split("\n")[3]).toMatch(/^DEMO, not a real trace\. This bundle was made in ChainTrail's demo/);
    expect(bundleReadme(parts as never)).not.toContain("DEMO");
  });
});

describe("a report made in the demo", () => {
  it("says so on its cover, on every page and in its file name, whatever it is saved as", () => {
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    for (const doc of [traceReport(btc, {}, when), shortReport(tron, {}, when)]) {
      expect(doc.title.startsWith(DEMO_TITLE)).toBe(true);
      expect(doc.footer).toContain(DEMO_TITLE);
      expect(doc.blocks[0]).toMatchObject({ kind: "cover", title: doc.title });
      expect(doc.blocks[1]).toMatchObject({ kind: "callout", text: DEMO_TEXT });
      expect(renderHtml(doc)).toContain("not a real trace");
      const sheet = JSON.stringify(summarySheet(doc).rows);
      expect(sheet).toContain(DEMO_TITLE);
      expect(sheet).toContain("Do not hand it over");
    }
    expect(reportFileName(["chaintrail-report", "x"], "pdf")).toBe("DEMO-chaintrail-report-x.pdf");
  });

  it("a real report carries no such mark", () => {
    expect(JSON.stringify(traceReport(btc, {}, when))).not.toContain("DEMO");
    expect(reportFileName(["chaintrail-report", "x"], "pdf")).toBe("chaintrail-report-x.pdf");
    expect(finishReport("T", when, null, [], false).title).toBe("T");
  });
});

describe("a check that could check nothing", () => {
  it("is said as not checked, never as partly checked with nothing wrong", () => {
    expect(verdict(nothing).kind).toBe("nothing");
    expect(verdict({ ...nothing, gaps: [], findings: [{ severity: "unverified", subject: "a", detail: "no answer" }] } as Verification).kind).toBe("nothing");
    expect(verdict({ ...nothing, transactions: { ...zero, checked: 1, agreed: 1 } }).kind).toBe("incomplete");
    expect(factsFigure({ verification: nothing }).value).toBe("Not checked");
    const entry = (confirmed?: number) =>
      verificationRecord({ at: 5, kind: "facts_verified", subject: "trace:t1", text: "", data: { passed: false, confirmed, wrong: 0, unverified: 2, gaps: 0, verified_at: 5 } } as never);
    const r = entry(0)!;
    expect(r.outcome).toBe("nothing");
    expect(factsFigure({ recorded: r }).value).toBe("Not checked");
    // An entry written before the count was kept is read as it was.
    expect(entry()!.outcome).toBe("incomplete");
  });
});

describe("the short report's two pages", () => {
  it("say who to ask before the route, and take the graph only where it can be read", async () => {
    const heads = shortReport(tron, {}, when).blocks.flatMap((b) => (b.kind === "heading" ? [b.text] : []));
    expect(heads.indexOf("Who to ask for records")).toBeLessThan(heads.indexOf("The main route"));
    expect(heads.indexOf("Who to ask for records")).toBeGreaterThan(0);
    expect(shortReport(btc, {}, when, undefined, "last").blocks.filter((b) => b.kind === "graph")).toHaveLength(1);
    expect(shortReport(btc, {}, when).blocks.filter((b) => b.kind === "graph")).toHaveLength(0);
    expect(graphInline({ width: 400, height: 200 } as never)).toBe(true);
    expect(graphInline({ width: 4000, height: 200 } as never)).toBe(false);
    for (const v of [btc, tron]) expect((await shortPdf(v, {}, when)).pages).toBeLessThanOrEqual(2);
  }, 60_000);
});
