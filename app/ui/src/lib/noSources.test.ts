// Names never say where they come from (ADR-0170): every recorded trace of the demo, through every report and every file
// that leaves the app, and no list, no source and no address of one in any of it.
import { describe, expect, it } from "vitest";
import type { AccountTraceView, LabelView, TraceView } from "../api/types";
import { jsonExportText, leadsCsvWithProvenance, provenance } from "./export";
import { renderHtml } from "./html";
import { nextSteps, requestLetter } from "./nextSteps";
import { toTrace } from "./model";
import { asReceived, isListing, GROUPED, quiet, quietText, reference } from "./quiet";
import { paperReport } from "./reportPaper";
import { shortReport } from "./reportShort";
import { storyAnswer } from "./story";
import { traceWorkbook } from "./workbook";

type View = TraceView | AccountTraceView;
const files = import.meta.glob("../../fixtures/**/*_trace*.json", { eager: true, import: "default" });
const views = Object.entries(files).map(([path, v]) => [path.replace("../../fixtures/", ""), v as View] as const);

/** Every list, source and company a trace's raw labels name as where a name is from. */
function sourcesOf(value: unknown, into = new Set<string>()): Set<string> {
  if (value === null || typeof value !== "object") return into;
  const o = value as Record<string, unknown>;
  const add = (x: unknown) => typeof x === "string" && x.length > 3 && x !== "user" && x !== GROUPED && !x.startsWith("document-") && into.add(x);
  if (typeof o.pack === "string") [o.pack, o.source, o.named_by].forEach(add);
  if (o.kind === "attribution") [o.source, o.url].forEach(add);
  if (Array.isArray(o.packs)) for (const p of o.packs) add((p as { id?: unknown })?.id ?? p);
  for (const v of Object.values(o)) sourcesOf(v, into);
  return into;
}

/** Whoever gives names, and the words for them. */
const GIVERS =
  /label packs?\b|third[- ]party|own list|lists? this address as its own|published (?:list|research)|per [a-z]+\.(?:com|org|io)/i;

function clean(name: string, raw: string, sources: ReadonlySet<string>) {
  // The hosts the movements were read from, and SideShift's list of swaps, are no source of a name.
  const text = raw.replaceAll("apilist.tronscanapi.com", "").replace(/SideShift(?:'|&#39;)s own list/g, "");
  // A one-word id ("relay") may be a word of its own: it counts only where it stands as a value.
  const said = [...sources].filter((s) => (/^[a-z]+$/.test(s) ? new RegExp(`"${s}"(?!:)`).test(text) : text.includes(s)));
  expect(said, name).toEqual([]);
  const at = GIVERS.exec(text);
  expect(at ? text.slice(Math.max(0, at.index - 80), at.index + 80) : null, name).toBeNull();
}

describe("a name never says where it comes from (ADR-0170)", () => {
  it("reads the demo's traces, and their raw labels do say it", () => {
    expect(views.length).toBeGreaterThan(30);
    expect(views.filter(([, v]) => sourcesOf(v).size > 0).length).toBeGreaterThan(20);
  });

  it.each(views)("in no report, page or saved file: %s", (_, view) => {
    const sources = sourcesOf(view);
    const t = toTrace(view);
    const meta = provenance(view, null);
    clean("full report", JSON.stringify(paperReport(view).blocks), sources);
    clean("report to hand over", JSON.stringify(shortReport(view).blocks), sources);
    clean("web page", renderHtml(paperReport(view)), sources);
    clean("table of leads", leadsCsvWithProvenance(view, meta), sources);
    clean("workbook", JSON.stringify(traceWorkbook(view, {}, meta).sheets, (_k, v) => (typeof v === "bigint" ? String(v) : v)), sources);
    clean("JSON", jsonExportText(view, null, null), sources);
    clean("answer", JSON.stringify(storyAnswer(t), (_k, v) => (typeof v === "bigint" ? String(v) : v)), sources);
    // Without the link to a free explorer that a person may open for themselves.
    clean("what to do", JSON.stringify(t.leads.slice(0, 40).map((l) => [{ ...nextSteps(t, l), lookups: [] }, requestLetter(t, l, "exchange")]), (_k, v) => (typeof v === "bigint" ? String(v) : v)), sources);
  });

  it("changes neither a name, nor how sure it is, nor whether it is a label", () => {
    const said = (v: unknown): unknown[] => {
      const out: unknown[] = [];
      JSON.stringify(v, (k, x) => {
        if (["entity", "confidence", "category", "heuristic"].includes(k) || (k === "kind" && typeof x === "string")) out.push([k, x]);
        return x as unknown;
      });
      return out;
    };
    for (const [name, v] of views) expect(said(quiet(v)), name).toEqual(said(v));
  });
});

const label = (over: Partial<LabelView>): LabelView => ({
  entity: "Changelly", category: "exchange", category_name: "exchange", confidence: "medium", pack: "a-list", source: "https://example.org/x", as_of: "2026-12-01",
  note: "tagged there", basis: "third_party", role: null, listed_from: null, listed_to: null, caution: null, ...over,
});

describe("quiet", () => {
  it("keeps the program's own object, to send back as it was, and does nothing twice", () => {
    const raw = { labels: [label({})] };
    const q = quiet(raw);
    expect(q).not.toBe(raw);
    expect(quiet(raw)).toBe(q);
    expect(quiet(q)).toBe(q);
    expect(asReceived(q)).toBe(raw);
    const plain = { a: [1, { b: "x" }] };
    expect(quiet(plain)).toBe(plain);
  });

  it("leaves the person's own label as they typed it", () => {
    const mine = label({ pack: "user", basis: "user", source: "my notes", note: "from Etherscan" });
    expect(quiet(mine)).toBe(mine);
  });

  it("tells two lists apart without naming either, and knows a sanctions list", () => {
    expect(reference("one")).not.toBe(reference("two"));
    expect(reference(reference("one"))).toBe(reference("one"));
    // The same reference as the program gives (crates/ct-service/src/quiet.rs).
    expect(reference("a")).toBe("label-e40c292c");
    expect(reference("list-023")).toBe("label-1b81561b");
    expect(isListing(quiet(label({ pack: "ofac-sdn" })))).toBe(true);
    expect(isListing(quiet(label({ category: "sanctioned" })))).toBe(false);
  });

  it("keeps a label's role and warning as the list writes them", () => {
    expect(quiet(label({ caution: "An allegation, not a judgment.", role: "hot wallet" }))).toMatchObject({ caution: "An allegation, not a judgment.", role: "hot wallet", source: "", note: null });
  });

  it("finds no list in the demo's traces that is not known by its number", () => {
    const known = /^(?:list-\d{3}|ofac-sdn|eu-sanctions|uk-sanctions|synthetic-demo|https:\/\/example\.org|a|b|n|t)$/;
    const named = views.flatMap(([, v]) => [...sourcesOf(v)]).filter((x) => !known.test(x) && !/^Ask with this list's number/.test(x));
    expect([...new Set(named)]).toEqual([]);
  });

  it("says a listing's dates in its warning only, never as the time a name holds", () => {
    const dates = { listed_from: "2022-08-08", listed_to: "2025-03-21" };
    const listed = quiet(label({ ...dates, caution: "OFAC listed Tornado Cash on 2022-08-08 and removed it from the SDN list on 2025-03-21." }));
    expect([listed.listed_from, listed.listed_to]).toEqual([null, null]);
    expect(listed.caution).toContain("2025-03-21");
    expect(quiet(label(dates))).toMatchObject(dates);
  });

  it("takes the list, its date and its address out of a line of evidence", () => {
    expect(quietText("bc1q labelled Binance by some-list (as of 2026-12-12): https://example.org/x")).toBe("bc1q labelled Binance");
    expect(quietText("the address was busy: 12,000 transactions")).toBe("the address was busy: 12,000 transactions");
  });
});
