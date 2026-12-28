import { leadCategory } from "../lib/leadNames";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { formatUtc } from "../lib/format";
import { CONFIDENCE_NAMES } from "../lib/meaning";
import { isAllocated, leadName, saysConfidence, toTrace } from "../lib/model";
import { barCount, kindWords, shareTag } from "../lib/panelWords";
import { basisWord } from "../lib/spoken";
import { leadPayment } from "../lib/routeTable";
import { storyAnswer } from "../lib/story";
import { LeadsPanel } from "./LeadsPanel";

const fixtures = import.meta.glob("../../fixtures/*trace*.json", { import: "default", eager: true }) as Record<string, TraceView | AccountTraceView>;

/** The text of an HTML fragment as read out (tags dropped, entities decoded, spaces joined). */
const text = (html: string) =>
  html
    .replace(/<[^>]+>/g, " ")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, " ")
    .trim();

// A row with an aria-label of its own is read differently from its words, which
// fails people using voice control (they say what they see). A lead's row is named by its words,
// and those words carry its marks, so a label or an inference is never read out as a fact.
describe("a lead's row is named by its own words", () => {
  it.each(Object.entries(fixtures))("%s", (_, v) => {
    const t = toTrace(v);
    const html = renderToStaticMarkup(<LeadsPanel trace={t} selectedLead={null} onSelectLead={() => {}} />);
    const rows = html.split(/(?=<li class="lead" role="option")/).slice(1);
    // The branches not followed are listed once opened: the rows drawn are the leads reached
    // (several at one address share a row), a stop at a labelled address among them.
    expect(rows.length > 0).toBe(t.leads.some((l) => l.kind.kind !== "unexplored" || l.stopLabel));
    for (const row of rows) {
      const open = row.slice(0, row.indexOf(">"));
      expect(open).not.toContain("aria-label");
      const index = Number(/data-lead="(\d+)"/.exec(open)?.[1]);
      const lead = t.leads[index]!;
      const said = text(row.slice(0, row.indexOf("</li>")));
      expect(said).toContain(leadName(lead, false));
      expect(said).toContain(kindWords(t, lead, false));
      if (saysConfidence(lead)) {
        expect(said).toContain(`${CONFIDENCE_NAMES[lead.confidence]} confidence`);
        expect(said).toContain(basisWord(lead.claim));
      }
      if (lead.category) expect(said).toContain(leadCategory(lead));
      if (isAllocated(t, lead)) expect(said).toContain(shareTag(t, false));
      expect(said).toMatch(/%/);
      // The time of the payment into it, as the reports say, never of a later sweep.
      const { time } = leadPayment(t, index);
      if (time !== null) expect(said).toContain(formatUtc(time).slice(0, 10));
    }
  });
});

// One taxonomy on the screen: the panel's summary groups are the Story's bars, in its words,
// with its shares; a second set of names for the same ends read as a second answer.
describe("the results panel's summary groups are the Story's bars", () => {
  it.each(Object.entries(fixtures))("%s", (_, v) => {
    const t = toTrace(v);
    const said = text(renderToStaticMarkup(<LeadsPanel trace={t} selectedLead={null} onSelectLead={() => {}} />));
    const a = storyAnswer(t);
    for (const o of a.outcomes) expect(said).toContain(`${o.label} · ${barCount(t, o.leads, false)}`);
    // Never "No end reached" beside a stop at a labelled address the Story names.
    if (a.outcomes.some((o) => o.named)) expect(said).not.toContain("No end reached");
  });
});
