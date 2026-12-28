import { describe, expect, it } from "vitest";
import { intoView } from "../components/graph/controls";

describe("bringing a chosen point into the picture", () => {
  it("moves nothing while all of the point is in the picture, however near its edge", () => {
    expect(intoView(0, 40, 800, 60, 60)).toBe(0);
    expect(intoView(400, 440, 800, 60, 60)).toBe(0);
    expect(intoView(760, 800, 800, 60, 60)).toBe(0);
  });
  it("moves only as far as the point needs, with its margin", () => {
    expect(intoView(-30, 10, 800, 60, 60)).toBe(90);
    expect(intoView(790, 830, 800, 60, 60)).toBe(-90);
  });
  it("shows the start of what is wider than the picture", () => {
    expect(intoView(100, 1200, 800, 60, 60)).toBe(-40);
  });
});
