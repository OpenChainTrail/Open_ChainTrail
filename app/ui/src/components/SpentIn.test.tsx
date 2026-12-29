import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { SpentIn } from "./SpentIn";

it("calls an output at rest only where the source says it is unspent", () => {
  const shown = (spent: boolean, spent_by: string | null) => renderToStaticMarkup(<SpentIn output={{ spent, spent_by, spent_height: null }} />);
  expect(shown(false, null)).toContain("at rest");
  expect(shown(true, "ab".repeat(32))).toContain("Spent in");
  expect(shown(true, null)).toContain("Spent; the source did not say");
  expect(shown(true, null)).not.toContain("at rest");
});
