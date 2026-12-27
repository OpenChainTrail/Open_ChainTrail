// "Report to hand over" (ADR-0089): the short report, its facts checked first.
import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import { ASK_OVER, HandoverReports, SAVE_NOW_AFTER, saveNowFirst, handoverText } from "./handoverReport";
import { formatUtc } from "./format";
import { sinceReport, verdict } from "./verification";

const zero = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
const checked: Verification = {
  chain: "bitcoin",
  sources: ["mempool.space", "blockstream.info"],
  verified_at: 1_796_000_000,
  trace_tip: 978_248,
  transactions: { ...zero, checked: 3, proved: 3 },
  spends: zero,
  addresses: zero,
  findings: [],
  gaps: [],
};

/** A check that ends when told to. */
function pending() {
  let end!: (v: Verification) => void;
  let fail!: (e: unknown) => void;
  const result = new Promise<Verification>((res, rej) => {
    end = res;
    fail = rej;
  });
  return { result, end, fail };
}

/** A save that records what it was given. */
function saver() {
  const saved: (Verification | null)[] = [];
  return { saved, save: async (v: Verification | null) => (saved.push(v), `Saved copy ${saved.length}.`) };
}

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("the report to hand over", () => {
  it("saves at once, with the result, where the facts were checked already", async () => {
    const r = new HandoverReports();
    const s = saver();
    r.run("k", { done: () => checked, start: () => null }, s.save);
    await settle();
    expect(s.saved).toEqual([checked]);
    expect(r.state("k")).toMatchObject({ kind: "saved", verdict: verdict(checked).title });
    // On record already: when it was made is said, and nothing was asked again.
    expect(handoverText(r.state("k"))).toBe(`Saved copy 1. The report prints the check of its facts made ${formatUtc(checked.verified_at)}: ${verdict(checked).title}.`);
  });

  it("checks again only when asked, as wide as the check on record", async () => {
    const r = new HandoverReports();
    const s = saver();
    const asked: string[] = [];
    const later = { ...checked, verified_at: checked.verified_at + 60 };
    const check = (held: Verification) => ({
      done: () => held,
      quick: () => (asked.push("answer"), Promise.resolve(later)),
      start: () => (asked.push("all"), Promise.resolve(later)),
      time: { first: { low: 1, high: 9_000 }, all: { low: 1, high: 9_000 } },
    });
    r.run("k", check(checked), s.save);
    await settle();
    expect(asked).toEqual([]);
    r.run("k", check(checked), s.save, true, true);
    await settle();
    expect(asked).toEqual(["all"]);
    expect(s.saved).toEqual([checked, later]);
    expect(r.state("k")).toMatchObject({ kind: "saved", made: null });
    r.run("k", check({ ...checked, scope: "answer" }), s.save, true, true);
    await settle();
    expect(asked).toEqual(["all", "answer"]);
  });

  it("checks first and saves once, when the check ends", async () => {
    const r = new HandoverReports();
    const s = saver();
    const p = pending();
    const check = { done: () => null, start: () => p.result };
    r.run("k", check, s.save);
    expect(r.state("k")).toEqual({ kind: "checking", quick: false });
    expect(handoverText(r.state("k"))).toMatch(/^Checking the facts first/);
    // Pressing again while it waits starts nothing more.
    r.run("k", check, s.save);
    p.end(checked);
    await settle();
    await settle();
    expect(s.saved).toEqual([checked]);
    expect(r.state("k")).toMatchObject({ kind: "saved", where: "Saved copy 1.", all: null });
  });

  it("saved without waiting is one file too: none follows when the check ends", async () => {
    const r = new HandoverReports();
    const s = saver();
    const p = pending();
    const check = { done: () => null, start: () => p.result };
    r.run("k", check, s.save);
    await r.saveUnchecked("k", check, s.save);
    expect(handoverText(r.state("k"))).toBe("Saved copy 1. Its facts were not checked: it was saved without waiting for the check.");
    p.end(checked);
    await settle();
    await settle();
    expect(s.saved).toEqual([null]);
    expect(r.state("k")).toMatchObject({ kind: "saved", where: "Saved copy 1." });
  });

  it("asks before a check of many minutes: nothing starts until the person chooses", async () => {
    const r = new HandoverReports();
    const s = saver();
    let started = 0;
    const p = pending();
    const check = {
      done: () => null,
      start: () => (started++, p.result),
      time: { first: { low: 900, high: 2700 }, all: { low: 900, high: 2700 } },
    };
    r.run("k", check, s.save);
    expect(r.state("k").kind).toBe("asking");
    expect(handoverText(r.state("k"))).toBe(
      "Checking the facts first takes 15 to 50 minutes. The report can also be saved now: it then says its facts were not checked.",
    );
    expect([started, s.saved.length]).toEqual([0, 0]);
    // Now, unchecked: no check runs.
    await r.saveUnchecked("k", check, s.save);
    expect([started, s.saved]).toEqual([0, [null]]);
    // Or after the check.
    r.run("k", check, s.save, true);
    expect(started).toBe(1);
    p.end(checked);
    await settle();
    await settle();
    expect(s.saved).toEqual([null, checked]);
    // A short check is not asked about.
    r.run("short", { ...check, time: { first: { low: 15, high: ASK_OVER }, all: null } }, s.save);
    expect(r.state("short").kind).toBe("checking");
  });

  it("saves nothing when told not to, and the check goes on", async () => {
    const r = new HandoverReports();
    const s = saver();
    const p = pending();
    r.run("k", { done: () => null, start: () => p.result }, s.save);
    r.forget("k");
    p.end(checked);
    await settle();
    expect(s.saved).toEqual([]);
    expect(r.state("k")).toEqual({ kind: "idle" });
  });

  it("says a check that could confirm nothing did not check the report's facts", async () => {
    const r = new HandoverReports();
    const s = saver();
    const nothing = { ...checked, transactions: zero, gaps: ["a source did not answer"] };
    r.run("k", { done: () => nothing, start: () => null }, s.save);
    await settle();
    expect(s.saved).toEqual([nothing]);
    expect(handoverText(r.state("k"))).toBe("Saved copy 1. The report says its facts were not checked: the check could confirm none.");
  });

  it("says why it saved a report unchecked, or did not save one", async () => {
    const r = new HandoverReports();
    const s = saver();
    r.run("old", { done: () => null, start: () => null }, s.save);
    await settle();
    expect(s.saved).toEqual([null]);
    expect(handoverText(r.state("old"))).toMatch(/Its facts were not checked: this trace kept no record of the facts it read/);
    r.run("busy", {
      done: () => null,
      start: () => {
        throw new Error("three checks and traces are running");
      },
    }, s.save);
    expect(handoverText(r.state("busy"))).toBe("The report to hand over: three checks and traces are running.");
    const p = pending();
    r.run("stopped", { done: () => null, start: () => p.result }, s.save);
    p.fail(new Error("stopped"));
    await settle();
    expect(handoverText(r.state("stopped"))).toMatch(/the check of the facts did not finish \(stopped\); no report was saved/);
  });
});

// ADR-0093 point 5: where the check of the answer's facts is much less work it is the one run, and
// the report says it in that check's words. The check of every fact is offered, never started.
describe("the report to hand over with a check of the answer only", () => {
  const quick: Verification = { ...checked, chain: "tron", sources: ["tronscan"], scope: "answer" };
  const time = { first: { low: 15, high: 45 }, all: { low: 900, high: 2700 } };

  function twoPart() {
    const q = pending();
    const started: string[] = [];
    return {
      q,
      started,
      check: { done: () => null, quick: () => (started.push("quick"), q.result), start: () => (started.push("full"), q.result), time },
    };
  }

  it("saves once with its result and starts no full check", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", c.check, s.save);
    expect(r.state("k")).toEqual({ kind: "checking", quick: true });
    expect(handoverText(r.state("k"))).toBe("Checking the facts behind the answer; the report is saved when that ends.");
    c.q.end(quick);
    await settle();
    await settle();
    expect(s.saved).toEqual([quick]);
    expect(c.started).toEqual(["quick"]);
    expect(r.state("k")).toMatchObject({ kind: "saved", verdict: verdict(quick).title, all: "15 to 50 minutes" });
    expect(handoverText(r.state("k"))).toContain("The facts behind the answer: checked, none wrong");
  });

  it("saves with a quick result already shown, and starts nothing", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", { ...c.check, done: () => quick }, s.save);
    await settle();
    expect(s.saved).toEqual([quick]);
    expect(c.started).toEqual([]);
  });

  it("starts the full check where there is no quick one, and offers no other after it", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", { ...c.check, quick: () => null }, s.save);
    expect(c.started).toEqual(["full"]);
    expect(r.state("k")).toEqual({ kind: "checking", quick: false });
    c.q.end(checked);
    await settle();
    await settle();
    expect(r.state("k")).toMatchObject({ kind: "saved", all: null });
  });

  it("says where the check did not finish, and saves nothing", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", c.check, s.save);
    c.q.fail(new Error("no answer"));
    await settle();
    expect(s.saved).toEqual([]);
    expect(r.state("k").kind).toBe("failed");
  });
});

describe("saving without the check", () => {
  it("comes first once the check has run for a minute, not before", () => {
    expect(saveNowFirst(null, 1_000_000)).toBe(false);
    expect(saveNowFirst(1_000, 1_000 + SAVE_NOW_AFTER - 1)).toBe(false);
    expect(saveNowFirst(1_000, 1_000 + SAVE_NOW_AFTER)).toBe(true);
    expect(SAVE_NOW_AFTER).toBe(60_000);
  });
});

describe("a full check that ended after a report with the quick one", () => {
  it("is not offered again, and a new copy is suggested only where it passed", () => {
    expect(sinceReport(null)).toBeNull();
    expect(sinceReport({ ...checked, scope: "answer" })).toBeNull();
    expect(sinceReport(checked)).toBe("passed");
    expect(sinceReport({ ...checked, gaps: ["a source did not answer"] })).toBe("other");
  });
});
