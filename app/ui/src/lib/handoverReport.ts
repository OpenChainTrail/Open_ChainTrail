// "Report to hand over" (ADR-0089): the one report a victim is told to hand over, the short
// report (`lib/reportShort.ts`), saved with its facts checked. Before it, a victim
// faced eight save buttons, two of them PDFs, with nothing saying which one to hand over.
//
// One press gives one file. The trace's facts are checked first and the report is saved with the
// check's result printed. Where checking every fact is much more work than checking those the
// answer rests on (ADR-0093 point 5), only these are checked, or where even that takes minutes the
// payment and the address paid alone, and the report says so in the words of that check; checking every fact stays a button beside the saved report, never something the press
// starts by itself. Where even the first check may take minutes, nothing starts before the person
// has chosen to wait or to save the report unchecked.
//
// The check runs as any check does, through `lib/tasks.ts`: listed at the bottom of every page,
// it goes on when the page is left, and the report is saved when it ends wherever the person is
// (this store holds the wait, not the page). The report can be saved while it runs: it then says
// its facts were not checked, and that is the press's one file.

import type { CheckBand, Verification } from "../api/types";
import { formatUtc } from "./format";
import { bandText, checksAll, verdict } from "./verification";

/** The check a report waits for. */
export interface ReportCheck {
  /** The result of a check already finished for this trace, or null. */
  done: () => Verification | null;
  /** Starts the full check, or joins the one running for this trace, and gives its result; null
   * when the trace kept no record of its facts to check. May throw (too much running). */
  start: () => Promise<Verification> | null;
  /** Starts the check of the answer's facts only, which the report then prints; null where there
   * is none to run (the full check is running already, it is little more work, or there is
   * nothing to check). May throw. */
  quick?: () => Promise<Verification> | null;
  /** How long the check the report would wait for takes, and checking every fact; null: not known. */
  time?: { first: CheckBand | null; all: CheckBand | null };
}

/** Saves the report, with the check's result or none ("not checked"); resolves to where it went. */
export type SaveReport = (checked: Verification | null) => Promise<string>;

export type HandoverState =
  | { kind: "idle" }
  /** The check may take minutes: wait for it, or save the report without it. `time`: in words. */
  | { kind: "asking"; time: string }
  /** Waiting for a check to end: of the answer's facts (`quick`), else of every fact. */
  | { kind: "checking"; quick: boolean }
  | { kind: "saving" }
  /** Saved: where it went, and the check's verdict in its own words (null: not checked, `why`).
   * `made`: the check was on record already, made then (Unix seconds); null: this press ran it.
   * `all`: only the answer's facts were checked, and checking every fact takes this long (in
   * words; "" where not known). */
  | { kind: "saved"; where: string; verdict: string | null; why: string | null; all: string | null; made: number | null }
  | { kind: "failed"; reason: string };

const IDLE: HandoverState = { kind: "idle" };

/** A check that may take longer than this (seconds) is asked about before it starts. */
export const ASK_OVER = 180;

const NO_RECORD = "this trace kept no record of the facts it read (it was saved before OpenChainTrail kept them): trace it again to check them";
const NOT_WAITED = "it was saved without waiting for the check";

function reasonOf(e: unknown): string {
  if (e && typeof e === "object" && "message" in e && typeof (e as { message: unknown }).message === "string") return (e as { message: string }).message;
  return String(e);
}

/** The reports being made, by the trace's check key: a page that comes back finds how its report
 * is getting on, and the report is saved even when no page shows it. */
export class HandoverReports {
  private states = new Map<string, HandoverState>();
  private listeners = new Set<() => void>();
  /** The save to make when each check ends (dropped by `forget` and `saveUnchecked`). */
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

  /** Makes the report: at once where a check is done already or there is nothing to check, else when
   * the check ends. `waits`: the person chose to wait for a check that may take minutes. `again`:
   * they asked for a new check although one is on record (as wide as that one). */
  run(key: string, check: ReportCheck, save: SaveReport, waits = false, again = false): void {
    const cur = this.state(key);
    if (cur.kind === "checking" || cur.kind === "saving") return;
    const done = check.done();
    if (done && !again) return void this.saveNow(key, save, done, null, check, done.verified_at);
    const full = again && (!done || checksAll(done));
    const first = full ? check.time?.all : check.time?.first;
    if (!waits && first && first.high > ASK_OVER) return this.set(key, { kind: "asking", time: bandText(first) });
    let started: Promise<Verification> | null;
    let quick = true;
    try {
      started = full ? null : (check.quick?.() ?? null);
      if (!started) {
        quick = false;
        started = check.start();
      }
    } catch (e) {
      return this.set(key, { kind: "failed", reason: reasonOf(e) });
    }
    if (!started) return void this.saveNow(key, save, null, NO_RECORD, check);
    this.saves.set(key, save);
    this.set(key, { kind: "checking", quick });
    started.then(
      (v) => {
        // Told meanwhile not to save, or saved without waiting: that was the press's file.
        const s = this.saves.get(key);
        if (!s) return;
        this.saves.delete(key);
        void this.saveNow(key, s, v, null, check);
      },
      (e: unknown) => {
        if (!this.saves.delete(key)) return;
        this.set(key, { kind: "failed", reason: `the check of the facts did not finish (${reasonOf(e)}); no report was saved` });
      },
    );
  }

  /** Saves the report without the check: before it starts, or while it runs (it goes on, listed
   * with the others; no second file follows by itself). */
  async saveUnchecked(key: string, check: ReportCheck, save: SaveReport): Promise<void> {
    const cur = this.state(key);
    if (cur.kind !== "checking" && cur.kind !== "asking") return;
    this.saves.delete(key);
    await this.saveNow(key, save, null, NOT_WAITED, check);
  }

  /** Stops waiting: a check already running goes on, no report is saved when it ends. */
  forget(key: string): void {
    this.saves.delete(key);
    this.set(key, IDLE);
  }

  private async saveNow(key: string, save: SaveReport, checked: Verification | null, why: string | null, check: ReportCheck, made: number | null = null): Promise<void> {
    this.set(key, { kind: "saving" });
    const all = checked && !checksAll(checked) ? (check.time?.all ? bandText(check.time.all) : "") : null;
    try {
      const where = await save(checked);
      this.set(key, { kind: "saved", where, verdict: checked ? verdict(checked).title : null, why, all, made });
    } catch (e) {
      this.set(key, { kind: "failed", reason: `the report was not saved (${reasonOf(e)})` });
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

/** What the report's line says, in words. */
export function handoverText(s: HandoverState): string | null {
  switch (s.kind) {
    case "idle":
      return null;
    case "asking":
      return `Checking the facts first takes ${s.time}. The report can also be saved now: it then says its facts were not checked.`;
    case "checking":
      return s.quick
        ? "Checking the facts that matter most; the report is saved when that ends."
        : "Checking the facts first; the report is saved when the check ends.";
    case "saving":
      return "Saving the report…";
    case "saved":
      if (s.verdict === null) return `${s.where} Its facts were not checked${s.why ? `: ${s.why}` : ""}.`;
      // A check that confirmed nothing checked nothing: the report says so, and so does this line.
      if (s.verdict.startsWith(NOTHING_TITLE)) return `${s.where} The report says its facts were not checked: the check could confirm none.`;
      return `${s.where} The report prints the check of its facts${s.made ? ` made ${formatUtc(s.made)}` : ""}: ${s.verdict}.`;
    case "failed":
      return `The report to hand over: ${s.reason}.`;
  }
}

/** Said where the check's progress shows, while the details for page one are asked for: nothing
 * runs before they are given or skipped. */
export const WAITING_TEXT = "Waiting for your answer above: the details for the report's first page. The report is made once you keep or skip them.";

/** What the action says about itself. */
export const HANDOVER_TITLE =
  "The report to hand over: two pages with the answer, the main route and who to ask for records. The facts behind its answer are checked first, and it can be saved without waiting";
