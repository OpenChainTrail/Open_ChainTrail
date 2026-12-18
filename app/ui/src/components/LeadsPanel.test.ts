import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { toTrace } from "../lib/model";
import { smallBranchKeys } from "./LeadsPanel";

describe("small branches (audit UI-11)", () => {
  const fixtures = import.meta.glob("../../fixtures/*trace*.json", { import: "default", eager: true }) as Record<string, TraceView | AccountTraceView>;
  it.each(Object.entries(fixtures))("%s: every listed small branch has its own key", (_, v) => {
    const t = toTrace(v);
    const keys = smallBranchKeys(t.smallBranches);
    expect(new Set(keys).size).toBe(keys.length);
  });
});
