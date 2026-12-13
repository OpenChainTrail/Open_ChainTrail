import { describe, expect, it } from "vitest";
import { basisTag, labelCaution, labelStatement, labelTooltip } from "./labelBasis";

const base = { entity: "OKX", basis: "entity_published" as const, role: "reserve wallet", listed_from: "2026-10-31", listed_to: null, as_of: "2026-12-12" };

describe("label basis wording", () => {
  it("says the entity lists the address itself, with the dates", () => {
    expect(labelStatement(base)).toBe(
      "OKX lists this address as its own (reserve wallet), listed since 2026-10-31, last read on 2026-12-12. It is the entity's own statement, not checked on the ledger.",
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

  it("gives a label's caution, and puts it in the tooltip before the source", () => {
    const court = { ...base, basis: "official_act" as const, role: null, source: "https://example.org/case", caution: " An allegation, not a judgment. " };
    expect(labelCaution(court)).toBe("An allegation, not a judgment.");
    expect(labelTooltip(court)).toMatch(/not proof of who holds the keys\. Caution: An allegation, not a judgment\. Source: https:\/\/example\.org\/case$/);
    expect(labelCaution({ caution: null })).toBeNull();
    expect(labelCaution({} as never)).toBeNull();
    expect(labelTooltip({ ...base, source: "s" })).not.toContain("Caution");
  });

  it("says since when an official list has named the address", () => {
    const listed = labelStatement({ ...base, basis: "official_act", role: null, listed_from: "2022-04-14", listed_to: null });
    expect(listed).toContain(", listed since 2022-04-14. It is the authority's statement");
    expect(labelStatement({ ...base, basis: "official_act", role: null, listed_from: null, listed_to: null })).not.toContain("listed since");
  });
});
