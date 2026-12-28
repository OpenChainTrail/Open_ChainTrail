import { describe, expect, it } from "vitest";
import type { AnyTrace } from "./graph";
import { toTrace } from "./model";
import { routeInferred, routeSteps } from "./reportParts";
import { mainRouteLead } from "./reportSections";
import { SHORT_FITS, shortReport } from "./reportShort";

const traces = Object.entries(import.meta.glob("../../fixtures/*_trace_*.json", { import: "default", eager: true }) as Record<string, AnyTrace>);
const WORDS = /inferred, not an on-chain fact/;

describe("a guess on the way in the short report", () => {
  it("is drawn or said in every fit, never left out unsaid", () => {
    let said = 0;
    for (const [name, view] of traces) {
      const t = toTrace(view);
      const lead = mainRouteLead(t);
      if (lead === null || !routeInferred(t, lead)) continue;
      const whole = routeSteps(t, lead, Number.MAX_SAFE_INTEGER, true)!;
      const all = whole.steps.filter((s) => s.link && /change/i.test(s.link.what)).length;
      expect(all, name).toBeGreaterThan(0);
      for (const fit of SHORT_FITS) {
        const blocks = shortReport(t, {}, new Date(0), fit).blocks;
        const route = blocks.find((b) => b.kind === "route");
        const drawn = route?.kind === "route" ? route.steps.filter((s) => s.link && /change/i.test(s.link.what)).length : 0;
        const words = WORDS.test(JSON.stringify(route ?? blocks));
        expect(words, `${name} ${JSON.stringify(fit)}`).toBe(drawn < all);
        if (words) said++;
      }
    }
    expect(said).toBeGreaterThan(0);
  });
});
