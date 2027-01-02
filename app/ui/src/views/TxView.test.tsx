import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { TxView as TxDetail } from "../api/types";
import { SendersChange, payable } from "./TxView";

it("says how sure the sender's change is, and calls a low one possible", () => {
  const shown = (c: "low" | "medium" | "high") => renderToStaticMarkup(<SendersChange confidence={c} />).replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
  expect(shown("medium")).toBe("Likely the sender’s change Medium confidence");
  expect(shown("high")).toBe("Likely the sender’s change High confidence");
  expect(shown("low")).toBe("Possibly the sender’s change Low confidence");
});

it("offers every payment to follow, and never the likely change", () => {
  const outputs = [0, 1, 2, 3].map((index) => ({ index, spendable: index !== 2, address: index === 3 ? null : `a${index}` })) as TxDetail["outputs"];
  const change = { output: 1 } as TxDetail["change"];
  expect(payable({ outputs: [...outputs, { ...outputs[0]!, index: 4 }], change }).map((o) => o.index)).toEqual([0, 4]);
  expect(payable({ outputs, change: null })).toEqual([]);
});
