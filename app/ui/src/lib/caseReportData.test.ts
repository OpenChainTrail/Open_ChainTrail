import { describe, expect, it } from "vitest";
import type { ActivityView } from "../api/types";
import { latestVerification } from "./caseChecks";
import { LOG_TEXT_MAX, checksByTrace, reportFileName, reportLogText } from "./caseReportData";
import { ALL_SECTIONS, REPORT_SECTIONS, type ReportSection } from "./reportSections";

describe("a saved case report's name and log entry (ADR-0036 stage 5)", () => {
  it("names the file from the case's title and id, with nothing a file system refuses", () => {
    expect(reportFileName(["OpenChainTrail-case", "Exchange hack: 2026/03 <draft>", "2026-12-10-a00113"], "pdf")).toBe(
      "OpenChainTrail-case-Exchange-hack-2026-03-draft-2026-12-10-a00113.pdf",
    );
    // No separator survives, so a title cannot name a folder.
    expect(reportFileName(["OpenChainTrail-case", "../..\\etc", "x"], "html")).toBe("OpenChainTrail-case-..-..-etc-x.html");
    const long = reportFileName(["OpenChainTrail-case", "a".repeat(400), "id"], "html");
    expect(long.length).toBeLessThanOrEqual(125);
    expect(long.endsWith(".html")).toBe(true);
  });

  it("says the format, and names the parts left out", () => {
    expect(reportLogText("PDF")).toBe("Case report saved (PDF)");
    expect(reportLogText("HTML", ALL_SECTIONS)).toBe("Case report saved (HTML)");
    const picked = new Set(ALL_SECTIONS);
    picked.delete("method");
    picked.delete("packs");
    expect(reportLogText("HTML", picked)).toBe("Case report saved (HTML; left out: Method, Label pack digests)");
  });

  it("fits the log's limit whatever is left out, and still says how many parts were", () => {
    const ids = REPORT_SECTIONS.map((s) => s.id);
    for (let mask = 0; mask < 1 << ids.length; mask++) {
      const picked = new Set<ReportSection>(ids.filter((_, i) => mask & (1 << i)));
      for (const format of ["PDF", "HTML"] as const) {
        const text = reportLogText(format, picked);
        expect(text.length).toBeLessThanOrEqual(LOG_TEXT_MAX);
        const left = ids.length - picked.size;
        if (left > 0) expect(text.includes("left out")).toBe(true);
        else expect(text).toBe(`Case report saved (${format})`);
      }
    }
    expect(reportLogText("PDF", new Set())).toBe("Case report saved (PDF; 12 of the 12 parts that can be left out were left out)");
  });
});

describe("each saved trace's latest recorded check, from one pass over the log", () => {
  const entry = (subject: string, at: number, data: unknown, kind: ActivityView["kind"] = "facts_verified"): ActivityView => ({
    at,
    kind,
    subject,
    text: "Facts checked",
    restorable: false,
    previous: null,
    data: data as ActivityView["data"],
  });
  it("finds what asking trace by trace finds, with several checks per trace and damaged data", () => {
    const pass = (at: number) => ({ passed: true, wrong: 0, unverified: 0, gaps: 0, verified_at: at });
    const entries = [
      entry("trace:t1", 300, pass(300)),
      entry("trace:t2", 250, { passed: "yes" }), // unclear
      entry("trace:t1", 200, { passed: false, wrong: 2, unverified: 0, gaps: 0, verified_at: 200 }),
      entry("trace:t2", 100, pass(100)),
      entry("trace:t3", 90, pass(400)), // newer by its own clock, older in the log
      entry("trace:t3", 95, pass(95)),
      entry("case", 80, pass(80)),
    ];
    const ids = ["t1", "t2", "t3", "t4"];
    const got = checksByTrace(ids, entries);
    for (const id of ids) expect(got.get(id)).toEqual(latestVerification(entries.filter((e) => e.subject === `trace:${id}`)));
    expect(got.get("t1")?.outcome).toBe("passed");
    expect(got.get("t2")?.outcome).toBe("unclear");
    expect(got.get("t3")?.at).toBe(400);
    expect(got.get("t4")).toBeNull();
  });
});
