import { describe, expect, it } from "vitest";
import plain from "../../fixtures/btc_trace_payout_chain.json";
import type { TraceView } from "../api/types";
import { LATE_DAYS, lateCell, lateSentence, seedTime, yearsLate } from "./late";
import { fromBtc } from "./model";
import { requestBlocks } from "./reportParts";
import { shortRequestBlocks } from "./reportShort";
import { storyAnswer } from "./story";

const DAY = 86_400;
const t = fromBtc(plain as unknown as TraceView);
const start = seedTime(t)!;
/** The trace with every end reached so many days after the payment. */
const after = (days: number) => {
  const time = start + days * DAY;
  return { ...t, leads: t.leads.map((l) => ({ ...l, first_time: time })), graph: { ...t.graph, edges: t.graph.edges.map((e) => ({ ...e, time })) } };
};

describe("an end reached years after the traced payment", () => {
  it("is late from a year on, never before, backward or where the time is not known", () => {
    expect(yearsLate(after(LATE_DAYS - 1), 0)).toBeNull();
    expect(yearsLate(after(LATE_DAYS), 0)).toBe(1);
    expect(yearsLate(after(1500), 0)).toBe(4);
    expect(yearsLate({ ...after(1500), direction: "backward" }, 0)).toBeNull();
    expect(yearsLate({ ...t, leads: t.leads.map((l) => ({ ...l, first_time: null })), graph: { ...t.graph, edges: [] } }, 0)).toBeNull();
  });

  it("is said so in the answer and beside the service in both reports", () => {
    const late = after(1500);
    expect(lateCell(late, 0)).toMatch(/^Reached 4 years after the payment traced/);
    const service = storyAnswer(late).outcomes.find((o) => o.group === "exchange" || o.group === "service")!;
    expect(service.text).toMatch(/The coins got there 4 years after the payment traced, so they may have changed hands on the way\.$/);
    expect(JSON.stringify(requestBlocks(late))).toContain("Reached 4 years after");
    expect(JSON.stringify(shortRequestBlocks(late, 3))).toContain("Reached 4 years after");
    expect(JSON.stringify(shortRequestBlocks(late, 0))).toContain("Reached 4 years after");
    expect(JSON.stringify([storyAnswer(t).outcomes.map((o) => o.text), requestBlocks(t), shortRequestBlocks(t, 3)])).not.toContain("changed hands");
  });

  it("counts from when the money got there, not from the later sweep that showed whose address it is", () => {
    const swept = { ...t, leads: t.leads.map((l) => ({ ...l, first_time: start + 1500 * DAY })) };
    expect(yearsLate(swept, 0)).toBeNull();
  });

  it("speaks of a group only where all of it is late", () => {
    // Without a route each end keeps its own time.
    const some = { ...t, graph: { ...t.graph, edges: [] }, leads: t.leads.map((l, i) => ({ ...l, first_time: start + (i === 0 ? 400 : i === 1 ? 800 : 5) * DAY })) };
    expect(lateSentence(some, [0, 1])).toContain("1 year or more after");
    expect(lateSentence(some, [0, 1, 2])).toBeNull();
    expect(lateSentence(some, [])).toBeNull();
  });
});
