import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { SendersChange } from "./TxView";

it("says how sure the sender's change is, and calls a low one possible", () => {
  const shown = (c: "low" | "medium" | "high") => renderToStaticMarkup(<SendersChange confidence={c} />).replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
  expect(shown("medium")).toBe("Likely the sender’s change Medium confidence");
  expect(shown("high")).toBe("Likely the sender’s change High confidence");
  expect(shown("low")).toBe("Possibly the sender’s change Low confidence");
});
