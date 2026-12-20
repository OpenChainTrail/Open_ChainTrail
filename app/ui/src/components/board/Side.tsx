// The results panel beside the canvas, in two parts that scroll apart: the details of what is
// selected (`SelectionDetails`: a followed trace's point, transfer or lead as that trace has it,
// ADR-0074) and the list (`ResultsList`: keeping the result and checking its facts first, then
// the leads, the traces followed on from its points, the check's progress and result, and the
// data record). Nothing is drawn under the details, and they can take the whole panel.

import type { ReactNode, RefObject } from "react";
import type { FactCheck } from "../../lib/factCheck";
import type { Display } from "../../lib/graph";
import type { BoardView } from "../../lib/boardView";
import type { Trace } from "../../lib/model";
import { verifyPace, verifyProgressText } from "../../lib/verification";
import type { Workspace, WorkspaceChange } from "../../lib/workspace";
import { DataRecord } from "../Advanced";
import { ErrorBox } from "../bits";
import { SavedTraceContext } from "../CaseMemory";
import { DetailsPanel, type FollowHooks } from "../DetailsPanel";
import { FollowedSection, type Follows } from "../Follows";
import type { Selection } from "../GraphCanvas";
import { LeadsPanel } from "../LeadsPanel";
import { type Saveable, SaveToCase } from "../SaveToCase";
import { Glossed } from "../Term";
import { VerifyPanel } from "../VerifyPanel";
import { PDF_TITLE } from "./ExportMenu";
import { detailsOf, marksOf, toBoard } from "./follows";

/** Back to the view in view, for keyboard users, once the details are closed. */
export function focusView(view: BoardView) {
  document.querySelector<HTMLElement>(view === "route" ? ".route-scroll" : view === "story" ? ".story-layer" : view === "river" ? ".river-layer" : view === "timeline" ? ".timeline-layer" : view === "space" ? ".scene-canvas" : ".canvas")?.focus();
}

export function SelectionDetails({
  sideId,
  detailsRef,
  full,
  onFull,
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
      <button type="button" className="linklike small details-size" onClick={onFull}>
        {full ? "Show the list of leads again" : "Details at full height"}
      </button>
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

export function ResultsList({
  header,
  save,
  onSavePdf,
  saved,
  error,
  partial,
  check,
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
  said,
}: {
  /** Shown above the leads (a saved trace's record, say). */
  header?: ReactNode;
  save?: Saveable | null;
  onSavePdf: () => void;
  /** Where the last export went. */
  saved: string;
  error: unknown;
  /** What the trace could not read in full, said above the leads too. */
  partial: string[];
  check: FactCheck;
  /** The check's progress, scrolled to when it starts. */
  verifyRef: RefObject<HTMLDivElement | null>;
  trace: Trace;
  fl: Follows;
  selectedLead: number | null;
  /** The chosen lead as this trace's own views know it. */
  firstLead: number | null;
  onSelectLead: (i: number) => void;
  onGoToStart: () => void;
  onClearLead: () => void;
  onLowerMinimum?: () => void;
  /** A point of the board chosen and brought into view (a followed trace's "Start"). */
  onGoToPoint: (id: string) => void;
  onCloseFollow: (n: number) => void;
  /** The last sentence for screen readers. */
  said: string;
}) {
  const { target, verification, verifying } = check;
  return (
    <div className="side-scroll" tabIndex={-1}>
      {header}
      {/* Keeping the result comes first, above the list ("Save to case" was under every lead).
          The other formats are in the Export menu. */}
      <div className="actions keep-actions">
        {save && <SaveToCase save={save} />}
        <button type="button" className="btn" title={PDF_TITLE} onClick={onSavePdf}>
          Save report (PDF)
        </button>
        {/* The check was under every lead, found only by those told it exists. Its progress and
            result stay below the list and are scrolled to when it starts. */}
        <button
          type="button"
          className="btn"
          onClick={check.start}
          data-verify-facts
          disabled={!target || !!verifying}
          title={
            target
              ? "Check every fact this trace read (transactions, amounts, addresses, blocks, spends) against independent sources, live"
              : "This trace has no record of the facts it read (saved before ChainTrail kept them): run it again to verify it"
          }
        >
          {verification ? "Verify facts again" : "Verify facts"}
        </button>
      </div>
      {saved && <p className="small saved-note">{saved}</p>}
      {error ? <ErrorBox error={error} /> : null}
      {partial.length > 0 && (
        <div className="partial-banner" role="note">
          {partial.map((t) => (
            <p key={t}>{t}</p>
          ))}
        </div>
      )}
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
      <div className="callout">
        <Glossed
          text="Leads are leads, not proof. Anything inferred or taken from a label is marked as such; check it before acting on it."
          terms={["lead", "inference", "label"]}
        />
      </div>
      {verifying && (
        <div className="verify-progress small" ref={verifyRef}>
          <span>
            Checking every fact this trace read against independent sources
            {verifying.progress ? `: ${verifyProgressText(verifying.progress)}` : "…"}
            {verifying.left ? `; ${verifying.left}` : ""} ({verifyPace(trace.chain)})
          </span>
          <button type="button" className="btn small" onClick={verifying.stop}>
            Stop
          </button>
        </div>
      )}
      <ErrorBox error={check.error} />
      {verification && !verifying && <VerifyPanel v={verification} />}
      <p className="sr-only sr-fixed" role="status">
        {said}
      </p>
      <DataRecord view={trace.source.view} />
    </div>
  );
}
