import { describe, expect, it } from "vitest";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import type { AccountTraceView, LabelData, LabelLookOutcome, LabelUpdateView } from "../api/types";
import { recordText } from "../views/CaseTraceView";
import { dataRecordRows } from "./advanced";
import { type BundleParts, bundleReadme } from "./bundle";
import { leadsCsvWithProvenance, provenance } from "./export";
import {
  WHAT_IT_SENDS,
  afterAnswer,
  beforeFirstLook,
  fetchedPacks,
  fetchedPacksText,
  inUseText,
  labelsComeApart,
  lastLookText,
  looksByItself,
  newerVersionText,
  nextLookText,
  notReadText,
  versionLookText,
} from "./labelUpdate";
import { paperReport } from "./reportPaper";

const day = 86_400;
const now = Date.UTC(2026, 11, 24, 12) / 1000;
const COMMIT = "0123456789abcdef0123456789abcdef01234567";


const usual: LabelUpdateView = {
  available: true,
  automatic: true,
  by_itself: true,
  labels_of: now - 5 * day,
  in_use: { edition: now - 2 * day, labels_of: now - 5 * day, commit: COMMIT, packs: 137, changed: 9, kept_built_in: 0 },
  looking: false,
  last_look: { at: now - 2 * day, outcome: "new", detail: null },
  next_look: now + 5 * day,
  to_say: false,
  newer_version: null,
};
const first: LabelUpdateView = { ...usual, in_use: null, labels_of: now - 20 * day, last_look: null, next_look: now + 3_600, to_say: true };
const off: LabelUpdateView = { ...usual, automatic: false, next_look: null };
const served: LabelUpdateView = { ...usual, by_itself: false, next_look: null };
const none: LabelUpdateView = { ...first, available: false, next_look: null, to_say: false };
const looked = (outcome: LabelLookOutcome, detail: string | null = null): LabelUpdateView => ({ ...usual, last_look: { at: now - 2 * 3_600, outcome, detail } });

describe("the start page's line", () => {
  it("says what the app is going to do, from where, when, and what it sends", () => {
    expect(beforeFirstLook(first, now)).toBe(
      "Once a week OpenChainTrail fetches new address labels (the names of exchanges and other services) from the project's page on GitHub, the first time in about an hour. It sends nothing about you or your lookups.",
    );
    expect(beforeFirstLook({ ...first, next_look: now + 1_500 }, now)).toContain("the first time in about 30 minutes.");
    expect(beforeFirstLook({ ...first, next_look: now - 5 }, now)).toContain("the first time in a few minutes.");
  });

  it("says what came of either button, and never a reason for a failure", () => {
    expect(afterAnswer(off)).toBe("Switched off: OpenChainTrail fetches no labels by itself.");
    expect(afterAnswer(usual)).toBe("New address labels of 2026-12-19 are in use now. OpenChainTrail looks again once a week.");
    expect(afterAnswer(looked("no_newer"))).toContain("no newer address labels");
    expect(afterAnswer(looked("needs_newer_version"))).toContain("only a newer version of OpenChainTrail can read them");
    const failed = afterAnswer(looked("failed", "rate limited by GitHub"));
    expect(failed).toContain("the ones in use stay");
    expect(failed).not.toContain("rate limited");
  });
});

describe("Settings' panel", () => {
  it("says which labels are in use and of when, or that the day is not known", () => {
    expect(inUseText(usual)).toBe("The labels in use are of 2026-12-19, fetched after this version was built.");
    expect(inUseText(first)).toBe("The labels in use are the ones built into this version, of 2026-12-04.");
    expect(inUseText({ ...first, labels_of: null })).toBe("The labels in use are the ones built into this version. Their date is not known.");
  });

  it("says how many fetched packs this version cannot read", () => {
    expect(notReadText(usual)).toBeNull();
    expect(notReadText(first)).toBeNull();
    const kept = (n: number) => notReadText({ ...usual, in_use: { ...usual.in_use!, kept_built_in: n } });
    expect(kept(1)).toBe("One of the fetched label lists can be read only by a newer version of OpenChainTrail. The one built into this version stays in use for it.");
    expect(kept(2)).toBe("2 of the fetched label lists can be read only by a newer version of OpenChainTrail. The ones built into this version stay in use for them.");
  });

  it("says what the last look came to, and when", () => {
    expect(lastLookText(first, now)).toBe("OpenChainTrail has not looked for newer ones yet.");
    expect(lastLookText(usual, now)).toBe("Last looked on 2026-12-22: newer labels were fetched.");
    expect(lastLookText(looked("no_newer"), now)).toBe("Last looked 2 h ago: there was nothing newer.");
    expect(lastLookText(looked("failed", "GitHub has no file labels.json there"), now)).toBe(
      "Last looked 2 h ago: it did not work this time. The labels in use stay. Reason: GitHub has no file labels.json there.",
    );
    expect(lastLookText(looked("failed"), now)).not.toContain("Reason");
    expect(lastLookText(looked("needs_newer_version"), now)).toContain("only a newer version of OpenChainTrail can read them. The labels in use stay.");
  });

  it("says when it looks next, or that it looks only when asked", () => {
    expect(nextLookText(usual, now)).toBe("It looks again on 2026-12-29, or when you next open OpenChainTrail after that.");
    expect(nextLookText(first, now)).toBe("It looks for the first time in about an hour, or when you next open OpenChainTrail after that.");
    expect(nextLookText({ ...usual, next_look: now + 4 * 3_600 }, now)).toContain("again in about 4 hours, or");
    expect(nextLookText({ ...usual, next_look: now - 60 }, now)).toBe("It looks again in a few minutes.");
    expect(nextLookText(off, now)).toBe("Switched off: it looks only when you ask.");
    expect(nextLookText(served, now)).toBe("This copy runs in your browser and looks only when you ask.");
  });

  it("says what is sent, without the name of a cipher", () => {
    const all = WHAT_IT_SENDS.join(" ");
    for (const w of ["github.com", "internet address", "Nothing about your lookups", "signature", "never by whom"]) expect(all).toContain(w);
    expect(all).not.toMatch(/ed25519/i);
  });
});

describe("the version", () => {
  it("is said truthfully in each state", () => {
    expect(versionLookText(null)).toBe("");
    expect(versionLookText(usual)).toBe("Its weekly look for new address labels also says whether a newer version is out. It never installs one by itself.");
    expect(versionLookText(off)).toBe(
      "It asks whether a newer version is out only when you press the button. The weekly look for new address labels, which also says so, is switched off.",
    );
    expect(versionLookText(served)).toBe("It asks whether a newer version is out only when you press the button. “Look for new labels now”, above, says so too.");
    expect(versionLookText(none)).toBe("It asks whether a newer version is out only when you press the button.");
  });

  it("names a newer one with its day where known, and says it is not installed", () => {
    const page = "https://example.org/releases";
    expect(newerVersionText({ version: "0.9.0", published: "2026-12-21", page })).toBe(
      "OpenChainTrail 0.9.0 is out, published on 2026-12-21. It may have fixes: get it before you rely on a result. OpenChainTrail does not install it for you.",
    );
    expect(newerVersionText({ version: "0.9.0", published: null, page })).toMatch(/^OpenChainTrail 0\.9\.0 is out\. /);
  });

  it("knows where newer labels come without a newer version", () => {
    expect([usual, first, off, served, none, null].map(looksByItself)).toEqual([true, true, false, false, false, false]);
    expect([usual, first, off, served, none, null].map(labelsComeApart)).toEqual([true, true, true, true, false, false]);
  });
});

describe("a trace made with a fetched label file", () => {
  const plain = exchange10 as unknown as AccountTraceView;
  const pack = plain.data!.labels.packs[0]!.id;
  const view: AccountTraceView = {
    ...plain,
    data: {
      ...plain.data!,
      labels: {
        ...plain.data!.labels,
        packs: plain.data!.labels.packs.map((p) => (p.id === pack ? { ...p, origin: "label file" as const } : p)),
        label_file: { labels_of: now - 5 * day, commit: COMMIT, corrected: null },
      },
    },
  };
  const labels = (v: AccountTraceView): LabelData => v.data!.labels;
  const says = "Labels of 2026-12-19, fetched after this version of OpenChainTrail was built.";

  it("says the day the labels are of, and only where fetched ones were used", () => {
    expect(fetchedPacksText(labels(view))).toBe(says);
    expect(fetchedPacksText(labels(plain))).toBeNull();
    // A label file whose packs are all as built in changes nothing.
    expect(fetchedPacks({ ...labels(plain), label_file: labels(view).label_file })).toBeNull();
  });

  it("is said in the report's record, the data record, the saved trace's line and the exports", () => {
    expect(JSON.stringify(paperReport(view).blocks)).toContain(says);
    expect(JSON.stringify(paperReport(plain).blocks)).not.toContain(says);
    expect(dataRecordRows(view).find((r) => r.label === "Label file")!.value).toBe(says);
    expect(dataRecordRows(plain).some((r) => r.label === "Label file")).toBe(false);
    expect(recordText(view)).toContain("labels of 2026-12-19");
    const meta = provenance(view, null);
    expect(leadsCsvWithProvenance(view, meta)).toContain("labels of 2026-12-19");
    expect(provenance(plain, null).label_data).not.toHaveProperty("label_file");
  });

  it("is said in the evidence bundle's README, under the file it is about", () => {
    const parts: BundleParts = {
      app: "OpenChainTrail 0.1.0",
      subject: "forward",
      made: new Date(now * 1000),
      pdf: new Uint8Array(),
      html: "",
      json: "{}",
      leads: "",
      facts: null,
      traceRequests: null,
      check: null,
    };
    const text = bundleReadme({ ...parts, labelFile: says }).replaceAll("\r\n", "\n");
    expect(text.replace(/\n {6}/g, " ")).toContain(`the label data used. ${says}\n  leads.csv`);
    const lines = text.split("\n");
    const about = lines.slice(lines.indexOf("  trace.json"), lines.indexOf("  leads.csv"));
    expect(Math.max(...about.map((l) => l.length))).toBeLessThanOrEqual(92);
    expect(bundleReadme(parts)).not.toContain("label file");
  });
});
