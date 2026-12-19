import { describe, expect, it } from "vitest";
import { updateText } from "./updateCheck";

const page = "https://example.org/releases";

describe("the answer of the version check", () => {
  it("names the newer version and says nothing is installed", () => {
    const t = updateText({ current: "0.5.0", latest: "0.6.0", published: "2027-01-04", prerelease: false, newer: true, page });
    expect(t).toContain("0.6.0, published on 2027-01-04");
    expect(t).toContain("You have 0.5.0");
    expect(t).toContain("does not install");
    expect(t).not.toContain("pre-release");
  });

  it("says when the newest published version is a pre-release", () => {
    const t = updateText({ current: "0.4.0", latest: "0.5.0", published: "2026-12-13", prerelease: true, newer: true, page });
    expect(t).toContain("A newer version is published: 0.5.0, published on 2026-12-13.");
    expect(t).toContain("marks it a pre-release");
    const same = updateText({ current: "0.5.0", latest: "0.5.0", published: null, newer: false, prerelease: true, page });
    expect(same).toBe("You have the latest published version (0.5.0). The releases page marks it a pre-release (an early version).");
  });

  it("says so when this is the latest, or when nothing is published", () => {
    expect(updateText({ current: "0.5.0", latest: "0.5.0", published: null, prerelease: false, newer: false, page })).toBe("You have the latest published version (0.5.0).");
    expect(updateText({ current: "0.5.0", latest: null, published: null, prerelease: false, newer: false, page })).toMatch(/^No version has been published/);
  });
});
