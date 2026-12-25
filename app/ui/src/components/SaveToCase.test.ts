import { expect, it } from "vitest";
import type { CaseFile, CaseSummary } from "../api/types";
import type { AccountTraceView } from "../api/types";
import forward from "../../fixtures/synthetic-eth_trace_forward.json";
import { toTrace } from "../lib/model";
import { NEW, alreadyIn, defaultCaseTitle, saveTraceInCase } from "./SaveToCase";

it("makes a new case once, even when adding the trace fails and Save is pressed again", async () => {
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

it("numbers the default name of a case where that day's name is taken", () => {
  expect(defaultCaseTitle(null, "2026-12-24")).toBe("Investigation 2026-12-24");
  expect(defaultCaseTitle([{ title: "Other" }], "2026-12-24")).toBe("Investigation 2026-12-24");
  const two = [{ title: "Investigation 2026-12-24" }, { title: "Investigation 2026-12-24 (2)" }];
  expect(defaultCaseTitle(two, "2026-12-24")).toBe("Investigation 2026-12-24 (3)");
});

it("knows a result that the case already holds, and a later run of the same trace as another", () => {
  const view = forward as unknown as AccountTraceView;
  const t = toTrace(view);
  const entry = { seed: t.seed, direction: t.direction, generated_at: view.generated_at };
  const file = (e: object) => ({ traces: [e] }) as unknown as CaseFile;
  expect(alreadyIn(file(entry), view)).toBe(true);
  expect(alreadyIn(file({ ...entry, generated_at: (view.generated_at ?? 0) + 60 }), view)).toBe(false);
  expect(alreadyIn(file({ ...entry, direction: "backward" }), view)).toBe(false);
});
