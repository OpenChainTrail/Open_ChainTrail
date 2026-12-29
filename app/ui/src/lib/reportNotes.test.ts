import { describe, expect, it } from "vitest";
import type { Annotation } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import { reportNotesCount, notesFor } from "./reportNotes";
import { toTrace } from "./model";
import type { TraceView } from "../api/types";

describe("report notes", () => {
  it("counts only the case, trace and matching-point notes the report prints", () => {
    const t = toTrace(forward as unknown as TraceView);
    const lead = t.leads.find((l) => l.address)!;
    const annotations: Annotation[] = [
      { chain: "bitcoin", target: "address", item: lead.address!, note: "At this trace", updated_at: 1 },
      { chain: "bitcoin", target: "address", item: "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", note: "Not in this trace", updated_at: 2 },
      { chain: "ethereum", target: "address", item: lead.address!, note: "Other chain", updated_at: 3 },
    ];

    expect(notesFor(t, annotations).map((a) => a.note)).toEqual(["At this trace"]);
    expect(reportNotesCount(t, {
      caseTitle: "Case A",
      caseNotes: "Case note",
      traceNote: "Trace note",
      annotations,
    })).toBe(3);
    // The case's notes belong to a trace in a case; nothing written, nothing counted.
    expect(reportNotesCount(t, { caseNotes: "Case note", traceNote: "  " })).toBe(0);
  });
});
