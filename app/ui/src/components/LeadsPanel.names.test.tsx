import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { CONFIDENCE_NAMES, categoryName, leadKindName } from "../lib/meaning";
import { allocationTag, isAllocated, toTrace } from "../lib/model";
import { basisWord } from "../lib/spoken";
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

// Review 5 (m5): a row with an aria-label of its own is read differently from its words, which
// fails people using voice control (they say what they see). A lead's row is named by its words,
// and those words carry its marks, so a label or an inference is never read out as a fact
// (audit A11Y-1).
describe("a lead's row is named by its own words (review 5, m5; audit A11Y-1)", () => {
  it.each(Object.entries(fixtures))("%s", (_, v) => {
    const t = toTrace(v);
    const html = renderToStaticMarkup(<LeadsPanel trace={t} selectedLead={null} onSelectLead={() => {}} />);
    const rows = html.split(/(?=<li class="lead" role="option")/).slice(1);
    // The branches not followed are listed once opened: the rows drawn are the leads reached
    // (several at one address share a row).
    expect(rows.length > 0).toBe(t.leads.some((l) => l.kind.kind !== "unexplored"));
    for (const row of rows) {
      const open = row.slice(0, row.indexOf(">"));
      expect(open).not.toContain("aria-label");
      const index = Number(/data-lead="(\d+)"/.exec(open)?.[1]);
      const lead = t.leads[index]!;
      const said = text(row.slice(0, row.indexOf("</li>")));
      expect(said).toContain(lead.title);
      expect(said).toContain(leadKindName(lead.kind, t.chain));
      expect(said).toContain(`${CONFIDENCE_NAMES[lead.confidence]} confidence`);
      expect(said).toContain(basisWord(lead.claim));
      if (lead.category) expect(said).toContain(categoryName(lead.category));
      if (isAllocated(t, lead)) expect(said).toContain(allocationTag(t));
      expect(said).toMatch(/%/);
    }
  });
});
