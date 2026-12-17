import { expect, it } from "vitest";
import { isLatestLayout, layoutAnswer, nextLayout, supersedeLayouts } from "./layoutWork";

const req = {
  id: 7,
  options: { rankDir: "LR", nodeSep: 10, rankSep: 10, edgeSep: 10 },
  nodes: [
    { id: "a", w: 10, h: 10 },
    { id: "b", w: 10, h: 10 },
  ],
  edges: [{ id: "e", source: "a", target: "b", weight: 1 }],
};

it("answers with the positions, or with the error when the layout throws (audit UI-2)", () => {
  const ok = layoutAnswer(req);
  expect("positions" in ok && ok.positions.map((p) => p[0])).toEqual(["a", "b"]);
  const failed = layoutAnswer(req, () => {
    throw new Error("dagre failed");
  });
  expect(failed).toEqual({ id: 7, error: "dagre failed" });
});

it("takes an answer only for the latest layout asked for (audit UI-1)", () => {
  const id = nextLayout();
  expect(isLatestLayout(id)).toBe(true);
  // The graph changed and was drawn on the page meanwhile.
  supersedeLayouts();
  expect(isLatestLayout(id)).toBe(false);
});
