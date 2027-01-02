import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import sdny from "../../fixtures/tron_trace_sdny.json";
import payout from "../../fixtures/btc_trace_payout_chain.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { toTrace } from "./model";
import { routePicture } from "./routePicture";
import { placeRows } from "./shortAnswer";
import { storyAnswer, storyRoute } from "./story";

describe("the picture of the route", () => {
  it("says the label of the address paid, and that it is unsure", () => {
    const t = toTrace(sdny as unknown as AccountTraceView);
    const answer = storyAnswer(t);
    const paid = routePicture(t, storyRoute(t, answer.outcomes[0]!.leads[0]!)!, placeRows(t, answer))!.stops.at(-1)!;
    expect(paid.name).toBe("The payment");
    expect(paid.at).toBe("Defendant property (low) · TVmYFo…qm2d");
  });

  it("says it on a forward trace too, where the payment stands first", () => {
    const t = toTrace(colonial as unknown as TraceView);
    const answer = storyAnswer(t);
    const paid = routePicture(t, storyRoute(t, answer.outcomes[0]!.leads[0]!)!, placeRows(t, answer))!.stops[0]!;
    expect(paid.name).toBe("The payment");
    expect(paid.at).toMatch(/^DarkSide \(low\) · /);
  });

  it("names no place past what may be a service's payout chain as one this money went to", () => {
    const t = toTrace(payout as unknown as TraceView);
    const answer = storyAnswer(t);
    const beyond = t.leads.filter((l) => l.pastChain).map((l) => l.title);
    expect(beyond.length).toBeGreaterThan(0);
    const shown = t.leads.findIndex((l) => !l.pastChain);
    const p = routePicture(t, storyRoute(t, shown)!, placeRows(t, answer))!;
    const ends = p.parts.map((x) => x.stops.at(-1)!);
    expect(ends.some((s) => s.name === "Possibly a service's payments to other people" && s.glyph === undefined)).toBe(true);
    expect(ends.every((s) => !beyond.includes(s.name ?? ""))).toBe(true);
    // Nor where that part is the one chosen: the way as far as the address the chain may begin at, then the same words.
    const row = placeRows(t, answer).find((r) => t.leads[r.leads[0]!]!.pastChain)!;
    for (const i of row.leads) {
      const way = routePicture(t, storyRoute(t, i)!, placeRows(t, answer))!;
      expect(way.stops.at(-1)!.name).toBe("Possibly a service's payments to other people");
      expect(way.stops.some((s) => beyond.includes(s.name ?? ""))).toBe(false);
      expect(way.legs).toHaveLength(way.stops.length - 1);
    }
  });
});
