import { describe, expect, it } from "vitest";
import suggestForm from "../../../../.github/ISSUE_TEMPLATE/suggest-a-name.yml?raw";
import type { LabelView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { basisTag, groupLabels, isCrimeCategory, labelCaution, labelPer, labelStatement, labelTooltip, reportLabelHref, sourcesCount, suggestNameHref } from "./labelBasis";
import { leadKindExplanation } from "./meaning";

const base = { entity: "OKX", basis: "entity_published" as const, role: "reserve wallet", listed_from: "2026-10-31", listed_to: null, as_of: "2026-12-12" };

describe("label basis wording", () => {
  it("says the entity lists the address itself, with the dates", () => {
    expect(labelStatement(base)).toBe(
      "OKX lists this address as its own (reserve wallet), listed since 2026-10-31, in its list as read on 2026-12-12. It is the entity's own statement, not checked on the ledger; an older list may be out of date.",
    );
    expect(basisTag(base)).toBe("Own list");
  });

  it("says when a listing ended and what that means for later transfers", () => {
    const ended = { ...base, listed_to: "2026-11-30" };
    expect(labelStatement(ended)).toContain("from 2026-10-31 until 2026-11-30, and lists it no more");
    expect(labelStatement(ended)).toContain("later ones may belong to someone else");
    expect(basisTag(ended)).toBe("Listed before");
  });

  it("keeps the old wording for packs that state no basis, and for saved responses without the fields", () => {
    const old = { entity: "Bitfinex", as_of: "2022-12-12" } as never;
    expect(labelStatement(old)).toBe("A third-party label names this address as Bitfinex: a lead, not proof.");
    expect(basisTag(old)).toBe("Label");
  });

  it("never words an official list or research as proof", () => {
    expect(labelStatement({ ...base, basis: "official_act", role: null })).toContain("not proof of who holds the keys");
    expect(labelStatement({ ...base, basis: "research", role: null })).toContain("a lead, not proof");
  });

  it("words the app's own match as an inference, never as an official list", () => {
    const ours = { ...base, entity: "Gemini", basis: "derived" as const, role: "sending wallet of a Gemini withdrawal" };
    expect(basisTag(ours)).toBe("Our match");
    expect(labelStatement(ours)).toBe(
      "OpenChainTrail matched this address to Gemini (sending wallet of a Gemini withdrawal) by reading on the ledger the transactions a document names. It is the app's own inference, not the document's or Gemini's statement: a lead, not proof.",
    );
    expect(labelStatement(ours)).not.toMatch(/official|authority/i);
  });

  it("gives a label's caution, and puts it in the tooltip before the source", () => {
    const court = { ...base, basis: "official_act" as const, role: null, source: "https://example.org/case", caution: " An allegation, not a judgment. " };
    expect(labelCaution(court)).toBe("An allegation, not a judgment.");
    expect(labelTooltip(court)).toMatch(/not proof of who holds the keys\. Caution: An allegation, not a judgment\. Source: https:\/\/example\.org\/case$/);
    expect(labelCaution({ caution: null })).toBeNull();
    expect(labelCaution({} as never)).toBeNull();
    expect(labelTooltip({ ...base, source: "s" })).not.toContain("Caution");
  });

  it("calls a sanctions list or a court document an official record, not a list", () => {
    const court = { ...base, basis: "official_act" as const, role: null };
    expect(basisTag(court)).toBe("Official record");
    expect(labelStatement(court)).toContain("An official record (a sanctions list or a court document) names this address as");
  });

  it("says since when an official list has named the address", () => {
    const listed = labelStatement({ ...base, basis: "official_act", role: null, listed_from: "2022-04-14", listed_to: null });
    expect(listed).toContain(", listed since 2022-04-14. It is the authority's statement");
    expect(labelStatement({ ...base, basis: "official_act", role: null, listed_from: null, listed_to: null })).not.toContain("listed since");
  });

  it("says an official record taken off its list with both dates, never as one in force", () => {
    const removed = { ...base, entity: "Tornado Cash", basis: "official_act" as const, role: null, listed_from: "2022-08-08", listed_to: "2025-03-21" };
    expect(labelStatement(removed)).toBe(
      "An official record (a sanctions list or a court document) named this address as Tornado Cash from 2022-08-08 until 2025-03-21, when the authority took it off its list. It was the authority's statement, not proof of who holds the keys.",
    );
    expect(basisTag(removed)).toBe("Official record, removed");
  });
});

describe("crime labels and corrections", () => {
  it("names the source and date beside a crime label", () => {
    expect(isCrimeCategory("ransomware")).toBe(true);
    expect(isCrimeCategory("exchange")).toBe(false);
    expect(labelPer({ source: "https://www.ransomwhe.re/", pack: "gs-ransomwhere", as_of: "2022-02-15" })).toBe("per ransomwhe.re, 2022-02-15");
    expect(labelPer({ source: "OFAC SDN 12345", pack: "ofac-sdn", as_of: null })).toBe("per ofac-sdn");
  });

  it("links a prefilled wrong-label report", () => {
    const url = new URL(reportLabelHref({ pack: "gs-ransomwhere", entity: "Locky" }, "1Abc"));
    expect(url.searchParams.get("template")).toBe("wrong-label.yml");
    expect(url.searchParams.get("address")).toBe("1Abc");
    expect(url.searchParams.get("pack")).toBe("gs-ransomwhere");
    // The project's repository: a report must not open issues anywhere else.
    expect(url.origin + url.pathname).toBe("https://github.com/OpenChainTrail/Open_ChainTrail/issues/new");
  });

  it("links the form to suggest a name with the address and its chain, and nothing else (ADR-0129)", () => {
    const base = "https://github.com/OpenChainTrail/Open_ChainTrail/issues/new?template=suggest-a-name.yml";
    const evm = "0x9d1928851aae2a6b6593317108fd1d80c9447425";
    expect(suggestNameHref("bitcoin", "1VERF5rDyVoS4mPCbK68vSGpVo95cAXRm")).toBe(`${base}&address=1VERF5rDyVoS4mPCbK68vSGpVo95cAXRm&chain=Bitcoin`);
    expect(suggestNameHref("tron", "TMLSo2fQ4mjHtLkeyqdAps7fWymL1M8LwG")).toBe(`${base}&address=TMLSo2fQ4mjHtLkeyqdAps7fWymL1M8LwG&chain=Tron`);
    expect(suggestNameHref("ethereum", evm)).toBe(`${base}&address=${evm}&chain=Ethereum`);
    expect(suggestNameHref("base", evm)).toBe(`${base}&address=${evm}&chain=Base`);
    expect(suggestNameHref("arbitrum", evm)).toBe(`${base}&address=${evm}&chain=Arbitrum+One`);
    expect(suggestNameHref("optimism", evm)).toBe(`${base}&address=${evm}&chain=OP+Mainnet`);
    // Read back as the browser sends them: the two fields, the space in a chain's name a space again.
    expect([...new URL(suggestNameHref("arbitrum", evm)!).searchParams]).toEqual([["template", "suggest-a-name.yml"], ["address", evm], ["chain", "Arbitrum One"]]);
    // Only an address of that chain goes into a link.
    for (const text of ["", evm, `${evm}&title=x`, "1VERF5rDyVoS4mPCbK68vSGpVo95cAXRm&title=x", "Mallory"]) expect(suggestNameHref("bitcoin", text)).toBeNull();
  });

  it("the form has the two fields the link fills in, as text, and names every chain", () => {
    // One block of the form per field, by its id. GitHub fills only text fields from a link: a list would stay empty.
    const field = (id: string) => suggestForm.split(/\n(?= {2}- type: )/).find((b) => b.includes(`\n    id: ${id}\n`));
    for (const id of ["address", "chain"]) {
      expect(field(id), id).toMatch(/^ {2}- type: input\n/);
      expect(field(id), id).toContain("required: true");
    }
    for (const name of Object.values(CHAIN_NAMES)) expect(field("chain")).toContain(name);
    for (const id of ["owner", "proof"]) expect(field(id), id).toContain("required: true");
    expect(suggestForm).toContain("This page is public");
  });

  it("never states a crime as fact, and keeps sanctions for sanctions", () => {
    const crime = leadKindExplanation({ kind: "endpoint" }, "ransomware");
    expect(crime).toContain("attributes to ransomware");
    expect(crime).not.toContain("linked to criminal activity");
    expect(leadKindExplanation({ kind: "endpoint" }, "terrorist_financing")).not.toContain("an address on a sanctions list");
    expect(leadKindExplanation({ kind: "endpoint" }, "sanctioned")).toContain("on a sanctions list");
  });
});

describe("labels that read the same are one line", () => {
  const binance = (pack: string, extra: Partial<LabelView> = {}): LabelView => ({
    entity: "Binance",
    category: "exchange",
    category_name: "exchange",
    confidence: "high",
    pack,
    source: `https://example.org/${pack}`,
    as_of: "2026-12-12",
    note: null,
    basis: "entity_published",
    role: null,
    listed_from: null,
    listed_to: null,
    ...extra,
  });

  it("merges one name, category, confidence and tag, and keeps every source", () => {
    const labels = [
      binance("ex-binance-por"),
      binance("ex-binance-2022"),
      { ...binance("gs-binance"), confidence: "low" as const, basis: "third_party" as const },
      binance("ex-binance-cold", { caution: "An exchange's list, not a ledger fact." }),
      binance("ex-binance-hot", { caution: "An exchange's list, not a ledger fact." }),
      binance("ex-binance-old"),
      binance("ex-binance-tron"),
    ];
    const groups = groupLabels(labels);
    expect(groups.map((g) => [g.head.pack, g.sources.length, sourcesCount(g)])).toEqual([
      ["ex-binance-por", 6, "6 sources"],
      ["gs-binance", 1, ""],
    ]);
    // Every source reachable, in order; a caution said once.
    expect(groups[0]!.sources.map((l) => l.pack)).toEqual(["ex-binance-por", "ex-binance-2022", "ex-binance-cold", "ex-binance-hot", "ex-binance-old", "ex-binance-tron"]);
    expect(groups[0]!.cautions).toEqual(["An exchange's list, not a ledger fact."]);
    // A listing that ended reads "Listed before": not the same line.
    expect(groupLabels([binance("a"), binance("b", { listed_to: "2026-01-01" })]).length).toBe(2);
    expect(groupLabels([])).toEqual([]);
  });
});
