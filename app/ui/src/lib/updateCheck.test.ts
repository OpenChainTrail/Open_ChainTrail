import { describe, expect, it } from "vitest";
import { OLD_AFTER_DAYS, ageText, updateText } from "./updateCheck";

const page = "https://example.org/releases";

describe("the answer of the version check", () => {
  it("names the newer version and says nothing is installed", () => {
    const t = updateText({ current: "0.3.0", latest: "0.4.0", published: "2027-01-04", prerelease: false, newer: true, page });
    expect(t).toContain("0.4.0, published on 2027-01-04");
    expect(t).toContain("You have 0.3.0");
    expect(t).toContain("does not install");
    expect(t).not.toContain("pre-release");
  });

  it("says when the newest published version is a pre-release", () => {
    const t = updateText({ current: "0.2.0", latest: "0.3.0", published: "2026-12-13", prerelease: true, newer: true, page });
    expect(t).toContain("A newer version is published: 0.3.0, published on 2026-12-13.");
    expect(t).toContain("marks it a pre-release");
    const same = updateText({ current: "0.3.0", latest: "0.3.0", published: null, newer: false, prerelease: true, page });
    expect(same).toBe("You have the latest published version (0.3.0). The releases page marks it a pre-release (an early version).");
  });

  it("says so when this is the latest, or when nothing is published", () => {
    expect(updateText({ current: "0.3.0", latest: "0.3.0", published: null, prerelease: false, newer: false, page })).toBe("You have the latest published version (0.3.0).");
    expect(updateText({ current: "0.3.0", latest: null, published: null, prerelease: false, newer: false, page })).toMatch(/^No version has been published/);
  });
});

describe("how old this version is", () => {
  const day = (n: number) => new Date(Date.parse("2026-10-01T00:00:00Z") + n * 86_400_000);
  it("is said from two months on, from the build alone", () => {
    expect(ageText("2026-10-01", day(OLD_AFTER_DAYS - 1))).toBeNull();
    expect(ageText("2026-10-01", day(OLD_AFTER_DAYS))).toMatch(/^This version is from 2026-10-01, 60 days ago\./);
  });
  it("promises newer labels only where they come with a newer version", () => {
    expect(ageText("2026-10-01", day(90))).toContain("fixes and newer address labels: check");
    expect(ageText("2026-10-01", day(90), true)).toContain("may have fixes: check");
  });
  it("is not said where the day is not known", () => {
    expect(ageText("", day(400))).toBeNull();
    expect(ageText("yesterday", day(400))).toBeNull();
  });
});
