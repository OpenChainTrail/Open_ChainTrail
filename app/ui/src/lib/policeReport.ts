// "Report for the police" (ADR-0089): the one report a victim is told to hand over, the short
// report (`lib/reportShort.ts`), saved with its facts checked. An outside review saw a victim
// face eight save buttons, two of them PDFs, with nothing saying which one the police want.
//
// One press checks the trace's facts first, then saves the short report with the check's result
// printed. The check runs as any check does, through `lib/tasks.ts`: listed at the bottom of
// every page, it goes on when the page is left, and the report is saved when it ends wherever
// the person is (this store holds the wait, not the page). A check can take long (a busy Tron
// trace's, an hour or more), so the report can be saved at once, unchecked, while it runs; it
// then says its facts were not checked, and the checked one follows when the check ends.
//
// The check is whatever the board gives (`ReportCheck`): today "Verify facts" in full. A quicker
// check of the facts the answer rests on can be given in its place without changing this file.

import type { Verification } from "../api/types";
import { verdict } from "./verification";

/** The check a report waits for. */
export interface ReportCheck {
  /** The result of a check already finished for this trace, or null. */
  done: () => Verification | null;
  /** Starts the check, or joins the one running for this trace, and gives its result; null
   * when the trace kept no record of its facts to check. May throw (too much running). */
  start: () => Promise<Verification> | null;
}

/** Saves the report, with the check's result or none ("not checked"); resolves to where it went. */
export type SaveReport = (checked: Verification | null) => Promise<string>;

export type PoliceState =
  | { kind: "idle" }
  /** Waiting for the check to end; `early`: where an unchecked copy was saved meanwhile. */
  | { kind: "checking"; early: string | null }
  | { kind: "saving"; early: string | null }
  /** Saved: where it went, and the check's verdict in its own words (null: not checked, `why`). */
  | { kind: "saved"; where: string; verdict: string | null; why: string | null; early: string | null }
  | { kind: "failed"; reason: string; early: string | null };

const IDLE: PoliceState = { kind: "idle" };

function reasonOf(e: unknown): string {
  if (e && typeof e === "object" && "message" in e && typeof (e as { message: unknown }).message === "string") return (e as { message: string }).message;
  return String(e);
}

/** The reports being made, by the trace's check key: a page that comes back finds how its report
 * is getting on, and the report is saved even when no page shows it. */
export class PoliceReports {
  private states = new Map<string, PoliceState>();
  private listeners = new Set<() => void>();
  /** The save to make when each check ends (dropped by `forget`). */
  private saves = new Map<string, SaveReport>();

  state = (key: string): PoliceState => this.states.get(key) ?? IDLE;

  subscribe = (l: () => void): (() => void) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };

  private set(key: string, s: PoliceState) {
    this.states.set(key, s);
    this.listeners.forEach((l) => l());
  }

  /** Checks the facts and saves the report when the check ends; at once where a check is done
   * already or there is nothing to check. */
  run(key: string, check: ReportCheck, save: SaveReport): void {
    const cur = this.state(key);
    if (cur.kind === "checking" || cur.kind === "saving") return;
    const done = check.done();
    if (done) return void this.saveNow(key, save, done, null, null);
    let started: Promise<Verification> | null;
    try {
      started = check.start();
    } catch (e) {
      return this.set(key, { kind: "failed", reason: reasonOf(e), early: null });
    }
    if (!started)
      return void this.saveNow(key, save, null, "this trace kept no record of the facts it read (it was saved before ChainTrail kept them): trace it again to check them", null);
    this.saves.set(key, save);
    this.set(key, { kind: "checking", early: null });
    started.then(
      (v) => {
        const s = this.saves.get(key);
        this.saves.delete(key);
        const early = this.earlyOf(key);
        if (s) void this.saveNow(key, s, v, null, early);
        else this.set(key, IDLE);
      },
      (e: unknown) => {
        const s = this.saves.get(key);
        this.saves.delete(key);
        if (s) this.set(key, { kind: "failed", reason: `the check of the facts did not finish (${reasonOf(e)}); the report was not saved again`, early: this.earlyOf(key) });
      },
    );
  }

  /** Saves the report now, unchecked, while the check goes on: the checked one follows. */
  async saveUnchecked(key: string, save: SaveReport): Promise<void> {
    const cur = this.state(key);
    if (cur.kind !== "checking") return;
    let where: string;
    try {
      where = await save(null);
    } catch (e) {
      where = `Not saved: ${reasonOf(e)}`;
    }
    // The check may have ended meanwhile.
    const now = this.state(key);
    if (now.kind === "checking" || now.kind === "saving") this.set(key, { ...now, early: where });
  }

  /** Stops waiting: the check goes on (it is listed with the others), no report is saved when it ends. */
  forget(key: string): void {
    this.saves.delete(key);
    this.set(key, IDLE);
  }

  private earlyOf(key: string): string | null {
    const s = this.state(key);
    return s.kind === "idle" ? null : s.early;
  }

  private async saveNow(key: string, save: SaveReport, checked: Verification | null, why: string | null, early: string | null): Promise<void> {
    this.set(key, { kind: "saving", early });
    try {
      const where = await save(checked);
      this.set(key, { kind: "saved", where, verdict: checked ? verdict(checked).title : null, why, early });
    } catch (e) {
      this.set(key, { kind: "failed", reason: `the report was not saved (${reasonOf(e)})`, early });
    }
  }
}

/** The window's reports. */
export const policeReports = new PoliceReports();

/** What the report's line says, in words. */
export function policeText(s: PoliceState): string | null {
  switch (s.kind) {
    case "idle":
      return null;
    case "checking":
      return s.early
        ? `${s.early} That copy says its facts were not checked. The check goes on: when it ends, the report is saved again with its result.`
        : "Checking the facts first; the report is saved when the check ends. It goes on if you leave this page.";
    case "saving":
      return "Saving the report…";
    case "saved":
      return s.verdict
        ? `${s.where} The report prints the check of its facts: ${s.verdict}.`
        : `${s.where} Its facts were not checked${s.why ? `: ${s.why}` : ""}.`;
    case "failed":
      return `${s.early ? `${s.early} ` : ""}The report for the police: ${s.reason}.`;
  }
}

/** What the action says about itself. */
export const POLICE_TITLE =
  "The report to give the police: two pages with the answer, the main route and who to ask for records. Its facts are checked first, and it can be saved without waiting";
