// "Report to hand over" on the board (ADR-0089, `lib/handoverReport.ts`): the action, first in
// the results panel and the Export menu, and its line: what the report waits for (the check's own
// progress stands above it, `components/CheckProgress.tsx`), "Save it now, without the check", and
// where the report went.

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { CaseAbout } from "../../api/types";
import { aboutAsked, aboutEmpty, asksAboutFirst } from "../../lib/reportAbout";
import { type FactCheck, checkKeyOf } from "../../lib/factCheck";
import type { Trace } from "../../lib/model";
import { HANDOVER_TITLE, type ReportCheck, SAVE_NOW_AFTER, handoverReports, handoverText, saveNowFirst } from "../../lib/handoverReport";
import type { Exports } from "./exports";

export function useHandoverReport(trace: Trace, check: FactCheck, ex: Exports, said: (text: string) => void) {
  // One report per check: the trace's own facts check, joined wherever it runs.
  const key = checkKeyOf(trace, check.target) ?? `handover:${trace.chain}:${trace.direction}:${trace.seed}`;
  const state = useSyncExternalStore(handoverReports.subscribe, () => handoverReports.state(key));
  // The checks the report waits for (ADR-0093 point 5): the check of the answer's facts
  // first, its result said as soon as it is in, then "Verify facts" in full. Both are for the
  // page the report was asked on, also when the second starts after that page was left.
  const reportCheck = (): ReportCheck => {
    const href = window.location.hash || "#/";
    return {
      done: () => (check.verifying ? null : check.verification),
      quick: () => check.runQuick(href),
      start: () => check.run(href),
    };
  };
  // Where the report went, said once for screen readers.
  const last = useRef(state);
  useEffect(() => {
    if (last.current === state) return;
    last.current = state;
    if (state.kind === "saved" || state.kind === "failed" || (state.kind === "checking" && state.early)) said(handoverText(state) ?? "");
  }, [state, said]);
  // The details for page one (ADR-0068) are asked for the first time the report is made for a
  // trace, with a plain "Skip": a report downloaded at once never said they exist.
  const [asking, setAsking] = useState<HTMLElement | null | false>(false);
  const make = () => handoverReports.run(key, reportCheck(), ex.shortPdfWith);
  return {
    state,
    run: () => {
      if (!asksAboutFirst(key, ex.aboutMissing ? null : ex.about)) return make();
      setAsking(document.activeElement instanceof HTMLElement ? document.activeElement : null);
    },
    /** The details are being asked for before the report: the control to give the focus back to. */
    asking,
    /** Keeps the details where they belong, then makes the report. */
    keepAndMake: async (a: CaseAbout) => {
      if (!aboutEmpty(a)) await ex.keepAbout(a);
      aboutAsked(key);
      setAsking(false);
      make();
    },
    /** Makes the report without them, and does not ask again for this trace. */
    skip: () => {
      aboutAsked(key);
      setAsking(false);
      make();
    },
    /** Closes the question: no report is made, and it is asked again the next time. */
    cancel: () => setAsking(false),
    saveNow: () => void handoverReports.saveUnchecked(key, ex.shortPdfWith),
    forget: () => handoverReports.forget(key),
  };
}

export type Handover = ReturnType<typeof useHandoverReport>;

export function HandoverButton({ handover, className = "btn primary", short = false }: { handover: Handover; className?: string; short?: boolean }) {
  const busy = handover.state.kind === "checking" || handover.state.kind === "saving";
  return (
    <button type="button" className={className} title={HANDOVER_TITLE} onClick={handover.run} disabled={busy} data-handover-report>
      Report to hand over{short ? "" : " (PDF)"}
    </button>
  );
}

/** The report's line under the actions: what it is waiting for, and where it went. */
export function HandoverStatus({ handover, started }: { handover: Handover; started: number | null }) {
  const s = handover.state;
  // A check that has run for a minute: saving without it stops being the small button.
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (started === null) return;
    setNow(Date.now());
    const t = setTimeout(() => setNow(Date.now()), Math.max(0, started + SAVE_NOW_AFTER - Date.now()));
    return () => clearTimeout(t);
  }, [started]);
  const long = s.kind === "checking" && !s.early && saveNowFirst(started, now);
  const text = handoverText(s);
  if (!text) return null;
  return (
    <div className={`handover-status small${s.kind === "failed" ? " error-text" : ""}`} role="status">
      <p>{text}</p>
      {s.kind === "checking" && (
        <>
          {long && <p>You need not wait: the report can be saved now. It then says its facts were not checked.</p>}
          <div className="actions">
            {!s.early && (
              <button type="button" className={long ? "btn primary" : "btn small"} onClick={handover.saveNow}>
                Save it now, without the check
              </button>
            )}
            <button type="button" className="linklike small" onClick={handover.forget}>
              Do not save it when the check ends
            </button>
          </div>
        </>
      )}
    </div>
  );
}
