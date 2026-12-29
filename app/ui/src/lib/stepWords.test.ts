import { describe, expect, it } from "vitest";
import { changed, EMPTY_WORKSPACE, stepWords, type Snapshot } from "./workspace";

const at = (gather: readonly (readonly string[])[]): Snapshot => ({
  ws: { ...EMPTY_WORKSPACE, gather },
  expanded: [],
  followed: [],
});

describe("Undo words after gathering points", () => {
  it("names re-gathering a smaller group as gathering", () => {
    const before = at([["a", "b", "c"]]);
    const after = at([["a", "b"]]);
    expect(stepWords(before, after)).toBe("gather points into one");
  });

  it("names a new group gathering even from nothing", () => {
    expect(stepWords(at([]), at([["a", "b"]]))).toBe("gather points into one");
  });

  it("names adding a point to a group as gathering", () => {
    expect(stepWords(at([["a", "b", "c"]]), at([["a", "b", "c", "d"]]))).toBe("gather points into one");
  });

  it("names opening one of two groups as drawing apart", () => {
    expect(stepWords(at([["a", "b"], ["c", "d"]]), at([["c", "d"]]))).toBe("draw gathered points apart");
  });

  it("names opening the only group as drawing apart", () => {
    expect(stepWords(at([["a", "b"]]), at([]))).toBe("draw gathered points apart");
  });

  it("builds the same cases through changed", () => {
    const first = changed(EMPTY_WORKSPACE, { kind: "gather", ids: ["a", "b", "c"] });
    const smaller = changed(first, { kind: "gather", ids: ["a", "b"] });
    expect(stepWords(at(first.gather), at(smaller.gather))).toBe("gather points into one");
  });
});
