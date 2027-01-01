// The results panel beside the canvas. At the Advanced level it shows one thing at a time, in one
// scrolling area: the list, or in its place the details of what was chosen, with "Back to results"
// over them. At the Standard level it is in two parts that scroll apart: the details of what is
// selected (`SelectionDetails`: a followed trace's point, transfer or lead as that trace has it,
// ADR-0074) and the list (`ResultsList`: keeping the result, the report to hand over and
// checking its facts first, then the leads, the traces followed on from its points, the check's
// progress and result, and the data record). Nothing is drawn under the details, and they can
// take the whole panel. At the Standard level the Story has the board's width and the panel is a
// slim bar under it with the actions (ADR-0089 and its addendum of 2026-12-21: the Story already
// tells the breakdown), the start and the leads in a fold.

import { type ReactNode, type RefObject, useEffect, useState } from "react";
import { MAIN_SLOT } from "../MainAction";
import type { VerifyRequest } from "../../api/types";
import { recordedFor } from "../../lib/caseReportData";
import { type VerificationRecord, verificationText } from "../../lib/caseChecks";
import type { FactCheck } from "../../lib/factCheck";
import { useAdvanced } from "../../lib/level";
import { otherLimitNotes } from "../../lib/export";
import type { Display } from "../../lib/graph";
import type { BoardView } from "../../lib/boardView";
import type { Trace } from "../../lib/model";
import { leadsCountText } from "../../lib/story";
import type { Workspace, WorkspaceChange } from "../../lib/workspace";
import { DataRecord } from "../Advanced";
import { ErrorBox } from "../bits";
import { SavedTraceContext } from "../CaseMemory";
import { BeforeCheck, CheckProgress } from "../CheckProgress";
import { DetailsPanel, type FollowHooks } from "../DetailsPanel";
import { FollowedSection, type Follows } from "../Follows";
import type { Selection } from "../GraphCanvas";
import { LeadsPanel } from "../LeadsPanel";
import { type Saveable, SaveToCase } from "../SaveToCase";
import { Glossed } from "../Term";
import { VerifyPanel } from "../VerifyPanel";
import { nameOutsideCheck } from "../../lib/nameOutsideCheck";
import { detailsOf, marksOf, toBoard } from "./follows";
import { sinceReport } from "../../lib/verification";
import { type Handover, HandoverButton, HandoverStatus } from "./handover";

/** Back to the view in view, for keyboard users, once the details are closed. */
export function focusView(view: BoardView) {
  document.querySelector<HTMLElement>(view === "route" ? ".route-scroll" : view === "story" ? ".story-layer" : view === "river" ? ".river-layer" : view === "timeline" ? ".timeline-layer" : view === "space" ? ".scene-canvas" : ".canvas")?.focus();
}

export function SelectionDetails({
  sideId,
  detailsRef,
  full,
  onFull,
  onBack,
  first,
  wrong,
  saved,
  trace,
  fl,
  savedCtx,
  shown,
  selection,
  selectedLead,
  firstLead,
  display,
  ws,
  view,
  onExpand,
  onShowRoute,
  change,
  followHooks,
  onClose,
}: {
  sideId: string;
  detailsRef: RefObject<HTMLDivElement | null>;
  /** The details take the whole panel (the list is hidden). */
  full: boolean;
  onFull: () => void;
  /** The Advanced level: the details stand in place of the list, and this goes back to it. */
  onBack: (() => void) | null;
  /** What the list says that has to be read before anything else, while the details cover it. */
  first: string | null;
  /** That is an error or a fact found wrong. */
  wrong: boolean;
  /** Where the last export went: said in the list, and here while the details cover it. */
  saved: string;
  trace: Trace;
  fl: Follows;
  /** The saved trace this board shows, for its findings and notes. */
  savedCtx: { case: string; trace: string } | null;
  /** The details are shown (the Standard level shows them only once something is chosen). */
  shown: boolean;
  selection: Selection;
  selectedLead: number | null;
  /** The chosen lead as this trace's own views know it. */
  firstLead: number | null;
  display: Display;
  ws: Workspace;
  view: BoardView;
  onExpand: (id: string) => void;
  onShowRoute: () => void;
  change: (c: WorkspaceChange) => void;
  followHooks: (n: number) => FollowHooks;
  onClose: () => void;
}) {
  const of = shown ? detailsOf(trace, fl, selection, selectedLead) : null;
  const followed = of !== null && of.n > 1;
  return (
    <div className="side-details" id={`${sideId}-details`} ref={detailsRef}>
      {onBack ? (
        <div className="details-back">
          <button type="button" className="btn small" data-act="back-to-results" onClick={onBack}>
            <span aria-hidden="true">‹ </span>Back to results
          </button>
          {first && (
            <p className={`small details-first${wrong ? " wrong" : ""}`} role="status">
              {first}
            </p>
          )}
          {shown && saved && <p className="small saved-note">{saved}</p>}
        </div>
      ) : (
        <button type="button" className="linklike small details-size" onClick={onFull}>
          {full ? "Show the list again" : "Details at full height"}
        </button>
      )}
      {of && of.n > 1 && (
        <p className="small followed-line">
          In trace {of.n}, followed on by you from {fl.list.find((f) => f.n === of.n)?.from ?? "a point"}: its own result, apart from the first trace's.
        </p>
      )}
      <SavedTraceContext.Provider value={followed ? null : savedCtx}>
        <DetailsPanel
          trace={of?.t ?? trace}
          display={followed ? null : display}
          onExpand={onExpand}
          selection={of ? of.selection : shown ? selection : null}
          selectedLead={of ? of.lead : selection || !shown ? null : firstLead}
          onShowRoute={view === "graph" && !followed ? onShowRoute : undefined}
          marks={of && of.n > 1 ? marksOf(ws.marks, of.n) : ws.marks}
          onUnmark={(id) => change({ kind: "mark", id: toBoard(of?.n ?? 1, id), colour: null })}
          follow={followHooks(of?.n ?? 1)}
          onClose={onClose}
        />
      </SavedTraceContext.Provider>
    </div>
  );
}

/** Keeping the result, the report to hand over and the check of the facts: in the results panel,
 * or in the bar above the view while the panel is hidden (before: at
 * a window where the panel folds away by itself they were behind its narrow strip). */
export function KeepActions({ save, handover, check, onVerify, report = true, imported = false, className = "" }: { save?: Saveable | null; handover: Handover; check: FactCheck; onVerify: () => void; /** False where the Story's own card has the report's button. */ report?: boolean; /** From another case file and not checked here yet: the check is at hand at every level. */ imported?: boolean; className?: string }) {
  const { target, verification, verifying } = check;
  const advanced = useAdvanced();
  // The bar above the view has no room for the longer words; the results panel has.
  const short = className === "bar-actions";
  return (
    <div className={`actions keep-actions${className ? ` ${className}` : ""}`}>
      <span className="main-slot" {...{ [MAIN_SLOT]: "" }} />
      {save && <SaveToCase save={save} />}
      {report && <HandoverButton handover={handover} short={short} />}
      {/* Advanced only (ADR-0189). Its progress is under it; its result stays below the list. */}
      {(advanced || imported) && <button
        type="button"
        className="btn"
        // Greyed while it runs, not `disabled`: that would drop a keyboard's focus.
        onClick={verifying ? undefined : onVerify}
        data-verify-facts
        disabled={!target}
        aria-disabled={verifying ? true : undefined}
        title={
          target
            ? "Ask a second source about every fact this trace read"
            : "This trace has no record of the facts it read (saved before OpenChainTrail kept them): run it again first"
        }
      >
        {verification && !short ? "Check secondary source again" : "Check secondary source"}
      </button>}
    </div>
  );
}

export function ResultsList({
  header,
  save,
  handover,
  actionsOnly,
  actionsAbove = false,
  listOpen = false,
  onList,
  saved,
  error,
  check,
  imported = false,
  verifyRef,
  trace,
  fl,
  selectedLead,
  firstLead,
  onSelectLead,
  onGoToStart,
  onClearLead,
  onLowerMinimum,
  onGoToPoint,
  onCloseFollow,
}: {
  /** Shown above the leads (a saved trace's record, say). */
  header?: ReactNode;
  save?: Saveable | null;
  /** "Report to hand over" (ADR-0089). */
  handover: Handover;
  /** The actions only, the leads in a fold (under the Story at the Standard level). */
  actionsOnly: boolean;
  /** The actions stand in the bar above the view (the panel is hidden). */
  actionsAbove?: boolean;
  /** The list under the Story was opened or closed: opened, the panel stands beside the Story. */
  listOpen?: boolean;
  onList?: (open: boolean) => void;
  /** Where the last export went. */
  saved: string;
  error: unknown;
  check: FactCheck;
  /** As `KeepActions` takes it. */
  imported?: boolean;
  /** The check's progress, scrolled to when it starts. */
  verifyRef: RefObject<HTMLDivElement | null>;
  trace: Trace;
  fl: Follows;
  selectedLead: number | null;
  /** The chosen lead as this trace's own views know it. */
  firstLead: number | null;
  onSelectLead: (i: number, moving?: boolean) => void;
  onGoToStart: () => void;
  onClearLead: () => void;
  onLowerMinimum?: () => void;
  /** A point of the board chosen and brought into view (a followed trace's "Start"). */
  onGoToPoint: (id: string) => void;
  onCloseFollow: (n: number) => void;
}) {
  const { target, verification, verifying } = check;
  const advanced = useAdvanced();
  const recorded = useRecordedCheck(target, !verification && !verifying);
  const checkBlock = (
    <>
      <ErrorBox error={check.error} />
      {verification && !verifying && <VerifyPanel v={verification} folded={actionsOnly} name={nameOutsideCheck(trace)} />}
    </>
  );
  const leads = (
    <>
      <LeadsPanel
        trace={trace}
        selectedLead={firstLead}
        onSelectLead={onSelectLead}
        onGoToStart={onGoToStart}
        onClearLead={onClearLead}
        onLowerMinimum={trace.minAmount <= 1n ? undefined : onLowerMinimum}
      />
      {/* The traces followed on from its points (ADR-0074), each its own result. */}
      {fl.list.map((f) => (
        <FollowedSection
          key={f.n}
          entry={f}
          offset={fl.board.offsets.get(f.n)}
          selectedLead={selectedLead}
          onSelectLead={onSelectLead}
          onClearLead={onClearLead}
          onGoToStart={() => onGoToPoint(f.at)}
          onClose={() => onCloseFollow(f.n)}
          onAgain={() => fl.again(f.n)}
          onChecked={(v) => fl.checked(f.n, v)}
        />
      ))}
    </>
  );
  return (
    <div className="side-scroll" tabIndex={-1}>
      {header &&
        (actionsOnly ? (
          <details className="fold side-header">
            <summary>Note on this trace</summary>
            {header}
          </details>
        ) : (
          header
        ))}
      {/* Keeping the result comes first, above the list ("Save to case" was under every lead),
          with the one report to hand over (ADR-0089). The other formats are in the Export menu.
          While the panel is hidden they stand in the bar above the view instead. */}
      {!actionsAbove && <KeepActions save={save} handover={handover} check={check} onVerify={check.start} report={!actionsOnly} imported={imported} />}
      {(advanced || imported) && <BeforeCheck check={check} chain={trace.chain} />}
      <CheckProgress check={check} chain={trace.chain} ref={verifyRef} />
      <HandoverStatus handover={handover} started={verifying?.started ?? null} after={sinceReport(check.verification)} />
      {recorded && (
        <p className="small saved-note recorded-check" role="note">
          {verificationText(recorded)}
        </p>
      )}
      {saved && <p className="small saved-note">{saved}</p>}
      {error ? <ErrorBox error={error} /> : null}
      {/* The Story says it itself, under "More about this answer". */}
      {!actionsOnly &&
        otherLimitNotes(trace).map((t) => (
          <p key={t} className="small muted" role="note">
            {t}
          </p>
        ))}
      {actionsOnly ? (
        <>
          {checkBlock}
          {/* The Story tells the breakdown; the list is one click away. */}
          <details className="fold side-leads" open={listOpen} onToggle={(e) => onList?.(e.currentTarget.open)}>
            <summary>
              {/* "The 18 places it went, one by one": the Standard level's words for the leads. */}
              The {leadsCountText(trace, false).replace(/^1 /, "")}, one by one
            </summary>
            {leads}
          </details>
        </>
      ) : (
        <>
          {leads}
          <div className="callout">
            <Glossed
              text="Leads are leads, not proof. Anything inferred or taken from a label is marked as such; check it before acting on it."
              terms={["lead", "inference", "label"]}
            />
          </div>
          {checkBlock}
        </>
      )}
      <DataRecord view={trace.source.view} />
    </div>
  );
}

/** A saved trace's latest check as its case's activity log records it, while this window holds
 * no check of its own: a trace opened from its case says it was checked, as its reports do. */
function useRecordedCheck(target: VerifyRequest | null | undefined, wanted: boolean): VerificationRecord | null {
  const [found, setFound] = useState<{ of: string; record: VerificationRecord } | null>(null);
  const caseId = target?.case ?? null;
  const trace = target?.trace ?? null;
  const of = caseId && trace ? `${caseId}/${trace}` : null;
  useEffect(() => {
    if (!wanted || !caseId || !trace || !of) return;
    let gone = false;
    void recordedFor(caseId, trace).then((r) => {
      if (!gone && r.recorded && r.recorded !== "unknown") setFound({ of, record: r.recorded });
    });
    return () => {
      gone = true;
    };
  }, [wanted, caseId, trace, of]);
  return wanted && found && found.of === of ? found.record : null;
}
