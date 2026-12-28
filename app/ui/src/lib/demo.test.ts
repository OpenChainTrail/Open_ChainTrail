import { toTrace } from "./model";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AccountTraceView, TraceView, Verification } from "../api/types";
import hamas from "../../fixtures/tron_trace_hamas.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import stopped from "../../fixtures/earlier/btc_trace_colonial.json";
import { verificationRecord } from "./caseChecks";
import { reportFileName } from "./caseReportData";
import { DEMO_TEXT, DEMO_TITLE, copyable, opensPublicForm } from "./demo";
import { renderHtml } from "./html";
import { graphInline } from "./pdf";
import { shortPdf } from "./pdfExport";
import { factsFigure, finishReport, traceReport } from "./report";
import { shortFacts, shortReport } from "./reportShort";
import { verdict } from "./verification";
import { summarySheet } from "./workbook";

const when = new Date(Date.UTC(2026, 0, 1));
const btc = colonial as unknown as TraceView;
const tron = hamas as unknown as AccountTraceView;
const zero = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
const nothing: Verification = { chain: "bitcoin", sources: [], verified_at: 1, trace_tip: null, transactions: zero, spends: zero, addresses: zero, histories: zero, findings: [], gaps: ["nothing was checked"] };

afterEach(() => vi.unstubAllGlobals());

describe("the demo's first example (ADR-0141)", () => {
  it("stops at the address the affidavit names, as its card says, and says it in one sentence", async () => {
    const { storyAnswer } = await import("./story");
    const { documentSays, mostStoppedAt } = await import("./documented");
    const t = toTrace(btc);
    const a = storyAnswer(t);
    expect(a.way).toBeNull();
    expect(a.short).toMatch(/^84\.92% stopped at an address labelled FBI's ‘Subject Address’/);
    expect(a.outcomes.map((o) => o.leads.length)).toEqual([1, 1]);
    expect(documentSays(t.seed, t.leads.map((l) => l.address ?? ""), mostStoppedAt(t))?.short).toMatch(/^The seizure affidavit calls the address most of this stopped at/);
  });
  it("asks for the limit its recording was made with", async () => {
    const { mockCall } = await import("../api/mock");
    vi.stubGlobal("window", { location: { search: "?mock=1", hash: "" } });
    const home = (await import("../views/Home.tsx?raw")).default as string;
    const card = /title: "Colonial Pipeline[\s\S]*?maxHops: (\d+)/.exec(home)!;
    const got = (await mockCall("btc_trace", { txid: btc.report.seed.split(":")[0]!, direction: "forward", max_hops: Number(card[1]) })) as TraceView;
    expect(got.report.config.max_hops).toBe(Number(card[1]));
    expect(got.report.leads).toEqual(btc.report.leads);
  });
});

describe("the other files saved in the demo", () => {
  it("says it first in a text copied there, and in no other", () => {
    expect(copyable("Hello", true)).toMatch(/^DEMO, not a real trace: .+Do not send it\.\n\nHello$/);
    expect(copyable("Hello", false)).toBe("Hello");
  });
  it("carry the mark in their names (CSV, JSON, PNG, ZIP) and the bundle's README says it first", async () => {
    const { baseName } = await import("./export");
    const { bundleReadme } = await import("./bundle");
    const { toTrace } = await import("./model");
    const t = toTrace(btc);
    expect(baseName(t, false)).toMatch(/^OpenChainTrail-forward-/);
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    expect(baseName(t)).toMatch(/^DEMO-OpenChainTrail-forward-/);
    const parts = { app: "OpenChainTrail", subject: "x", made: when, pdf: new Uint8Array(), html: "", json: "{}", leads: "", facts: null, traceRequests: null, check: null };
    const readme = bundleReadme({ ...parts, demo: true } as never);
    expect(readme.split("\n")[3]).toMatch(/^DEMO, not a real trace\. This bundle was made in OpenChainTrail's demo/);
    expect(bundleReadme(parts as never)).not.toContain("DEMO");
  });
});

describe("the public form to suggest a name (ADR-0129)", () => {
  it("is never opened from the demo, whose addresses are recorded or made up", () => {
    for (const [search, opens] of [["", true], ["?mock=1", false], ["?mock=1&suggest=1", true]] as const) {
      vi.stubGlobal("window", { location: { search } });
      expect(opensPublicForm(), search).toBe(opens);
    }
  });
});

describe("a report made in the demo", () => {
  it("says so on its cover, on every page and in its file name, whatever it is saved as", () => {
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    for (const doc of [traceReport(btc, {}, when), shortReport(tron, {}, when)]) {
      expect(doc.title.startsWith(DEMO_TITLE)).toBe(true);
      expect(doc.footer).toContain(DEMO_TITLE);
      expect(doc.blocks[0]).toMatchObject({ kind: "cover", title: doc.title });
      expect(doc.blocks[1]).toMatchObject({ kind: "callout", text: DEMO_TEXT });
      expect(renderHtml(doc)).toContain("not a real trace");
      const sheet = JSON.stringify(summarySheet(doc).rows);
      expect(sheet).toContain(DEMO_TITLE);
      expect(sheet).toContain("Do not hand it over");
    }
    expect(reportFileName(["OpenChainTrail-report", "x"], "pdf")).toBe("DEMO-OpenChainTrail-report-x.pdf");
  });

  it("a real report carries no such mark", () => {
    expect(JSON.stringify(traceReport(btc, {}, when))).not.toContain("DEMO");
    expect(reportFileName(["OpenChainTrail-report", "x"], "pdf")).toBe("OpenChainTrail-report-x.pdf");
    expect(finishReport("T", when, null, [], false).title).toBe("T");
  });
});

describe("a check that could check nothing", () => {
  it("is said as not checked, never as partly checked with nothing wrong", () => {
    expect(verdict(nothing).kind).toBe("nothing");
    // In the demo the title itself says why: under the Story its sentence is a press away.
    expect(verdict(nothing, true).title).toBe("Not checked: no fact could be checked in the demo");
    // And a check of less than every fact says of which.
    expect(verdict({ ...nothing, scope: "answer" }, true).title).toBe("Not checked: no fact behind the answer could be checked in the demo");
    expect(verdict({ ...nothing, scope: "payment" }, false).title).toBe("Not checked: no fact of the payment and the address paid could be checked");
    expect(verdict(nothing, false).title).toBe("Not checked: no fact could be checked");
    expect(verdict({ ...nothing, gaps: [], findings: [{ severity: "unverified", subject: "a", detail: "no answer" }] } as Verification).kind).toBe("nothing");
    expect(verdict({ ...nothing, transactions: { ...zero, checked: 1, agreed: 1 } }).kind).toBe("incomplete");
    expect(factsFigure({ verification: nothing }).value).toBe("Not checked");
    const entry = (confirmed?: number) =>
      verificationRecord({ at: 5, kind: "facts_verified", subject: "trace:t1", text: "", data: { passed: false, confirmed, wrong: 0, unverified: 2, gaps: 0, verified_at: 5 } } as never);
    const r = entry(0)!;
    expect(r.outcome).toBe("nothing");
    expect(factsFigure({ recorded: r }).value).toBe("Not checked");
    // An entry written before the count was kept is read as it was.
    expect(entry()!.outcome).toBe("incomplete");
  });
});

describe("the short report's two pages", () => {
  it("keep every step of the main route with all four details filled in, in the demo too", async () => {
    const about = {
      name: "Jane Example",
      reference: "Case 2026-001234",
      own_address: "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh",
      what_happened:
        "On 8 May 2021 a ransom of 75 bitcoin was paid from this address after our systems were locked. We were told the files would be unlocked once the payment arrived. We want to know where the money went.",
    };
    for (const demo of [false, true]) {
      if (demo) vi.stubGlobal("window", { location: { search: "?mock=1" } });
      const made = await shortPdf(btc, { about }, when);
      // The route has three steps: a fit of fewer says "2 more steps…: in the full report".
      expect(made.pages).toBe(2);
      expect(made.steps).toBeGreaterThanOrEqual(3);
    }
  }, 120_000);
  it("hold the notes beside the answer too, the route's picture kept where there was room for it before them", async () => {
    const about = {
      name: "Alex Example",
      reference: "2026-000123",
      own_address: "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
      what_happened:
        "I was contacted on a chat app by someone who said they could help me invest. They sent me a link to a website that looked like an exchange. I paid the address it showed, and when I asked for my money back I was told to pay a fee first.",
    };
    const [{ default: chain }, { default: inPart }] = await Promise.all([import("../../fixtures/btc_trace_payout_chain.json"), import("../../fixtures/tron_trace_in_part.json")]);
    const made = await shortPdf(chain as never, { about }, when);
    expect([made.pages, made.steps > 0]).toEqual([2, true]);
    expect((await shortPdf(inPart as never, { about: { ...about, own_address: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" }, freeze: "not_read" }, when)).pages).toBe(2);
  }, 240_000);
  it("draw steps of a long route before the table of services, where both do not fit", async () => {
    const { default: sdny } = await import("../../fixtures/tron_trace_sdny.json");
    const about = {
      name: "Jane Example",
      reference: "Case 2026-001234",
      own_address: "TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d",
      what_happened:
        "On 8 May 2021 a ransom of 75 bitcoin was paid from this address after our systems were locked. We were told the files would be unlocked once the payment arrived. We want to know where the money went.",
    };
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    const made = await shortPdf(sdny as never, { about }, when);
    // The route in words alone ("in 4 steps. The full report pictures each step") shows no amount.
    expect(made.pages).toBe(2);
    expect(made.steps).toBeGreaterThanOrEqual(2);
  }, 120_000);
  it("hold a trace with every caution a report can carry: details, a freeze note, a look-alike address", async () => {
    const { default: eth } = await import("../../fixtures/synthetic-eth_trace_forward.json");
    const about = {
      name: "Jane Example",
      reference: "Case 2026-001234",
      own_address: "0x57efff6c3ef1891662c04adfd0fb92aeda736456",
      what_happened:
        "On 8 May 2021 a ransom of 75 bitcoin was paid from this address after our systems were locked. We were told the files would be unlocked once the payment arrived. We want to know where the money went.",
    };
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    // The closing guide in its short form is the last thing given up: it made three pages.
    const made = await shortPdf(eth as never, { about, freeze: "not_read" }, when);
    expect(made.pages).toBe(2);
  }, 120_000);
  it("keep both outcomes of the answer on page one, one of them nearly nothing, with all four details", async () => {
    const { default: ten } = await import("../../fixtures/eth_trace_exchange10.json");
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    const about = { name: "Alex Sample", reference: "REF-ETH-001", own_address: ten.report.seed_to.value, what_happened: "I sent USDT to a fake broker on Ethereum." };
    const freeze = { address: ten.report.seed_to.value, symbol: "USDT", decimals: 6, issuer: "Tether", amount: null, state: "unknown", readAt: 1_797_256_800, source: "demo" };
    // The 0.05% stood alone on top of page two.
    const made = await shortPdf(ten as never, { about, freeze: freeze as never }, when);
    expect(made).toMatchObject({ pages: 2, answerPage: 1 });
  }, 120_000);
  it("keep a busy address paid, a freeze note and a look-alike on two pages, and a small graph in the demo", async () => {
    const { default: eth } = await import("../../fixtures/synthetic-eth_trace_forward.json");
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    const claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: ["address has 2002 transactions (busy wallet)"] };
    const busy = { ...eth, busy_start: { address: eth.report.seed_to.value, tx_count: 2002, token_transfer_count: 1874, claim } };
    expect((await shortPdf(busy as never, {}, when)).pages).toBe(2);
    // The person's own payment, its token still freezable: the route drawn, not told in one line over an empty foot.
    expect(await shortPdf(eth as never, { freeze: "not_read" }, when)).toMatchObject({ pages: 2, answerPage: 1 });
    // Before: a third of the second page stood empty and the graph was left out.
    expect((await shortPdf(stopped as never, {}, when)).picture).not.toBe("none");
    // The same of the example as it is recorded now, its four steps kept.
    const now = await shortPdf(btc, {}, when);
    expect(now.picture).not.toBe("none");
    expect(now.steps).toBeGreaterThanOrEqual(4);
  }, 120_000);
  it("keep what is urgent on page one, the answer whole, the named exchange in the table and the check's box, at a busy address too", async () => {
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    const { default: forward } = await import("../../fixtures/synthetic-tron_trace_forward.json");
    const to = forward.report.seed_to.value;
    const claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: ["address has 2002 transactions (busy wallet)"] };
    const busy = { ...forward, busy_start: { address: to, tx_count: 2002, token_transfer_count: 1874, claim } };
    const freeze = { address: to, symbol: "USDT", decimals: 6, issuer: "Tether", amount: 21_836_000_000n, state: "not_frozen", readAt: 1_797_256_800, source: "api.trongrid.io" } as const;
    for (const v of [forward, busy]) {
      const made = await shortPdf(v as never, { freeze }, when);
      expect(made).toMatchObject({ pages: 2, answerPage: 1 });
      expect(made.services).toBeGreaterThanOrEqual(2);
      const { blocks } = shortReport(v as never, { freeze }, when, { steps: made.steps, services: made.services });
      const at = (f: (b: (typeof blocks)[number]) => boolean) => blocks.findIndex(f);
      const freezeAt = at((b) => b.kind === "callout" && b.text.startsWith("Tether can freeze"));
      expect(freezeAt).toBeGreaterThan(0);
      // The answer is on page one uncut, so what stands before it is too.
      expect(freezeAt).toBeLessThan(at((b) => b.kind === "answer"));
      expect(blocks.some((b) => b.kind === "place" && b.title.startsWith("Example Exchange"))).toBe(true);
      // With the answer, on page one: never the last of the cautions.
      expect(at((b) => b.kind === "text" && b.text.startsWith("Were the facts checked?"))).toBe(at((b) => b.kind === "answer") + 1);
    }
    // With no room for the wide table, the services are still rows, the address paid above them.
    const words = JSON.stringify(shortReport(busy as never, { freeze }, when, { steps: 0, services: 0 }).blocks);
    expect(words).toContain("Example Exchange (exchange)");
  }, 120_000);
  it("starts the answer on page one where the look past a sweep is said too, details typed or skipped (ADR-0145)", async () => {
    vi.stubGlobal("window", { location: { search: "?mock=1" } });
    const { default: forward } = await import("../../fixtures/synthetic-tron_trace_forward.json");
    const to = forward.report.seed_to.value;
    const freeze = { address: to, symbol: "USDT", decimals: 6, issuer: "Tether", amount: 21_836_000_000n, state: "not_frozen", readAt: 1_797_256_800, source: "api.trongrid.io" } as const;
    const about = { name: "Ana Test", reference: "REF-77", own_address: "TWjU8fMH748gdQdWXNduQHkuLmK1wqHyqY", what_happened: "A person on the phone deceived me." };
    const look = {
      address: null,
      at: { address: "TMLSo2fQ4mjHtLkeyqdAps7fWymL1M8LwG", share: "39.98%" },
      text: "The payment into the deposit address was paid on 5 minutes after it arrived to several places, among them an address labelled Example Exchange (exchange) (60.00%). This says who was paid, not who runs the deposit address: no one party took nearly all of it, as a sweep into a service's own wallet would show, and a service paying its customers looks like this. The service stays unnamed here; the service's own records may still identify it.",
    };
    for (const typed of [about, undefined]) {
      const made = await shortPdf(forward as never, { about: typed, freeze, look } as never, when);
      expect(made).toMatchObject({ pages: 2, answerPage: 1 });
    }
    for (const { blocks } of [shortReport(forward as never, { look } as never, when), traceReport(forward as never, { look } as never, when)]) {
      const said = blocks.findIndex((b) => b.kind === "text" && b.text.startsWith("One step further past"));
      expect(said).toBeGreaterThan(blocks.findIndex((b) => b.kind === "answer"));
    }
  }, 120_000);
  it("does not tell a demo's reader to check the facts and hand it over", () => {
    const real = shortFacts(toTrace(btc as never), {}, false);
    const demo = shortFacts(toTrace(btc as never), {}, true);
    expect(real.text).toMatch(/Hand it over now; one checked with “Verify facts” can follow/);
    expect(demo.line).toBe("Were the facts checked? Not checked.");
    expect(demo.text).not.toMatch(/Verify facts|handing/);
  });
  it("say who to ask before the route, and take the graph only where it can be read", async () => {
    const heads = shortReport(tron, {}, when).blocks.flatMap((b) => (b.kind === "heading" ? [b.text.replace(/: .+$/, "")] : []));
    expect(heads.indexOf("Who to ask")).toBeLessThan(heads.indexOf("How the largest part got there"));
    expect(heads.indexOf("Who to ask")).toBeGreaterThan(0);
    expect(shortReport(btc, {}, when, undefined, "last").blocks.filter((b) => b.kind === "graph")).toHaveLength(1);
    expect(shortReport(btc, {}, when).blocks.filter((b) => b.kind === "graph")).toHaveLength(0);
    expect(graphInline({ width: 400, height: 200 } as never)).toBe(true);
    expect(graphInline({ width: 4000, height: 200 } as never)).toBe(false);
    for (const v of [btc, tron]) expect((await shortPdf(v, {}, when)).pages).toBeLessThanOrEqual(2);
  }, 60_000);
});
