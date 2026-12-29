import { describe, expect, it } from "vitest";
import { duration } from "./routeTable";

describe("duration", () => {
  it.each([
    [59, "under a minute"],
    [60, "1 minute"],
    [90, "2 minutes"],
    [3569, "59 minutes"],
    [3570, "1 hour"],
    [3599, "1 hour"],
    [3600, "1 hour"],
    [7200, "2 hours"],
    [84599, "23 hours"],
    [84600, "1 day"],
    [86399, "1 day"],
    [86400, "1 day"],
    [172800, "2 days"],
  ])("formats %i seconds as %s", (seconds, expected) => {
    expect(duration(seconds)).toBe(expected);
  });
});
