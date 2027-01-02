import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import sdny from "../../fixtures/tron_trace_sdny.json";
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
});
