// "Report to hand over" (ADR-0089): the short report, its facts checked first.
import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import { HandoverReports, SAVE_NOW_AFTER, saveNowFirst, handoverText } from "./handoverReport";
import { verdict } from "./verification";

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
    expect(handoverText(r.state("k"))).toBe(`Saved copy 1. The report prints the check of its facts: ${verdict(checked).title}.`);
  });

  it("checks first and saves when the check ends; it can be saved before, then again after", async () => {
    const r = new HandoverReports();
    const s = saver();
    const p = pending();
    r.run("k", { done: () => null, start: () => p.result }, s.save);
    expect(r.state("k")).toEqual({ kind: "checking", quick: false, early: null });
    expect(handoverText(r.state("k"))).toMatch(/^Checking the facts first/);
    // Pressing again while it waits starts nothing more.
    r.run("k", { done: () => null, start: () => p.result }, s.save);
    await r.saveUnchecked("k", s.save);
    expect(s.saved).toEqual([null]);
    expect(handoverText(r.state("k"))).toMatch(/^Saved copy 1\. That copy says its facts were not checked/);
    p.end(checked);
    await settle();
    await settle();
    expect(s.saved).toEqual([null, checked]);
    expect(r.state("k")).toMatchObject({ kind: "saved", where: "Saved copy 2.", early: { where: "Saved copy 1.", quick: null } });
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
    expect(handoverText(r.state("stopped"))).toMatch(/the check of the facts did not finish \(stopped\); the report was not saved again/);
  });
});

// ADR-0093 point 5: the check of the answer only of the answer's facts first, its result said as soon as it
// is in and never as the full check; then the full check, and the report again.
describe("the report to hand over with a check of the answer only first", () => {
  const quick: Verification = { ...checked, chain: "tron", sources: ["tronscan"], scope: "answer" };
  const full: Verification = { ...checked, chain: "tron", sources: ["tronscan"] };

  /** A check whose two parts end when told to, and what was started, in order. */
  function twoPart() {
    const q = pending();
    const f = pending();
    const started: string[] = [];
    return {
      q,
      f,
      started,
      check: {
        done: () => null,
        quick: () => (started.push("quick"), q.result),
        start: () => (started.push("full"), f.result),
      },
    };
  }

  it("saves with the quick result as soon as it is in, then starts the full check and saves again", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", c.check, s.save);
    // One check at a time: the full one is not started beside the quick one.
    expect(c.started).toEqual(["quick"]);
    expect(r.state("k")).toEqual({ kind: "checking", quick: true, early: null });
    expect(handoverText(r.state("k"))).toMatch(/^Checking the facts behind the answer first; the report is saved when that ends\. Then every fact is checked/);
    c.q.end(quick);
    await settle();
    await settle();
    expect(s.saved).toEqual([quick]);
    expect(c.started).toEqual(["quick", "full"]);
    expect(r.state("k")).toEqual({ kind: "checking", quick: false, early: { where: "Saved copy 1.", quick: verdict(quick).title } });
    const waiting = handoverText(r.state("k"))!;
    expect(waiting).toBe(
      `Saved copy 1. In that copy only the facts behind the answer were checked (${verdict(quick).title}), not every fact the trace read. Every fact is being checked now: when it ends, the report is saved again with its result.`,
    );
    c.f.end(full);
    await settle();
    await settle();
    expect(s.saved).toEqual([quick, full]);
    expect(handoverText(r.state("k"))).toBe(`Saved copy 2. The report prints the check of its facts: ${verdict(full).title}.`);
  });

  it("never says a check of the answer only's copy as checked in full, whatever its verdict", async () => {
    const gap: Verification = { ...quick, gaps: ["demo"] };
    const wrong: Verification = { ...quick, findings: [{ severity: "mismatch", subject: "x", detail: "y" } as Verification["findings"][number]] };
    for (const v of [quick, gap, wrong]) {
      const r = new HandoverReports();
      const c = twoPart();
      r.run("k", c.check, saver().save);
      c.q.end(v);
      await settle();
      await settle();
      const said = handoverText(r.state("k"))!;
      expect(said).toContain("In that copy only the facts behind the answer were checked");
      expect(said).toContain(verdict(v).title);
      expect(said).not.toContain("The report prints the check of its facts");
      expect(r.state("k")).toMatchObject({ kind: "checking", quick: false });
    }
  });

  it("goes on to the full check where the quick one does not finish", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", c.check, s.save);
    c.q.fail(new Error("stopped"));
    await settle();
    expect(c.started).toEqual(["quick", "full"]);
    expect(s.saved).toEqual([]);
    expect(r.state("k")).toEqual({ kind: "checking", quick: false, early: null });
    c.f.end(full);
    await settle();
    await settle();
    expect(s.saved).toEqual([full]);
  });

  it("takes a result that is a full check's as the full check: one report", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", c.check, s.save);
    // No scope on the result: every fact was checked.
    c.q.end(checked);
    await settle();
    await settle();
    expect(c.started).toEqual(["quick"]);
    expect(s.saved).toEqual([checked]);
    expect(handoverText(r.state("k"))).toBe(`Saved copy 1. The report prints the check of its facts: ${verdict(checked).title}.`);
  });

  it("starts the full check alone where no quick one is to run first", async () => {
    const r = new HandoverReports();
    const c = twoPart();
    r.run("k", { ...c.check, quick: () => null }, saver().save);
    expect(c.started).toEqual(["full"]);
    expect(r.state("k")).toEqual({ kind: "checking", quick: false, early: null });
  });

  it("saves with a quick result already shown, then checks in full", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", { ...c.check, done: () => quick }, s.save);
    await settle();
    await settle();
    expect(s.saved).toEqual([quick]);
    expect(c.started).toEqual(["full"]);
    expect(r.state("k")).toMatchObject({ kind: "checking", quick: false, early: { quick: verdict(quick).title } });
  });

  it("told not to save again, starts no full check; an unchecked copy can be saved while the quick one runs", async () => {
    const r = new HandoverReports();
    const s = saver();
    const c = twoPart();
    r.run("k", c.check, s.save);
    await r.saveUnchecked("k", s.save);
    expect(handoverText(r.state("k"))).toMatch(/^Saved copy 1\. That copy says its facts were not checked\. The check of the facts behind the answer goes on/);
    r.forget("k");
    c.q.end(quick);
    await settle();
    await settle();
    expect(s.saved).toEqual([null]);
    expect(c.started).toEqual(["quick"]);
    expect(r.state("k")).toEqual({ kind: "idle" });
  });

  it("says so where the full check cannot start after the quick copy", async () => {
    const r = new HandoverReports();
    const s = saver();
    const q = pending();
    r.run("k", {
      done: () => null,
      quick: () => q.result,
      start: () => {
        throw new Error("three checks and traces are running");
      },
    }, s.save);
    q.end(quick);
    await settle();
    await settle();
    expect(s.saved).toEqual([quick]);
    expect(handoverText(r.state("k"))).toBe(
      `Saved copy 1. In that copy only the facts behind the answer were checked (${verdict(quick).title}), not every fact the trace read. The report to hand over: the check of every fact did not start (three checks and traces are running); the report was not saved again.`,
    );
    // Pressed again: it starts over.
    const c = twoPart();
    r.run("k", c.check, s.save);
    expect(c.started).toEqual(["quick"]);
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
