// "Report for the police" (ADR-0089): the short report, its facts checked first.
import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import { PoliceReports, policeText } from "./policeReport";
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

describe("the report for the police", () => {
  it("saves at once, with the result, where the facts were checked already", async () => {
    const r = new PoliceReports();
    const s = saver();
    r.run("k", { done: () => checked, start: () => null }, s.save);
    await settle();
    expect(s.saved).toEqual([checked]);
    expect(r.state("k")).toMatchObject({ kind: "saved", verdict: verdict(checked).title });
    expect(policeText(r.state("k"))).toBe(`Saved copy 1. The report prints the check of its facts: ${verdict(checked).title}.`);
  });

  it("checks first and saves when the check ends; it can be saved before, then again after", async () => {
    const r = new PoliceReports();
    const s = saver();
    const p = pending();
    r.run("k", { done: () => null, start: () => p.result }, s.save);
    expect(r.state("k")).toEqual({ kind: "checking", early: null });
    expect(policeText(r.state("k"))).toMatch(/^Checking the facts first/);
    // Pressing again while it waits starts nothing more.
    r.run("k", { done: () => null, start: () => p.result }, s.save);
    await r.saveUnchecked("k", s.save);
    expect(s.saved).toEqual([null]);
    expect(policeText(r.state("k"))).toMatch(/^Saved copy 1\. That copy says its facts were not checked/);
    p.end(checked);
    await settle();
    await settle();
    expect(s.saved).toEqual([null, checked]);
    expect(r.state("k")).toMatchObject({ kind: "saved", where: "Saved copy 2.", early: "Saved copy 1." });
  });

  it("saves nothing when told not to, and the check goes on", async () => {
    const r = new PoliceReports();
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
    const r = new PoliceReports();
    const s = saver();
    r.run("old", { done: () => null, start: () => null }, s.save);
    await settle();
    expect(s.saved).toEqual([null]);
    expect(policeText(r.state("old"))).toMatch(/Its facts were not checked: this trace kept no record of the facts it read/);
    r.run("busy", {
      done: () => null,
      start: () => {
        throw new Error("three checks and traces are running");
      },
    }, s.save);
    expect(policeText(r.state("busy"))).toBe("The report for the police: three checks and traces are running.");
    const p = pending();
    r.run("stopped", { done: () => null, start: () => p.result }, s.save);
    p.fail(new Error("stopped"));
    await settle();
    expect(policeText(r.state("stopped"))).toMatch(/the check of the facts did not finish \(stopped\); the report was not saved again/);
  });
});
