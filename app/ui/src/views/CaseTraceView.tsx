// A trace saved in a case, shown exactly as it was found: the same graph, leads and details
// as a live trace, with what it was made with (time, chain height, label data) and a way to
// run it again with current data. The saved result never changes.

import { IMPORTED_BADGE, IMPORTED_CHECKED_BADGE, clearsImported, importedMark, isImported, isImportedChecked } from "../lib/imported";
import { useEffect, useMemo, useRef, useState } from "react";
import { call } from "../api/client";
import type { AccountTraceView, CaseTraceView as Saved, CaseWorkspace, TraceData, TraceView } from "../api/types";
import { Breadcrumbs, ErrorBox, Loading, useLoad } from "../components/bits";
import { SavedTraceContext } from "../components/CaseMemory";
import { ErrorBoundary } from "../components/ErrorBoundary";
import { CaseProvider, NoteEditor, caseChanged } from "../components/CaseNotes";
import { caseDrafts } from "../lib/drafts";
import { TraceBoard, type ViewState, savedViewState } from "../components/TraceBoard";
import { keptViewState } from "../components/SaveToCase";
import { restoreWorth } from "../lib/worth";
import { parseBoardView } from "../lib/boardView";
import { CHAIN_NAMES } from "../lib/assets";
import { rerunRoute, shortDigest } from "../lib/cases";
import { restoreLook } from "../lib/autoLook";
import { formatInt, formatUtc } from "../lib/format";
import { toTrace } from "../lib/model";
import { parseCamera } from "../lib/camera";
import { addRecent } from "../lib/recent";
import { href } from "../lib/route";
import { fetchedPacks, fetchedPacksNote } from "../lib/labelUpdate";

/** A saved screen state, if it has the shape the board keeps. */
function asViewState(v: unknown): ViewState | null {
  if (!v || typeof v !== "object") return null;
  const s = v as Partial<ViewState>;
  if (typeof s.hideBp !== "number" || typeof s.simplify !== "boolean" || !Array.isArray(s.expanded)) return null;
  return {
    lead: typeof s.lead === "number" ? s.lead : null,
    hideBp: s.hideBp,
    simplify: s.simplify,
    expanded: s.expanded.filter((x): x is string => typeof x === "string"),
    // Only when it says one: a state kept before the views existed opens on the graph, as it did.
    ...(parseBoardView(s.view) ? { view: parseBoardView(s.view)! } : {}),
    // Where the graph was looked at; a state kept before it was (or a damaged one) opens as usual.
    ...(parseCamera(s.camera) ? { camera: parseCamera(s.camera)! } : {}),
  };
}

/** When the trace was found, and to which block, in a few words. */
export function foundWhen(view: TraceView | AccountTraceView): string {
  const when = view.generated_at ? `found ${formatUtc(view.generated_at)}` : "found at a time that was not recorded";
  const d = view.data;
  const block = d?.as_of_height ?? d?.tip_height ?? null;
  return block !== null && block !== undefined && d ? `${when}, ${CHAIN_NAMES[d.chain]} block ${formatInt(block)}` : when;
}

/** What the trace was made with, in words. */
export function recordText(view: TraceView | AccountTraceView): string {
  const d: TraceData | null | undefined = view.data;
  const when = view.generated_at ? `on ${formatUtc(view.generated_at)}` : "at a time that was not recorded";
  const fetched = d ? fetchedPacks(d.labels) : null;
  if (!d) return `Found ${when}, by a version of OpenChainTrail that did not yet record the chain height and label data`;
  return [
    `Found ${when} with OpenChainTrail ${d.app_version}, from ${d.source}${d.cached ? " (through the local cache)" : ""}`,
    ...(d.as_of_height !== null && d.as_of_height !== undefined
      ? [
          `traced as the chain stood at block ${formatInt(d.as_of_height)}: later transactions were ignored (address activity, contract checks and labels were those current when it ran)`,
        ]
      : []),
    d.tip_height !== null
      ? `the ${CHAIN_NAMES[d.chain]} chain tip was block ${formatInt(d.tip_height)} when it finished, so nothing later is in it`
      : "the chain tip was not known when it finished",
    `label data ${shortDigest(d.labels.digest)} (${formatInt(d.labels.packs.length)} packs, ${formatInt(d.labels.labelled_addresses)} labelled addresses${fetched ? `; ${fetchedPacksNote(fetched, true)}` : ""})`,
  ].join("; ");
}

/** What to show on opening a saved trace: the screen of this history entry (Back, Forward),
 * else where the investigator left it in this case, else the view kept with the trace. */
export function openingView(
  history: ViewState | null,
  workspace: Pick<CaseWorkspace, "last_trace" | "view_state"> | null,
  trace: string,
  kept: unknown,
): ViewState | null {
  if (history) return history;
  const left = workspace?.last_trace === trace ? asViewState(workspace.view_state) : null;
  return left ?? asViewState(kept);
}

/** `lead`: a lead to select on opening (from a link to it in a finding or bookmark). */
export function CaseTraceView({ id, trace: traceId, lead }: { id: string; trace: string; lead?: number }) {
  const saved = useLoad(
    async () => {
      const [trace, workspace] = await Promise.all([
        call("case_trace", { id, trace: traceId }),
        // UI state only: a case whose workspace cannot be read still opens.
        call("case_workspace", { id }).catch(() => null),
      ]);
      return { trace, workspace };
    },
    [id, traceId],
  );
  return (
    <CaseProvider id={id}>
      {saved.loading ? (
        <Loading what="Opening the saved trace…" />
      ) : saved.data ? (
        // A saved result ChainTrail cannot draw (changed by hand in a way its checks on opening
        // do not catch) says so in plain words, with the ways on; the case is not affected.
        <ErrorBoundary what={DAMAGED_TRACE} after={<DamagedWays id={id} saved={saved.data.trace} />}>
          <SavedTrace saved={saved.data.trace} workspace={saved.data.workspace} lead={lead} />
        </ErrorBoundary>
      ) : (
        <div className="page">
          <div className="page-inner">
            <ErrorBox error={saved.error} />
            <p>
              <a href={href({ page: "case", id })}>Back to the case</a>
            </p>
          </div>
        </div>
      )}
    </CaseProvider>
  );
}

export const DAMAGED_TRACE =
  "This saved trace cannot be shown: its file is damaged or was changed outside OpenChainTrail. The rest of the case is not affected.";

/** Where to go from a saved trace that cannot be shown: run it again, or back to the case. */
export function DamagedWays({ id, saved }: { id: string; saved: Saved }) {
  // The request may be as damaged as the result: then only the way back.
  let rerun: ReturnType<typeof rerunRoute> = null;
  try {
    rerun = rerunRoute(saved.entry, saved.request);
  } catch {
    rerun = null;
  }
  return (
    <p>
      {rerun && (
        <>
          <a className="btn primary" href={href(rerun)}>
            Run again with current data
          </a>{" "}
        </>
      )}
      <a href={href({ page: "case", id })}>Back to the case</a> (a trace that cannot be shown can be removed there)
    </p>
  );
}

function SavedTrace({ saved, workspace, lead }: { saved: Saved; workspace: CaseWorkspace | null; lead?: number }) {
  const trace = useMemo(() => toTrace(saved.view), [saved.view]);
  const [restore, focusLead] = useMemo(() => {
    const history = asViewState(savedViewState());
    // A linked lead is selected on opening; Back and Forward return to the screen as it was left.
    return [openingView(history, workspace, saved.entry.id, saved.view_state), history ? null : (lead ?? null)] as const;
    // Decided once, when the trace opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // The case remembers this trace as the one open, and what is on screen in it (ADR-0036).
  const lastKept = useRef<string | null>(null);
  const remember = (view: ViewState | null) => {
    const json = JSON.stringify(view);
    if (json === lastKept.current) return;
    lastKept.current = json;
    call("case_set_workspace", { id: saved.case_id, last_trace: saved.entry.id, view_state: view }).catch(() => {
      // Shown by the save indicator; the trace itself is unaffected.
      lastKept.current = null;
    });
  };
  useEffect(() => {
    remember(restore);
    addRecent({
      href: href({ page: "ctrace", id: saved.case_id, trace: saved.entry.id }),
      kind: "saved trace",
      chain: null,
      label: `${saved.entry.title} (case: ${saved.case_title})`,
    });
    // Once, when the saved trace opens (the view is keyed by it).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // An imported file's own words about a look are not shown as this program's.
  if (importedMark(saved.entry) === undefined) {
    restoreLook(saved.view, (saved.view_state as { look?: unknown } | null)?.look);
    restoreWorth(saved.view, saved.view_state);
  }
  const own = (saved.view_state as { own?: unknown } | null)?.own === true;
  const [entry, setEntry] = useState(saved.entry);
  const [kept, setKept] = useState("");
  const rerun = rerunRoute(entry, saved.request);
  // The chain as it stood when the trace was made: its recorded tip (or the block it was
  // already traced as of).
  const tip = saved.view.data?.as_of_height ?? saved.view.data?.tip_height ?? null;
  const rerunAsOf = tip !== null ? rerunRoute(entry, saved.request, tip) : null;
  const keepView = async () => {
    setKept("Saving…");
    try {
      caseChanged(await call("case_update_trace", { id: saved.case_id, trace: entry.id, view_state: keptViewState(own, saved.view) }));
      setKept("This view is kept with the trace.");
    } catch (e) {
      setKept(`Not saved: ${e instanceof Error ? e.message : String(e)}`);
    }
  };
  return (
    <SavedTraceContext.Provider value={{ case: saved.case_id, trace: entry.id, again: rerun, imported: isImported(entry) }}>
      <div className="workspace">
        <div className="trace-form saved-trace-bar" role="region" aria-label="Saved trace">
          <div style={{ display: "grid", gap: 4, flex: "1 1 420px" }}>
            <Breadcrumbs
              items={[
                { label: "Cases", href: href({ page: "cases" }) },
                { label: saved.case_title, href: href({ page: "case", id: saved.case_id }) },
                { label: `Saved trace ${entry.id}` },
              ]}
            />
            <h1 className="saved-trace-title">{entry.title}</h1>
          </div>
          {rerun && (
            <a className="btn" href={href(rerun)} title="A new trace with today's data and the same settings">
              Run again with current data
            </a>
          )}
          {rerunAsOf && tip !== null && (
            <a
              className="btn"
              href={href(rerunAsOf)}
              title="A new trace with the same settings that ignores every transaction after the block the saved trace recorded"
            >
              Run again as of block {formatInt(tip)}
            </a>
          )}
          <button type="button" className="btn subtle" onClick={() => void keepView()} title="Keep the selected lead, hidden flows and open groups with the trace">
            Keep this view
          </button>
          {kept && (
            <span className="small" role="status">
              {kept}
            </span>
          )}
          {isImported(entry) && (
            <div className="continuation imported-trace" role="note">
              <p>
                <strong>{IMPORTED_BADGE}.</strong> What it shows is what the file said.
              </p>
              <button
                type="button"
                className="btn small"
                onClick={() => document.querySelector<HTMLButtonElement>("[data-verify-facts]")?.click()}
              >
                Verify facts
              </button>
              <details className="fold">
                <summary>What that does</summary>
                <p>Verify facts checks it against the chains from here; once every fact passes, this note says so.</p>
              </details>
            </div>
          )}
          {isImportedChecked(entry) && (
            <p className="continuation imported-trace checked" role="note">
              <strong>{IMPORTED_CHECKED_BADGE}.</strong> Run it again to make the result here.
            </p>
          )}
          {/* One line, the record in a fold (ADR-0085): the short form still says it is not updated. */}
          <div className="continuation saved-record" role="note">
            <p>
              <strong>Saved trace, not updated:</strong> {foundWhen(saved.view)}; funds may have moved and labels may have changed since.
            </p>
            <details className="fold">
              <summary>How it was made</summary>
              <p>
                {recordText(saved.view)}. Saved into the case {formatUtc(entry.saved_at)}. Run it again to see today's picture (the
                saved one stays as it is).
              </p>
            </details>
          </div>
        </div>
        <TraceBoard
          trace={trace}
          own={own}
          running={false}
          error={null}
          restore={restore}
          canvasEmpty={null}
          canvasRunning={null}
          verifyTarget={{ case: saved.case_id, trace: entry.id }}
          onVerified={(v) => {
            if (clearsImported(v)) setEntry((e) => (e.imported ? { ...e, imported: undefined, imported_checked: true } : e));
          }}
          onViewState={remember}
          focusLead={focusLead}
          report={{
            heading: `Saved trace ${entry.id}: ${entry.title}`,
            caseTitle: saved.case_title,
            savedAt: entry.saved_at,
            traceNote: entry.note,
            imported: importedMark(entry),
          }}
          header={
            <NoteEditor
              key={entry.id}
              draftKey={`${caseDrafts(saved.case_id)}trace:${entry.id}`}
              label="Note on this trace"
              value={entry.note}
              rows={3}
              onSave={async (text, previous) => {
                const next = await call("case_update_trace", { id: saved.case_id, trace: entry.id, note: text, previous_note: previous });
                caseChanged(next);
                const e = next.traces.find((t) => t.id === entry.id);
                if (e) setEntry(e);
              }}
            />
          }
        />
      </div>
    </SavedTraceContext.Provider>
  );
}
