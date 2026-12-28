import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it, vi } from "vitest";
import several from "../../fixtures/synthetic-eth_trace_several.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import type { AccountTraceView } from "../api/types";
import { toTrace } from "../lib/model";
import { RECOVERY_SCAM } from "../lib/nextSteps";
import { StoryView } from "./StoryView";

// The stores are read as in the app: they give no separate answer for a render without a page.
vi.mock("react", async (original) => ({ ...(await original<typeof import("react")>()), useSyncExternalStore: (_: unknown, now: () => unknown) => now() }));

const story = (v: unknown) => renderToStaticMarkup(<StoryView trace={toTrace(v as AccountTraceView)} lead={null} onChooseLead={() => {}} report={(c) => <button className={c}>Report to hand over (PDF)</button>} />);
/** What is in sight before anything is opened. */
const inSight = (html: string) => html.replace(/<details(?:(?!<details)[^])*?<\/details>/g, " ").replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

describe("What to do now (ADR-0167)", () => {
  beforeAll(() => vi.stubGlobal("window", { location: { hash: "", search: "" }, matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }) }));
  it("has the words to copy and the whole address in sight where the money still is", () => {
    const v = structuredClone(several) as unknown as AccountTraceView;
    const held = v.report.leads.find((l) => l.kind.kind === "at_rest")!;
    v.report.leads = [held];
    const html = story(v);
    expect(html).toMatch(/Act quickly: it can move at any time/);
    const seen = inSight(html.slice(html.indexOf("What to do now")));
    expect(seen).toContain("Copy what to report");
    expect(seen).toContain(held.address!.value);
  });
  it("still says what to do where the trace found no end", () => {
    const v = structuredClone(hamas) as unknown as AccountTraceView;
    v.report.leads = [];
    v.report.seed = "ab".repeat(32);
    const html = story(v);
    expect(html).toContain("The trace found no end for these funds.");
    const seen = inSight(html.slice(html.indexOf("What to do now")));
    expect(seen).toMatch(/If the money was stolen, report the theft/);
    expect(seen).toContain("Report to hand over (PDF)");
    expect(seen).toContain(RECOVERY_SCAM.replace(/'/g, "&#x27;"));
  });
  it("says of a last step both how its name is known and that its amount is a share", () => {
    expect(story(hamas)).toMatch(/story-line-basis small"[^>]*>label, share</);
  });
});
