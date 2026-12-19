import { describe, expect, it } from "vitest";
import type { LabelView } from "../api/types";
import { USER_PACK, ownLabelNames, removedText } from "./ownLabels";

const label = (pack: string, entity: string): LabelView => ({
  entity,
  category: "exchange",
  category_name: "exchange",
  confidence: "medium",
  pack,
  source: "added by the user",
  as_of: null,
  note: null,
  basis: pack === USER_PACK ? "user" : "third_party",
  role: null,
  listed_from: null,
  listed_to: null,
  caution: null,
});

describe("removing the user's own label (review 5, security m6)", () => {
  it("offers only the user's own labels, each name once", () => {
    const labels = [label("gs-bitfinex-reserves", "Bitfinex"), label(USER_PACK, "Mine"), label(USER_PACK, "Mine"), label(USER_PACK, "Other")];
    expect(ownLabelNames(labels)).toEqual(["Mine", "Other"]);
    expect(ownLabelNames([label("ofac-sdn", "SANCTIONED")])).toEqual([]);
  });

  it("says what is left at the address", () => {
    expect(removedText("Mine", "1A1z", "Bitcoin", 0)).toBe("Removed your label “Mine” from 1A1z on Bitcoin: it has no labels now.");
    expect(removedText("Mine", "1A1z", "Bitcoin", 1)).toContain("it still has 1 label from other sources");
    expect(removedText("Mine", "1A1z", "Bitcoin", 2)).toContain("2 labels");
  });
});
