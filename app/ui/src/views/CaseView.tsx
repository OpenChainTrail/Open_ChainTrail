// One case: its notes, findings and bookmarks, the traces saved into it, the notes on
// addresses and transactions, and what was done in it (ADR-0036).

import { useAdvanced } from "../lib/level";
import { IMPORTED_BADGE, IMPORTED_CHECKED_BADGE, isImported, isImportedChecked } from "../lib/imported";
import { useEffect, useRef, useState } from "react";
import { asServiceError, call, isDesktop } from "../api/client";
import type { ActivityKind, Annotation, CaseFile, CaseFinding, CaseTraceEntry, CaseWorkspace, Chain } from "../api/types";
import { Amount, Breadcrumbs, ErrorBox, Id, Loading, useLoad } from "../components/bits";
import { CaseContext, NoteEditor, caseChanged, itemDraft, useCaseFile } from "../components/CaseNotes";
import { caseDrafts, dropDrafts, readDraft } from "../lib/drafts";
import { ActivitySection, BookmarksSection, EarlierVersions, FindingsSection } from "../components/CaseRecords";
import { BookmarkButton } from "../components/CaseMemory";
import { CasePictures } from "../components/CasePictures";
import { CaseReportPanel } from "../components/CaseReport";
import { Term } from "../components/Term";
import { Announce } from "../components/Announce";
import { CHAIN_NAMES } from "../lib/assets";
import { caseEnds, currentCase, rerunRoute, setCurrentCase, shortDigest } from "../lib/cases";
import { download } from "../lib/export";
import { formatInt, formatUtc, shortSeed, plural } from "../lib/format";
import { noteSubject } from "../lib/memory";
import { aboutEmpty } from "../lib/reportAbout";
import { forgetRecentCase } from "../lib/recent";
import { type Route, go, href } from "../lib/route";
import { asReceived } from "../lib/quiet";
import { neighbourControl, useFocusLater } from "../lib/focus";

function itemRoute(chain: Chain, target: Annotation["target"], item: string): Route {
  if (chain === "bitcoin") return target === "address" ? { page: "address", address: item } : { page: "tx", txid: item };
  return target === "address" ? { page: "aaddress", chain, address: item } : { page: "atx", chain, hash: item };
}

/** A file name from the case title: "OpenChainTrail-case-exchange-hack.json". */
function exportName(c: CaseFile): string {
  const slug = c.title
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
  return `OpenChainTrail-case-${slug || c.id}.json`;
}

/** The exported file: the case as the program sent it, byte for byte what the desktop app writes (ADR-0170). */
export const exportText = (bundle: object): string => JSON.stringify(asReceived(bundle));

/** "Pick up where you left off": the saved trace last open in the case, the traces that are
 * incomplete (stopped, or with branches lost to data errors), and the findings with open
 * questions. Nothing when none of these. */
export function resumeItems(
  file: Pick<CaseFile, "traces"> & { findings?: CaseFinding[] },
  workspace: Pick<CaseWorkspace, "last_trace" | "updated_at"> | null,
): { last: { entry: CaseTraceEntry; at: number } | null; partial: CaseTraceEntry[]; questions: CaseFinding[] } {
  const entry = workspace?.last_trace ? file.traces.find((t) => t.id === workspace.last_trace) : undefined;
  return {
    last: entry ? { entry, at: workspace!.updated_at } : null,
    partial: file.traces.filter((t) => t.partial),
    questions: (file.findings ?? []).filter((f) => f.questions.trim()),
  };
}

function ResumeCard({ file }: { file: CaseFile }) {
  const ws = useLoad(() => call("case_workspace", { id: file.id }).catch(() => null), [file.id]);
  if (ws.loading) return null;
  const { last, partial, questions } = resumeItems(file, ws.data);
  if (!last && partial.length === 0 && questions.length === 0) return null;
  return (
    <section className="panel resume" style={{ display: "grid", gap: 8 }} aria-labelledby="resume-head">
      <h2 id="resume-head">Pick up where you left off</h2>
      {last && (
        <p style={{ margin: 0 }}>
          Last open: <strong>{last.entry.title}</strong>
          {last.at > 0 && <span className="muted small"> ({formatUtc(last.at)})</span>}{" "}
          <a className="btn primary" href={href({ page: "ctrace", id: file.id, trace: last.entry.id })}>
            Open it as you left it
          </a>
        </p>
      )}
      {partial.length > 0 && (
        <div className="small">
          <p style={{ margin: 0 }}>
            {partial.length === 1 ? "One saved trace is" : `${formatInt(partial.length)} saved traces are`} not finished (stopped
            early, or some data could not be read). Open one to see which parts, or run it again:
          </p>
          <ul style={{ margin: "4px 0 0" }}>
            {partial.map((t) => (
              <li key={t.id}>
                <a href={href({ page: "ctrace", id: file.id, trace: t.id })}>{t.title}</a>
              </li>
            ))}
          </ul>
        </div>
      )}
      {questions.length > 0 && (
        <div className="small">
          <p style={{ margin: 0 }}>Open questions in your findings:</p>
          <ul style={{ margin: "4px 0 0" }}>
            {questions.map((f) => (
              <li key={f.id}>
                <button
                  type="button"
                  className="linklike"
                  onClick={() => {
                    // The finding's heading takes the focus, then is scrolled to.
                    const h = document.getElementById(`finding-${f.id}`);
                    h?.focus({ preventScroll: true });
                    h?.scrollIntoView?.({ block: "start" });
                  }}
                >
                  {f.id}: {f.title}
                </button>{" "}
                <span className="own-note-text">{f.questions}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

export function CaseView({ id }: { id: string }) {
  const c = useCaseFile(id);
  // Opening a case makes it the current one: new traces are offered to it first.
  useEffect(() => {
    if (c.file && currentCase()?.id !== c.file.id) setCurrentCase({ id: c.file.id, title: c.file.title });
  }, [c.file]);
  if (c.loading) return <Loading what="Opening the case…" />;
  if (!c.file)
    return (
      <div className="page">
        <div className="page-inner">
          <ErrorBox error={c.error} />
          <p>
            <a href={href({ page: "cases" })}>All cases</a>
          </p>
        </div>
      </div>
    );
  return (
    <CaseContext.Provider value={{ file: c.file, update: caseChanged, reload: c.reload }}>
      <CaseBody file={c.file} reload={c.reload} readError={c.error} />
    </CaseContext.Provider>
  );
}

function CaseBody({ file, reload, readError }: { file: CaseFile; reload: () => Promise<CaseFile | null>; readError: unknown }) {
  const [renaming, setRenaming] = useState(false);
  const [title, setTitle] = useState(file.title);
  const [error, setError] = useState<unknown>(null);
  const [exportNote, setExportNote] = useState("");
  const [deleting, setDeleting] = useState(false);
  const [reporting, setReporting] = useState(false);
  // Where the focus goes when a form or a panel closes.
  const focusLater = useFocusLater();
  const renameButton = useRef<HTMLButtonElement>(null);
  const reportButton = useRef<HTMLButtonElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);
  const act = async (f: () => Promise<CaseFile>) => {
    setError(null);
    try {
      const next = await f();
      caseChanged(next);
      if (currentCase()?.id === next.id) setCurrentCase({ id: next.id, title: next.title });
      return true;
    } catch (e) {
      setError(e);
      return false;
    }
  };
  // What was given for a report's first page goes into the exported file unless it is left out.
  const personal = !aboutEmpty(file.about) || file.traces.some((t) => Boolean(t.about?.own_address || t.about?.what_happened));
  const [bare, setBare] = useState(false);
  const exportCase = async () => {
    setExportNote("Preparing…");
    try {
      if (isDesktop) {
        // The desktop app writes the file itself (a large case never crosses to the page).
        const { invoke } = await import("@tauri-apps/api/core");
        const path = await invoke<string | null>("save_case_export", { req: { id: file.id, name: exportName(file), without_about: bare } });
        setExportNote(path ? `Saved to ${path}` : "Not saved (cancelled).");
        return;
      }
      const bundle = await call("case_export", { id: file.id, without_about: bare });
      setExportNote(await download(exportName(file), exportText(bundle), "application/json"));
    } catch (e) {
      setExportNote("");
      setError(asServiceError(e));
    }
  };
  const remove = async () => {
    setError(null);
    try {
      await call("case_delete", { id: file.id });
      dropDrafts(caseDrafts(file.id));
      if (currentCase()?.id === file.id) setCurrentCase(null);
      forgetRecentCase(file.id);
      go({ page: "cases" });
    } catch (e) {
      setError(e);
    }
  };

  return (
    <div className="page">
      <div className="page-inner">
        {/* A read that failed after the case was open: the case stays, with the error above it. */}
        {readError != null && <ErrorBox error={readError} />}
        <header style={{ display: "grid", gap: 8 }}>
          <Breadcrumbs items={[{ label: "Cases", href: href({ page: "cases" }) }, { label: file.title }]} />
          {renaming ? (
            <form
              className="actions"
              style={{ alignItems: "flex-end" }}
              onSubmit={async (e) => {
                e.preventDefault();
                if (await act(() => call("case_update", { id: file.id, title }))) {
                  focusLater(() => renameButton.current);
                  setRenaming(false);
                }
              }}
            >
              <label className="field" style={{ flex: "1 1 320px" }}>
                <span>Name of the case</span>
                <input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={200} autoFocus required />
              </label>
              <button type="submit" className="btn primary">
                Save
              </button>
              <button
                type="button"
                className="btn subtle"
                onClick={() => {
                  focusLater(() => renameButton.current);
                  setRenaming(false);
                }}
              >
                Cancel
              </button>
            </form>
          ) : (
            <div className="panel-head" style={{ marginBottom: 0 }}>
              <h1>{file.title}</h1>
              <button
                type="button"
                className="btn subtle"
                ref={renameButton}
                onClick={() => {
                  setTitle(file.title);
                  setRenaming(true);
                }}
              >
                Rename
              </button>
            </div>
          )}
          <p className="muted small">
            Started {formatUtc(file.created_at)}; last changed {formatUtc(file.updated_at)}. Kept on this computer (case{" "}
            <span className="mono">{file.id}</span>).
          </p>
          <div className="actions">
            <button type="button" className="btn" onClick={() => void exportCase()}>
              Export case file
            </button>
            <button
              type="button"
              className="btn"
              title="A report to read and file (PDF or HTML): what to know before it is made, which parts go in, then the case notes, your findings and every saved trace as it was found"
              aria-expanded={reporting}
              ref={reportButton}
              onClick={() => setReporting((r) => !r)}
            >
              Report…
            </button>
            <button type="button" className="btn subtle" onClick={() => setDeleting(true)} ref={deleteButton}>
              Delete case…
            </button>
            {exportNote && <span className="small">{exportNote}</span>}
            <Announce text={exportNote} />
          </div>
          <p className="muted small case-export-holds">
            The case file holds every saved trace, your notes and findings
            {personal ? (
              <>
                , and the name, addresses and account given for reports.{" "}
                <label className="check-inline">
                  <input type="checkbox" checked={bare} onChange={(e) => setBare(e.target.checked)} /> Leave the name, addresses and account out
                </label>
              </>
            ) : (
              ": whoever you give it to can read them."
            )}
          </p>
          {deleting && (
            <div className="callout sanctions" role="alert">
              <p style={{ margin: 0 }}>
                Delete “{file.title}”, its {file.traces.length} saved trace{file.traces.length === 1 ? "" : "s"} and all its
                notes from this computer? This cannot be undone: export the case first if you may need it.
              </p>
              <div className="actions">
                <button type="button" className="btn" onClick={() => void remove()}>
                  Delete for good
                </button>
                <button
                  type="button"
                  className="btn subtle"
                  onClick={() => {
                    focusLater(() => deleteButton.current);
                    setDeleting(false);
                  }}
                >
                  Keep it
                </button>
              </div>
            </div>
          )}
          <ErrorBox error={error} />
        </header>

        {reporting && (
          <CaseReportPanel
            file={file}
            onClose={() => {
              focusLater(() => reportButton.current);
              setReporting(false);
            }}
          />
        )}

        <ResumeCard file={file} />

        <section className="panel" style={{ display: "grid", gap: 12 }}>
          <div className="panel-head" style={{ marginBottom: 0 }}>
            <h2>
              <Term id="saved-trace">Saved traces</Term>
            </h2>
            <span className="muted small">{formatInt(file.traces.length)}</span>
          </div>
          {file.traces.length === 0 ? (
            <p className="muted">
              No traces saved yet. Run a trace and use “Save to case…” under its results: the case keeps it as it was
              found.
            </p>
          ) : (
            <ul className="case-traces">
              {[...file.traces].reverse().map((t) => (
                <SavedTraceItem key={t.id} file={file} entry={t} onError={setError} />
              ))}
            </ul>
          )}
        </section>

        <section className="panel" style={{ display: "grid", gap: 12 }}>
          <h2>Case notes</h2>
          <NoteEditor
            key={file.id}
            draftKey={`${caseDrafts(file.id)}notes`}
            label="What the case is about, what was asked of whom, what is still open"
            value={file.notes}
            rows={8}
            onSave={async (text, previous) => {
              const next = await call("case_update", { id: file.id, notes: text, previous_notes: previous });
              caseChanged(next);
            }}
            onReload={async () => (await reload())?.notes ?? null}
          />
          <Earlier
            caseId={file.id}
            subject="notes"
            onRestore={async (old) => caseChanged(await call("case_update", { id: file.id, notes: old, previous_notes: file.notes }))}
          />
        </section>

        <FindingsSection key={file.id} file={file} />

        <CasePictures file={file} />

        <section className="panel" style={{ display: "grid", gap: 12 }}>
          <div className="panel-head" style={{ marginBottom: 0 }}>
            <h2>Notes on addresses and transactions</h2>
            <span className="muted small">{formatInt(file.annotations.length)}</span>
          </div>
          <p className="muted small">
            Your own notes, written from the details of a trace while this case is open. They are yours, not labels: they
            never change a trace.
          </p>
          {file.annotations.length === 0 ? (
            <p className="muted small">None yet. Select an address or transaction in a trace and add a note there.</p>
          ) : (
            <ul className="case-notes">
              {file.annotations.map((a) => (
                <AnnotationItem key={`${a.chain}|${a.target}|${a.item}`} file={file} a={a} />
              ))}
            </ul>
          )}
        </section>

        <BookmarksSection file={file} />

        <ActivitySection file={file} />
      </div>
    </div>
  );
}

/** "Earlier versions" of a text (case notes, a note), shown on demand, to put one back. */
function Earlier({
  caseId,
  subject,
  kinds,
  onRestore,
}: {
  caseId: string;
  subject: string;
  kinds?: ActivityKind[];
  onRestore: (old: string) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <button type="button" className="btn subtle" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
        Earlier versions
      </button>
      {open && (
        <EarlierVersions
          caseId={caseId}
          subject={subject}
          kinds={kinds}
          describe={(v) => (typeof v === "string" && v.trim() ? <p className="own-note-text small">{v}</p> : <p className="muted small">(empty)</p>)}
          onRestore={async (v) => {
            if (typeof v === "string") await onRestore(v);
          }}
        />
      )}
    </div>
  );
}

function SavedTraceItem({ file, entry: t, onError }: { file: CaseFile; entry: CaseTraceEntry; onError: (e: unknown) => void }) {
  const advanced = useAdvanced();
  const [removing, setRemoving] = useState(false);
  const rerun = rerunRoute(t, t.request);
  const pictures = (file.pictures ?? []).filter((p) => p.trace === t.id).length;
  // The buttons replace each other: the focus goes to the one that takes the place, and to
  // the next saved trace when this one goes.
  const focusLater = useFocusLater();
  const item = useRef<HTMLLIElement>(null);
  const removeButton = useRef<HTMLButtonElement>(null);
  const keepButton = useRef<HTMLButtonElement>(null);
  const remove = async () => {
    const next = neighbourControl(item.current, "a[href]");
    try {
      caseChanged(await call("case_remove_trace", { id: file.id, trace: t.id }));
      forgetRecentCase(file.id, t.id);
      next?.focus();
    } catch (e) {
      onError(e);
    }
  };
  return (
    <li className="case-trace" ref={item}>
      <div className="panel-head" style={{ marginBottom: 0 }}>
        <a href={href({ page: "ctrace", id: file.id, trace: t.id })}>
          <strong>{t.title}</strong>
        </a>
        <span className="small muted">saved {formatUtc(t.saved_at)}</span>
      </div>
      <p className="small">
        {CHAIN_NAMES[t.chain]}, {t.direction === "forward" ? "where the funds went" : "where the funds came from"}:{" "}
        <span className="mono">{shortSeed(t.seed)}</span>, <Amount units={t.seed_amount} asset={{ symbol: t.symbol, decimals: t.decimals }} />.{" "}
        {advanced
          ? `${plural(t.leads, "lead")}, ${plural(t.endpoints, "endpoint")}.`
          : caseEnds(t)}
        {t.partial && <strong> Not finished: it was stopped early, or some data could not be read.</strong>}
      </p>
      {isImported(t) && (
        <p className="small imported-trace" role="note">
          <strong>{IMPORTED_BADGE}.</strong> Open it and press Verify facts to check it from here.
        </p>
      )}
      {isImportedChecked(t) && (
        <p className="small imported-trace checked" role="note">
          <strong>{IMPORTED_CHECKED_BADGE}.</strong>
        </p>
      )}
      <p className="small muted">
        Traced {formatUtc(t.generated_at)}
        {t.tip_height !== null ? `; chain tip block ${formatInt(t.tip_height)}` : ""}
        {t.label_digest ? `; label data ${shortDigest(t.label_digest)}` : ""}
        {t.app_version ? `; OpenChainTrail ${t.app_version}` : "; made before OpenChainTrail recorded the chain height and label data"}.
      </p>
      {t.note && <p className="own-note-text small">{t.note}</p>}
      <Earlier
        caseId={file.id}
        subject={`trace:${t.id}`}
        kinds={["trace_note_changed"]}
        onRestore={async (old) => caseChanged(await call("case_update_trace", { id: file.id, trace: t.id, note: old, previous_note: t.note }))}
      />
      <div className="actions">
        <a className="btn" href={href({ page: "ctrace", id: file.id, trace: t.id })}>
          Open as saved
        </a>
        {rerun && (
          <a className="btn subtle" href={href(rerun)} title="A new trace with today's data and the same settings; the saved one stays as it is">
            Run again with current data
          </a>
        )}
        <BookmarkButton file={file} target={{ kind: "trace", trace: t.id }} name={t.title} />
        {removing ? (
          <>
            {pictures > 0 && (
              <span className="small warn" role="note">
                Its {pictures === 1 ? "picture goes" : `${formatInt(pictures)} pictures go`} with it.
              </span>
            )}
            <button type="button" className="btn" onClick={() => void remove()}>
              Remove from the case
            </button>
            <button
              type="button"
              className="btn subtle"
              ref={keepButton}
              onClick={() => {
                focusLater(() => removeButton.current);
                setRemoving(false);
              }}
            >
              Keep it
            </button>
          </>
        ) : (
          <button
            type="button"
            className="btn subtle"
            ref={removeButton}
            onClick={() => {
              focusLater(() => keepButton.current);
              setRemoving(true);
            }}
          >
            Remove…
          </button>
        )}
      </div>
    </li>
  );
}

function AnnotationItem({ file, a }: { file: CaseFile; a: Annotation }) {
  const draftKey = itemDraft(file.id, a.chain, a.target, a.item);
  const [editing, setEditing] = useState(() => readDraft(draftKey) !== null);
  return (
    <li className="case-note">
      <div className="panel-head" style={{ marginBottom: 0 }}>
        <span className="small">
          {CHAIN_NAMES[a.chain]} {a.target}{" "}
          <Id value={a.item} short href={href(itemRoute(a.chain, a.target, a.item))} />
        </span>
        <span className="small muted">{formatUtc(a.updated_at)}</span>
      </div>
      {editing ? (
        <NoteEditor
          draftKey={draftKey}
          label="Your note (save it empty to remove it)"
          value={a.note}
          rows={3}
          autoFocus
          onCancel={() => setEditing(false)}
          onSave={async (text, previous) => {
            caseChanged(
              await call("case_annotate", { id: file.id, chain: a.chain, target: a.target, item: a.item, note: text, previous }),
            );
            setEditing(false);
          }}
        />
      ) : (
        <>
          <p className="own-note-text">{a.note}</p>
          <div className="actions">
            <button type="button" className="btn subtle" onClick={() => setEditing(true)}>
              Edit
            </button>
          </div>
          <Earlier
            caseId={file.id}
            subject={noteSubject(a.chain, a.target, a.item)}
            onRestore={async (old) =>
              caseChanged(await call("case_annotate", { id: file.id, chain: a.chain, target: a.target, item: a.item, note: old, previous: a.note }))
            }
          />
        </>
      )}
    </li>
  );
}
