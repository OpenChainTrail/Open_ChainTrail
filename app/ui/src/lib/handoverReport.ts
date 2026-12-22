// "Report to hand over" (ADR-0089): the one report a victim is told to hand over, the short
// report (`lib/reportShort.ts`), saved with its facts checked. An outside review saw a victim
// face eight save buttons, two of them PDFs, with nothing saying which one to hand over.
//
// One press checks the trace's facts first, then saves the short report with the check's result
// printed. The check runs as any check does, through `lib/tasks.ts`: listed at the bottom of
// every page, it goes on when the page is left, and the report is saved when it ends wherever
// the person is (this store holds the wait, not the page). A check can take long (a busy Tron
// trace's, an hour or more), so the report can be saved at once, unchecked, while it runs; it
// then says its facts were not checked, and the checked one follows when the check ends.
//
// The check is whatever the board gives (`ReportCheck`). Where it gives a check of the answer only too
// (ADR-0093 point 5: only the facts the answer rests on; minutes where the full check of a busy
// trace takes an hour), that one runs first and the report is saved with its result as soon as
// it is in, said as what it is: a check of the answer only, never the full one. The full check then starts,
// one after the other (never both at once: they ask the same hosts), and the report is saved
// again with its result.

import type { Verification } from "../api/types";
import { verdict } from "./verification";

/** The check a report waits for. */
export interface ReportCheck {
  /** The result of a check already finished for this trace, or null. */
  done: () => Verification | null;
  /** Starts the full check, or joins the one running for this trace, and gives its result; null
   * when the trace kept no record of its facts to check. May throw (too much running). */
  start: () => Promise<Verification> | null;
  /** Starts the check of the answer only of the answer's facts, to run before the full one; null where
   * there is none to run first (the full check is running already, it is little more work, or
   * there is nothing to check). May throw. */
  quick?: () => Promise<Verification> | null;
}

/** Saves the report, with the check's result or none ("not checked"); resolves to where it went. */
export type SaveReport = (checked: Verification | null) => Promise<string>;

/** A copy saved before the full check ended: where it went, and the check of the answer only's verdict it
 * prints (null: that copy says its facts were not checked). */
export interface Early {
  where: string;
  quick: string | null;
}

export type HandoverState =
  | { kind: "idle" }
  /** Waiting for a check to end: the quick one (`quick`), else the full one. */
  | { kind: "checking"; quick: boolean; early: Early | null }
  | { kind: "saving"; early: Early | null }
  /** Saved: where it went, and the full check's verdict in its own words (null: not checked, `why`). */
  | { kind: "saved"; where: string; verdict: string | null; why: string | null; early: Early | null }
  | { kind: "failed"; reason: string; early: Early | null };

const IDLE: HandoverState = { kind: "idle" };

function reasonOf(e: unknown): string {
  if (e && typeof e === "object" && "message" in e && typeof (e as { message: unknown }).message === "string") return (e as { message: string }).message;
  return String(e);
}

/** The reports being made, by the trace's check key: a page that comes back finds how its report
 * is getting on, and the report is saved even when no page shows it. */
export class HandoverReports {
  private states = new Map<string, HandoverState>();
  private listeners = new Set<() => void>();
  /** The save to make when each check ends (dropped by `forget`). */
  private saves = new Map<string, SaveReport>();

  state = (key: string): HandoverState => this.states.get(key) ?? IDLE;

  subscribe = (l: () => void): (() => void) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };

  private set(key: string, s: HandoverState) {
    this.states.set(key, s);
    this.listeners.forEach((l) => l());
  }

  /** Checks the facts and saves the report when the check ends; at once where a check is done
   * already or there is nothing to check. With a check of the answer only: that one first, the report saved
   * with its result, then the full check and the report again. */
  run(key: string, check: ReportCheck, save: SaveReport): void {
    const cur = this.state(key);
    if (cur.kind === "checking" || cur.kind === "saving") return;
    const done = check.done();
    if (done && done.scope !== "answer") return void this.saveNow(key, save, done, null, null);
    // A check of the answer only already shown: the report with it at once, then the full check.
    if (done) {
      this.saves.set(key, save);
      return void this.afterQuick(key, check, done);
    }
    let quick: Promise<Verification> | null;
    try {
      quick = check.quick?.() ?? null;
    } catch (e) {
      return this.set(key, { kind: "failed", reason: reasonOf(e), early: null });
    }
    if (!quick) return this.full(key, check, save, null);
    this.saves.set(key, save);
    this.set(key, { kind: "checking", quick: true, early: null });
    quick.then(
      (v) => void this.afterQuick(key, check, v),
      // The check of the answer only did not finish: the full one is the check the report waits for.
      () => {
        const s = this.saves.get(key);
        if (s) this.full(key, check, s, this.earlyOf(key));
      },
    );
  }

  /** The check of the answer only ended: the report with its result, then the full check. */
  private async afterQuick(key: string, check: ReportCheck, v: Verification): Promise<void> {
    const save = this.saves.get(key);
    if (!save) return;
    // A result without the check of the answer only's scope is a full check's: the report with it, once.
    if (v.scope !== "answer") {
      this.saves.delete(key);
      return this.saveNow(key, save, v, null, this.earlyOf(key));
    }
    this.set(key, { kind: "saving", early: this.earlyOf(key) });
    let early: Early;
    try {
      early = { where: await save(v), quick: verdict(v).title };
    } catch (e) {
      early = { where: `Not saved: ${reasonOf(e)}.`, quick: verdict(v).title };
    }
    // Told meanwhile not to save again: the quick copy is the report, nothing more is started.
    if (!this.saves.has(key)) return;
    this.full(key, check, save, early);
  }

  /** Starts the full check and saves the report when it ends. */
  private full(key: string, check: ReportCheck, save: SaveReport, early: Early | null): void {
    let started: Promise<Verification> | null;
    try {
      started = check.start();
    } catch (e) {
      this.saves.delete(key);
      return this.set(key, { kind: "failed", reason: early ? `the check of every fact did not start (${reasonOf(e)}); the report was not saved again` : reasonOf(e), early });
    }
    if (!started) {
      this.saves.delete(key);
      if (early) return this.set(key, { kind: "failed", reason: "the check of every fact could not start; the report was not saved again", early });
      return void this.saveNow(key, save, null, "this trace kept no record of the facts it read (it was saved before ChainTrail kept them): trace it again to check them", null);
    }
    this.saves.set(key, save);
    this.set(key, { kind: "checking", quick: false, early });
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
    if (now.kind === "checking" || now.kind === "saving") this.set(key, { ...now, early: { where, quick: null } });
  }

  /** Stops waiting: the check goes on (it is listed with the others), no report is saved when it ends. */
  forget(key: string): void {
    this.saves.delete(key);
    this.set(key, IDLE);
  }

  private earlyOf(key: string): Early | null {
    const s = this.state(key);
    return s.kind === "idle" ? null : s.early;
  }

  private async saveNow(key: string, save: SaveReport, checked: Verification | null, why: string | null, early: Early | null): Promise<void> {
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
export const handoverReports = new HandoverReports();

/** After this long a report still waiting for its check offers "Save it now" first. */
export const SAVE_NOW_AFTER = 60_000;

/** Whether the check a report waits for has run so long that saving without it comes first. */
export function saveNowFirst(started: number | null, now: number): boolean {
  return started !== null && now - started >= SAVE_NOW_AFTER;
}

const NOTHING_TITLE = "Not checked";

/** What is said of a copy saved before the full check ended: never more than it prints. */
function earlyText(e: Early): string {
  // A quick check that confirmed nothing checked nothing: the copy says so, and so does this line.
  if (e.quick?.startsWith(NOTHING_TITLE)) return `${e.where} That copy says its facts were not checked: the quick check of the answer's facts could confirm none.`;
  return e.quick
    ? `${e.where} In that copy only the facts behind the answer were checked (${e.quick}), not every fact the trace read.`
    : `${e.where} That copy says its facts were not checked.`;
}

/** What the report's line says, in words. */
export function handoverText(s: HandoverState): string | null {
  switch (s.kind) {
    case "idle":
      return null;
    case "checking":
      if (s.quick)
        return s.early
          ? `${earlyText(s.early)} The check of the facts behind the answer goes on: when it ends, the report is saved again with its result, then every fact is checked.`
          : "Checking the facts behind the answer first; the report is saved when that ends. Then every fact is checked, and the report is saved again.";
      return s.early
        ? `${earlyText(s.early)} ${s.early.quick ? "Every fact is being checked now" : "The check goes on"}: when it ends, the report is saved again with its result.`
        : "Checking the facts first; the report is saved when the check ends.";
    case "saving":
      return "Saving the report…";
    case "saved":
      return s.verdict
        ? `${s.where} The report prints the check of its facts: ${s.verdict}.`
        : `${s.where} Its facts were not checked${s.why ? `: ${s.why}` : ""}.`;
    case "failed":
      return `${s.early ? `${earlyText(s.early)} ` : ""}The report to hand over: ${s.reason}.`;
  }
}

/** What the action says about itself. */
export const HANDOVER_TITLE =
  "The report to hand over: two pages with the answer, the main route and who to ask for records. Its facts are checked first, and it can be saved without waiting";
