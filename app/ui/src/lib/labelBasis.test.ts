import { describe, expect, it } from "vitest";
import suggestForm from "../../../../.github/ISSUE_TEMPLATE/suggest-a-name.yml?raw";
import type { LabelView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { basisTag, groupLabels, labelCaution, labelStatement, labelTooltip, reportLabelHref, suggestNameHref, shortCaution } from "./labelBasis";
import { leadKindExplanation } from "./meaning";

const base = { entity: "OKX", pack: "some-list", basis: "entity_published" as const, role: "reserve wallet", listed_from: "2026-10-31", listed_to: null };

describe("label basis wording", () => {
  it("says a company's account at another company once", () => {
    const said = labelStatement({ ...base, entity: "Nexo's account at Kraken", role: "Nexo's account at Kraken; it collects customers' deposits" });
    expect(said).toContain("Labelled as Nexo's account at Kraken (it collects customers' deposits)");
  });

  it("says what the address is thought to be and since when, never who says so", () => {
    const said = "Labelled as OKX (reserve wallet).";
    // Whoever the name is from, it reads the same.
    for (const basis of ["entity_published", "research", "third_party", "official_act", null] as const) {
      expect(labelStatement({ ...base, basis })).toBe(said);
      expect(basisTag({ ...base, basis })).toBe("Label");
    }
  });

  it("says when a label ended and what that means for later transfers", () => {
    const ended = { ...base, listed_to: "2026-11-30" };
    expect(labelStatement(ended)).toContain("from 2026-10-31 until 2026-11-30.");
    expect(labelStatement(ended)).toContain("Later transfers can be someone else's");
    expect(basisTag(ended)).toBe("Past label");
  });

  it("words the app's own match as an inference", () => {
    const ours = { ...base, entity: "Gemini", basis: "derived" as const, role: "sending wallet of a Gemini withdrawal" };
    expect(basisTag(ours)).toBe("Matched");
    expect(labelStatement(ours)).toBe(
      "Matched to Gemini (sending wallet of a Gemini withdrawal).",
    );
  });

  it("gives a label's caution, in the tooltip too", () => {
    const court = { ...base, basis: "official_act" as const, role: null, caution: " An allegation, not a judgment. " };
    expect(labelCaution(court)).toBe("An allegation, not a judgment.");
    expect(labelTooltip(court)).toMatch(/^Labelled as OKX\. Caution: An allegation, not a judgment\.$/);
    expect(labelCaution({ caution: null })).toBeNull();
    expect(labelCaution({} as never)).toBeNull();
    expect(labelTooltip({ ...base })).not.toContain("Caution");
  });

  it("puts every caution in the label data in one very short line", () => {
    const files = import.meta.glob("../../../../data/labels/**/*.{toml,json}", { query: "?raw", eager: true, import: "default" }) as Record<string, string>;
    const all = new Set(Object.values(files).flatMap((t) => [...t.matchAll(/^\s*"?caution"?\s*[=:]\s*"((?:[^"\\]|\\.)*)"/gm)].map((m) => m[1]!)));
    expect(all.size).toBeGreaterThan(50);
    for (const c of all) expect(shortCaution(c).length, c).toBeLessThanOrEqual(60);
  });

  it("keeps the weightiest point of a caution in its short line", () => {
    const own = "OpenChainTrail's own match, from how the address is used. The service has not confirmed it.";
    expect(shortCaution(own)).toBe("Not confirmed by the company.");
    expect(shortCaution(`${own} The address was given to one of its customers.`)).toBe("Likely a customer's deposit address.");
    expect(shortCaution(`${own} The exchange's own storage, not a customer's address.`)).toBe("Not confirmed by the company.");
    expect(shortCaution("A criminal judgment names it as the address of a fraud platform: that is the customer's role, not the exchange's.")).toBe("A customer's address, not the exchange itself.");
    expect(shortCaution("The United States listed Tornado Cash on 2022-08-08 and took it off the sanctions list on 2025-03-21.")).toBe("Not sanctioned now.");
    expect(shortCaution("That is an allegation, not a judgment.")).toBe("An allegation, not a judgment.");
    expect(shortCaution("It has not been verified, and it says nothing about who controls the address.")).toBe("Not verified.");
    expect(shortCaution("A long sentence nobody has met before, which goes on for far more than one short line.")).toBe("Check before relying on it.");
  });

  it("says a sanctions listing as the finding it is: the list, and since when", () => {
    const listed = { ...base, pack: "ofac-sdn", entity: "Garantex", basis: "official_act" as const, role: null, listed_from: "2022-04-14" };
    expect(basisTag(listed)).toBe("Sanctions list");
    expect(labelStatement(listed)).toBe("This address is on the US sanctions list as Garantex, since 2022-04-14.");
    expect(labelStatement({ ...listed, listed_from: null })).not.toContain("listed since");
    // A match of ours to a listed company is not on a list itself.
    expect(labelStatement({ ...listed, pack: "matched", basis: "derived" })).not.toContain("sanctions list");
  });

  it("says a listing that was taken off with both dates, never as one in force", () => {
    const removed = { ...base, pack: "ofac-sdn", entity: "Tornado Cash", basis: "official_act" as const, role: null, listed_from: "2022-08-08", listed_to: "2025-03-21" };
    expect(labelStatement(removed)).toBe(
      "This address was on the US sanctions list as Tornado Cash from 2022-08-08 until 2025-03-21.",
    );
    expect(basisTag(removed)).toBe("Sanctions list, removed");
  });
});

describe("corrections", () => {
  it("links a prefilled wrong-label report", () => {
    const url = new URL(reportLabelHref({ entity: "Locky" }, "1Abc"));
    expect(url.searchParams.get("template")).toBe("wrong-label.yml");
    expect(url.searchParams.get("address")).toBe("1Abc");
    expect(url.searchParams.has("pack")).toBe(false);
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

  it("merges one name, category, confidence and tag", () => {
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
    expect(groups.map((g) => [g.head.pack, g.labels.length])).toEqual([
      ["ex-binance-por", 1],
      ["gs-binance", 1],
    ]);
    // A caution said once.
    expect(groups[0]!.cautions).toEqual(["An exchange's list, not a ledger fact."]);
    // A listing that ended reads "Past label": not the same line.
    expect(groupLabels([binance("a"), binance("b", { listed_to: "2026-01-01" })]).length).toBe(2);
    expect(groupLabels([])).toEqual([]);
  });
});
