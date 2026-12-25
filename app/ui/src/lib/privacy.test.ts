import { describe, expect, it } from "vitest";
import privacyMd from "../../../../PRIVACY.md?raw";
import readme from "../../../../README.md?raw";
import explorers from "./explorer.ts?raw";
import { AREA_NAMES, PRIVACY_ROWS, allHosts, privacyAnchor, rowsFor, whoSeesName } from "./privacy";

// The Rust code that sends requests: every host it names must be in the list.
const sources = import.meta.glob(
  [
    "../../../../crates/ct-providers/src/**/*.rs",
    "../../../../crates/ct-service/src/**/*.rs",
    "../../../../crates/ct-labels/src/**/*.rs",
    "../../../../crates/ct-verify/src/**/*.rs",
  ],
  { query: "?raw", import: "default", eager: true },
) as Record<string, string>;

/** Hosts the app never asks: test addresses, a test's own server on this computer among them. */
const NOT_THE_APP = new Set(["x", "u", "example.org", "127.0.0.1"]);

function codeHosts(): string[] {
  const found = new Set<string>();
  for (const text of Object.values(sources)) {
    for (const m of text.matchAll(/"https?:\/\/([a-z0-9][a-z0-9.-]*[a-z0-9])/g)) found.add(m[1]!);
    for (const m of text.matchAll(/(?:alchemy|infura)_host: "([a-z0-9.-]+)"/g)) found.add(m[1]!);
    for (const m of text.matchAll(/_HOST: &str = "([a-z0-9][a-z0-9.-]*[a-z0-9])"/g)) found.add(m[1]!);
  }
  return [...found].filter((h) => !NOT_THE_APP.has(h) && !h.endsWith(".example") && !h.endsWith(".example.org"));
}

describe("who sees your lookups", () => {
  it("finds the Rust sources", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(20);
  });

  it("lists every host the code sends requests to", () => {
    const listed = new Set(allHosts());
    const missing = codeHosts().filter((h) => !listed.has(h));
    expect(missing).toEqual([]);
  });

  it("lists every explorer the app offers a link to, as a link the person opens", () => {
    const hosts = [...explorers.matchAll(/"https:\/\/([a-z0-9][a-z0-9.-]*[a-z0-9])\//g)].map((m) => m[1]!);
    expect(hosts.length).toBeGreaterThanOrEqual(5);
    const opened = new Set(PRIVACY_ROWS.filter((r) => r.action === "Links you open yourself").flatMap((r) => r.hosts.map((h) => h.host)));
    expect(hosts.filter((h) => !opened.has(h))).toEqual([]);
  });

  it("names the store the OFAC download is sent on to", () => {
    const labels = rowsFor("labels").find((r) => r.action === "Label updates")!;
    expect(labels.hosts.map((h) => h.host)).toEqual([
      "sanctionslistservice.ofac.treas.gov",
      "wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com",
    ]);
  });

  it("says the weekly look for labels starts by itself, and where GitHub sends it on to", () => {
    const row = rowsFor("labels").find((r) => r.action === "New labels, once a week")!;
    expect(row.hosts.map((h) => h.host)).toEqual(["github.com", "release-assets.githubusercontent.com"]);
    expect(row.hosts[0]!.what).toContain("by itself");
    for (const doc of [privacyMd, readme]) expect(doc).toMatch(/by itself, once a week/i);
  });

  it("names both public forms the app links to on the one line for github.com", () => {
    const lines = PRIVACY_ROWS.flatMap((r) => r.hosts).filter((h) => h.host === "github.com" && h.what.includes("Report this label"));
    expect(lines).toHaveLength(1);
    for (const form of ["Report this label as wrong", "Suggest a name"]) {
      expect(lines[0]!.what).toContain(`“${form}”`);
      expect(privacyMd).toContain(`"${form}"`);
    }
    expect(lines[0]!.what).toContain("the issue is public");
  });

  it("is the list PRIVACY.md and the README print", () => {
    for (const host of allHosts()) {
      expect(privacyMd, `PRIVACY.md names ${host}`).toContain(host);
      expect(readme, `README names ${host}`).toContain(host);
    }
  });

  it("covers each area with at least one host and an anchor", () => {
    for (const area of Object.keys(AREA_NAMES) as (keyof typeof AREA_NAMES)[]) {
      expect(rowsFor(area).length).toBeGreaterThan(0);
      expect(privacyAnchor(area)).toMatch(/^privacy-[a-z]+$/);
    }
    expect(PRIVACY_ROWS.every((r) => r.hosts.length > 0)).toBe(true);
  });
});

describe("the start page's who-sees links", () => {
  it("each names its chain, so the links are told apart", () => {
    const names = (Object.keys(AREA_NAMES) as (keyof typeof AREA_NAMES)[]).map(whoSeesName);
    expect(new Set(names).size).toBe(names.length);
    expect(whoSeesName("tron")).toBe("Who sees these lookups: Tron");
  });
});
