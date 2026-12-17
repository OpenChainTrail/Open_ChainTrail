import { expect, it } from "vitest";
import type { CaseFile, CaseSummary } from "../api/types";
import { NEW, saveTraceInCase } from "./SaveToCase";

it("makes a new case once, even when adding the trace fails and Save is pressed again (audit UI-5)", async () => {
  const file = { id: "c1", title: "Case", created_at: 1, updated_at: 1, traces: [], annotations: [], findings: [] } as unknown as CaseFile;
  let creates = 0;
  let adds = 0;
  const calls = {
    create: async () => {
      creates++;
      return file;
    },
    add: async () => {
      adds++;
      if (adds === 1) throw new Error("disk full");
      return file;
    },
  };
  // The page's state, as the component keeps it.
  let choice = NEW;
  let cases: CaseSummary[] = [];
  const created = (c: CaseSummary) => {
    cases = [c, ...cases];
    choice = c.id;
  };
  await expect(saveTraceInCase(choice, "Case", cases, calls, created)).rejects.toThrow("disk full");
  const r = await saveTraceInCase(choice, "Case", cases, calls, created);
  expect(creates).toBe(1);
  expect(r.id).toBe("c1");
  expect(r.title).toBe("Case");
});
