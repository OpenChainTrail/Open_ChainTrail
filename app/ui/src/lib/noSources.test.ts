// Names never say where they come from (ADR-0170): every recorded trace of the demo, through every report and every file
// that leaves the app, and no list, no source and no address of one in any of it.
import { describe, expect, it } from "vitest";
import type { AccountTraceView, LabelView, TraceView } from "../api/types";
import { jsonExportText, leadsCsvWithProvenance, provenance } from "./export";
import { renderHtml } from "./html";
import { nextSteps, requestLetter } from "./nextSteps";
import { toTrace } from "./model";
import { asReceived, isListing, quiet, quietCaution, quietText, reference } from "./quiet";
import { traceReport } from "./report";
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
  const add = (x: unknown) => typeof x === "string" && x.length > 3 && x !== "user" && into.add(x);
  if (typeof o.pack === "string") [o.pack, o.source, o.named_by].forEach(add);
  if (o.kind === "attribution") [o.source, o.url].forEach(add);
  if (Array.isArray(o.packs)) for (const p of o.packs) add((p as { id?: unknown })?.id ?? p);
  for (const v of Object.values(o)) sourcesOf(v, into);
  return into;
}

/** Whoever gives names, and the words for them. */
const GIVERS =
  /Arkham|Etherscan|Tronscan|WalletExplorer|GraphSense|DefiLlama|Codatta|Ransomwhere|OSS Directory|CourtListener|label packs?\b|third[- ]party|own list|lists? this address as its own|published (?:list|research)|per [a-z]+\.(?:com|org|io)/i;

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
    clean("full report", JSON.stringify(traceReport(view).blocks), sources);
    clean("report to hand over", JSON.stringify(shortReport(view).blocks), sources);
    clean("web page", renderHtml(traceReport(view)), sources);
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
    expect(isListing(quiet(label({ pack: "ofac-sdn" })))).toBe(true);
    expect(isListing(quiet(label({ category: "sanctioned" })))).toBe(false);
  });

  it("keeps a warning, and says in general what a sentence about the source warned of", () => {
    expect(quietCaution("An allegation, not a judgment.", "forfeiture")).toBe("An allegation, not a judgment.");
    expect(quietCaution("The name is Arkham's, not Changelly's. The wallet may hold customers' coins too.", "exchange")).toBe(
      "The company has not confirmed that this address is its own. The wallet may hold customers' coins too.",
    );
    expect(quietCaution("Read from public pages.", "ransomware")).toBe("This name has not been confirmed.");
    // Never "not confirmed" of an address the company confirmed.
    expect(quiet(label({ basis: "entity_published", caution: "Its file is published monthly." })).caution).toBeNull();
  });

  it("loses no warning with its source (the check of 2026-12-28)", () => {
    const said = (caution: string, category = "scam", basis: string | null = "third_party") => quietCaution(caution, category, basis);
    expect(said("Etherscan showed this name tag; the service has not confirmed the tag to this project. A tag can be out of date.", "exchange")).toBe(
      "The company has not confirmed that this address is its own. The name may be out of date.",
    );
    expect(said("KuCoin listed this address among its hot and cold wallets on 11 November 2022. That held then; KuCoin has published no list since, and may have retired the wallet. The post names no chain: we read it from the balance.", "exchange", "entity_published")).toBe(
      "This was one of KuCoin's wallets on 11 November 2022. Which chain it was on is OpenChainTrail's own reading. This was so when the name was recorded; the wallet may have been retired since.",
    );
    expect(said("Reported to CryptoScamDB by a member of the public; a single report, not verified.")).toBe("This name has not been confirmed. It rests on a single report.");
    expect(said("Reported to Ransomwhere; not verified, and not a finding about who controls the address.")).toContain("It is not a finding about who controls the address.");
    expect(said("A news report attributes this address to the hack; not a court finding.")).toContain("It is not a court finding.");
    expect(said("A researcher's data set gives this role and does not say which judgment, so it cannot be checked. It says what the address was used for.")).toBe(
      "This name has not been confirmed. It could not be checked. It says what the address was used for.",
    );
    // An official act is no unconfirmed name.
    expect(said("The FBI published this address in a public notice. The statement is the FBI's; it is not a court finding.", "hack", "official_act")).toBe("This is an official statement; it is not a court finding.");
    // No sentence is left that speaks of a list no longer there.
    expect(said("Etherscan showed this tag. It does not say how it knows. The address can be a contract.")).toBe("This name has not been confirmed. The address can be a contract.");
    expect(said("DefiLlama lists it. Such a list can also hold a wallet the exchange keeps for a client.", "exchange")).toContain("The wallet may be one the exchange keeps for a client.");
    expect(said("WalletExplorer.com names the wallet. The service has not confirmed it, and such a rule can join another owner's addresses to a wallet.", "exchange")).toBe(
      "The service has not confirmed it, and grouping addresses can join another owner's addresses to a wallet.",
    );
  });

  it("keeps what a note warned of, and drops how the name was found", () => {
    const caution = (note: string) => quiet(label({ note })).caution;
    expect(caution("Every payment went to Binance's. The data set names it as the address of a fraud platform in a criminal judgment: that is the customer's role, not the exchange's.")).toBe(
      "A criminal judgment names it as the address of a fraud platform: that is the customer's role, not the exchange's.",
    );
    expect(caution("Arkham Intelligence's public page gives the name for its main wallet. A payment processor: an address here is one it gave to a merchant's customer")).toBe(
      "A payment processor: an address here is one it gave to a merchant's customer.",
    );
    expect(caution("Arkham's page says it may be Binance's")).toBeNull();
    expect(caution("tagged there")).toBeNull();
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
