import { expect, it } from "vitest";
import { forgetOpenedTraces, openedTraces } from "./openedTraces";

it("forgets every opened trace", () => {
  const a = openedTraces<number>();
  const b = openedTraces<string>();
  a.set("x", 1);
  b.set("y", "trace");
  forgetOpenedTraces();
  expect(a.size).toBe(0);
  expect(b.size).toBe(0);
});
