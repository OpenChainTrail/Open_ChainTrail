import { describe, expect, it } from "vitest";
import { HELP_LINKS, HELP_STEPS } from "./help";
import { href, parseRoute } from "./route";

describe("the help behind ?", () => {
  it("is a few short steps in plain words", () => {
    expect(HELP_STEPS.length).toBeGreaterThanOrEqual(3);
    expect(HELP_STEPS.length).toBeLessThanOrEqual(5);
    for (const s of HELP_STEPS) {
      expect(s.text.length).toBeLessThan(330);
      // No terms a first-time reader has not met, and no numbers (the rules have them).
      expect(s.text).not.toMatch(/pro-rata|heuristic|UTXO|peel|\d/);
    }
  });

  it("never calls a label a fact", () => {
    const all = HELP_STEPS.map((s) => s.text).join(" ");
    expect(all).toContain("not proof of who owns it");
    expect(all).toContain("a service a label names");
  });

  it("links to pages that exist", () => {
    for (const l of HELP_LINKS) expect(parseRoute(href(l.route))).toEqual(l.route);
  });
});
