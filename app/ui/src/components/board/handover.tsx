// "Report to hand over" on the board (ADR-0089, `lib/handoverReport.ts`): the action, first in
// the results panel and the Export menu, and its line: what the report waits for (the check's own
// progress stands above it, `components/CheckProgress.tsx`), "Save it now", and
// where the report went.

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { CaseAbout } from "../../api/types";
import { aboutAsked, aboutEmpty, asksAboutFirst } from "../../lib/reportAbout";
import { type FactCheck, checkKeyOf } from "../../lib/factCheck";
import { useAdvanced } from "../../lib/level";
import type { Trace } from "../../lib/model";
import { isMock } from "../../api/client";
import { readsOnFirst } from "../../lib/goOn";
import { pastService } from "../NextSteps";
import { HANDOVER_TITLE, type ReportCheck, SAVE_NOW_AFTER, WAITING_TEXT, handoverReports, handoverText, saveNowFirst } from "../../lib/handoverReport";
import { NO_SECOND_SOURCE, bandText, checksAll, shortCheck } from "../../lib/verification";
import type { Exports } from "./exports";

export function useHandoverReport(trace: Trace, check: FactCheck, ex: Exports, said: (text: string) => void) {
  // One report per check: the trace's own facts check, joined wherever it runs.
  const key = checkKeyOf(trace, check.target) ?? `handover:${trace.chain}:${trace.direction}:${trace.seed}`;
  const state = useSyncExternalStore(handoverReports.subscribe, () => handoverReports.state(key));
  // The check the report waits for (ADR-0093 point 5): of the answer's facts where that is much
  // less work, of the payment and the address paid where even that takes minutes, else "Check secondary source" in full. It is for the page the report was asked on.
  const reportCheck = (): ReportCheck => {
    const href = window.location.hash || "#/";
    return {
      done: () => check.verification,
      quick: () => check.runQuick(href),
      start: () => check.run(href),
      // A check that runs already is waited for as it is: no question before it.
      time: check.verifying ? undefined : { first: check.plan ? (shortCheck(check.plan)?.time ?? check.plan.all) : null, all: check.plan?.all ?? null },
    };
  };
  // Where the report went, said once for screen readers.
  const last = useRef(state);
  useEffect(() => {
    if (last.current === state) return;
    last.current = state;
    if (state.kind === "saved" || state.kind === "failed" || state.kind === "asking") said(handoverText(state) ?? "");
  }, [state, said]);
  // The details for page one (ADR-0068) are asked for the first time the report is made for a
  // trace, with a plain "Skip": a report downloaded at once never said they exist.
  const [asking, setAsking] = useState<HTMLElement | null | false>(false);
  // A check of exactly this result that is on record is printed, not made again: the service may
  // still be reading it (a saved trace just opened), so its answer is waited for.
  const reading = useRef(false);
  const make = async (waits = false, again = false) => {
    if (reading.current) return;
    reading.current = true;
    const held = await check.known();
    reading.current = false;
    const c = reportCheck();
    handoverReports.run(key, { ...c, done: () => held ?? c.done() }, ex.shortPdfWith, waits, again);
  };
  return {
    state,
    run: () => {
      if (!asksAboutFirst(key, ex.aboutMissing ? null : ex.about)) return void make();
      const at = document.activeElement;
      // Pressed in the Export menu, which closes: its own button is what stays.
      setAsking(at?.closest(".export-menu")?.querySelector("summary") ?? (at instanceof HTMLElement ? at : null));
    },
    /** The details are being asked for before the report: the control to give the focus back to. */
    asking,
    /** Keeps the details where they belong, then makes the report. */
    keepAndMake: async (a: CaseAbout) => {
      // Emptied fields are kept too: what the case or this window held is no longer wanted.
      if (!aboutEmpty(a) || !aboutEmpty(ex.about)) await ex.keepAbout(a);
      aboutAsked(key);
      setAsking(false);
      void make();
    },
    /** Makes the report without them, and does not ask again for this trace. */
    skip: () => {
      ex.skipAbout();
      aboutAsked(key);
      setAsking(false);
      void make();
    },
    /** Closes the question: no report is made, and it is asked again the next time. */
    cancel: () => setAsking(false),
    /** Waits for a check that may take minutes, then saves the report with its result. */
    wait: () => void make(true),
    /** Checks again although a check is on record, then saves the report with the new one. */
    checkAgain: () => void make(true, true),
    /** How long that takes, in words: as wide a check as the one on record. */
    againTime: (() => {
      const time = check.plan && check.verification && !checksAll(check.verification) ? (shortCheck(check.plan)?.time ?? null) : null;
      const band = time ?? check.plan?.all;
      return band ? bandText(band) : null;
    })(),
    saveNow: () => void handoverReports.saveUnchecked(key, reportCheck(), ex.shortPdfWith),
    /** Checks every fact, where the report saved printed the check of the answer's facts only. */
    checkAll: check.start,
    forget: () => handoverReports.forget(key),
    /** Reading on is the page's main button here (never in the demo, which cannot). */
    second: !isMock && (pastService(trace) ?? "chain") === "chain" && readsOnFirst(trace),
  };
}

export type Handover = ReturnType<typeof useHandoverReport>;

export function HandoverButton({ handover, className = handover.second ? "btn" : "btn primary", short = false }: { handover: Handover; className?: string; short?: boolean }) {
  const busy = handover.state.kind === "checking" || handover.state.kind === "saving";
  return (
    // Greyed, never `disabled`: that would drop a keyboard's focus to the top of the page.
    <button type="button" className={className} title={HANDOVER_TITLE} onClick={busy ? undefined : handover.run} aria-disabled={busy || undefined} data-handover-report>
      Report to hand over{short ? "" : " (PDF)"}
    </button>
  );
}

/** The report's line under the actions: what it is waiting for, and where it went. `after`: a check
 * of every fact has ended since a report with the quick check was saved, so none is offered again. */
export function HandoverStatus({ handover, started, after = null }: { handover: Handover; started: number | null; after?: "passed" | "other" | null }) {
  const s = handover.state;
  // More checking is offered where the check itself is (ADR-0189).
  const advanced = useAdvanced();
  // A check that has run for a minute: saving without it stops being the small button.
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (started === null) return;
    setNow(Date.now());
    const t = setTimeout(() => setNow(Date.now()), Math.max(0, started + SAVE_NOW_AFTER - Date.now()));
    return () => clearTimeout(t);
  }, [started]);
  const long = s.kind === "checking" && saveNowFirst(started, now);
  if (handover.asking !== false)
    return (
      <div className="handover-status small" role="status" data-handover-waiting>
        <p>{WAITING_TEXT}</p>
      </div>
    );
  const text = handoverText(s);
  if (!text) return null;
  return (
    <div className={`handover-status small${s.kind === "failed" ? " error-text" : ""}`} role="status">
      <p>{text}</p>
      {s.kind === "asking" && (
        <div className="actions">
          <button type="button" className="btn" onClick={handover.wait}>
            Ask first, then save it
          </button>
          <button type="button" className="btn" onClick={handover.saveNow}>
            Save it now
          </button>
          <button type="button" className="linklike small" onClick={handover.forget}>
            Cancel
          </button>
        </div>
      )}
      {s.kind === "checking" && (
        <>
          {long && <p>You need not wait: the report can be saved now.</p>}
          <div className="actions">
            <button type="button" className={long ? "btn primary" : "btn small"} onClick={handover.saveNow}>
              Save it now
            </button>
            <button type="button" className="linklike small" onClick={handover.forget}>
              Do not save it
            </button>
          </div>
        </>
      )}
      {advanced && s.kind === "saved" && s.made !== null && started === null && (
        <p>
          {s.verdict?.startsWith(NO_SECOND_SOURCE) ? "" : "Nothing was asked again. "}
          <button type="button" className="linklike small" onClick={handover.checkAgain} data-check-again>
            Ask again and save a new report
          </button>
          {handover.againTime ? ` (${handover.againTime})` : ""}
        </p>
      )}
      {s.kind === "saved" && s.all !== null && after === "passed" && <p>A second source has agreed on every fact since: make the report again for a copy that says so.</p>}
      {advanced && s.kind === "saved" && s.all !== null && started === null && after === null && (
        <p>
          <button type="button" className="linklike small" onClick={handover.checkAll}>
            Ask about every fact too
          </button>
          {s.all ? ` (${s.all})` : ""}; then make the report again for a copy that says so.
        </p>
      )}
    </div>
  );
}
