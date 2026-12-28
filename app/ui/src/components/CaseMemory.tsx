// What the pages of a trace need of the case's memory (ADR-0036, stage 2): which saved trace is shown, and
// adding its records to a bookmark or a finding. The case page's own parts are in `CaseRecords.tsx`, apart from
// this file so that the first page loaded does not carry them.

import { createContext, useContext, useEffect, useRef, useState } from "react";
import { call } from "../api/client";
import type { CaseFile, Chain, RecordRef } from "../api/types";
import { shortId } from "../lib/format";
import { itemRecord, sameRecord } from "../lib/memory";
import { withRecords } from "../lib/findingDrop";
import { type Route, href } from "../lib/route";
import { useFocusLater } from "../lib/focus";
import { ErrorBox } from "./bits";
import { Announce } from "./Announce";
import { CaseContext, caseChanged } from "./CaseNotes";

/** The saved trace shown on this page, if any: leads of it can be linked to findings. */
export const SavedTraceContext = createContext<{ case: string; trace: string; again?: Route | null; imported?: boolean } | null>(null);

/** Bookmark something in the case, or say under which name it already is. */
export function BookmarkButton({ file, target, name }: { file: CaseFile; target: RecordRef; name: string }) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState(name);
  const [error, setError] = useState<unknown>(null);
  // Saved: the focus goes to the words that replace the form; cancelled: back to the button.
  const focusLater = useFocusLater();
  const saved = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const existing = file.bookmarks.find((b) => sameRecord(b.target, target));
  if (existing)
    return (
      <span className="small muted" title={existing.note || undefined} ref={saved} tabIndex={-1}>
        Bookmarked as “{existing.name}”
      </span>
    );
  if (!open)
    return (
      <button
        type="button"
        className="btn subtle"
        ref={button}
        onClick={() => {
          setText(name);
          setOpen(true);
        }}
      >
        Bookmark
      </button>
    );
  return (
    <form
      className="actions"
      style={{ alignItems: "flex-end" }}
      onSubmit={async (e) => {
        e.preventDefault();
        try {
          const changed = await call("case_add_bookmark", { id: file.id, name: text, target });
          focusLater(() => saved.current);
          caseChanged(changed);
          setOpen(false);
        } catch (err) {
          setError(err);
        }
      }}
    >
      <label className="field">
        <span>Bookmark name</span>
        <input value={text} onChange={(e) => setText(e.target.value)} maxLength={200} required autoFocus />
      </label>
      <button type="submit" className="btn">
        Save bookmark
      </button>
      <button
        type="button"
        className="btn subtle"
        onClick={() => {
          focusLater(() => button.current);
          setOpen(false);
        }}
      >
        Cancel
      </button>
      <ErrorBox error={error} />
    </form>
  );
}

// ---- From a trace's details ------------------------------------------------------------

/**
 * Add records to a finding of the case (`choice`: a finding's id) or to a new one titled
 * `title` (`choice` "new"), each record once. Tells every view of the case, and gives the
 * finding's id. A finding changed meanwhile elsewhere is refused by the service, not overwritten.
 */
export async function addToFinding(file: CaseFile, choice: string, refs: RecordRef[], title: string): Promise<string> {
  if (choice === "new") {
    const next = await call("case_save_finding", {
      id: file.id,
      title,
      observation: "",
      records: refs,
      assessment: "",
      confidence: null,
      limitations: "",
      questions: "",
    });
    caseChanged(next);
    return next.findings[next.findings.length - 1]?.id ?? "";
  }
  const f = file.findings.find((x) => x.id === choice);
  if (!f) throw new Error(`Finding ${choice} is no longer in the case.`);
  caseChanged(
    await call("case_save_finding", {
      id: file.id,
      finding: f.id,
      previous_updated_at: f.updated_at,
      title: f.title,
      observation: f.observation,
      records: withRecords(f.records, refs),
      assessment: f.assessment,
      confidence: f.confidence,
      limitations: f.limitations,
      questions: f.questions,
    }),
  );
  return f.id;
}

/**
 * Bookmark, or add to a finding, the address or transaction selected in a trace, and the
 * selected lead when the trace is saved in the open case. Shown only with a case open.
 */
export function MemoryActions({
  chain,
  target,
  item,
  lead,
}: {
  chain: Chain;
  target: "address" | "transaction";
  item: string;
  /** The lead selected here (its index), if any. */
  lead?: number;
}) {
  const ctx = useContext(CaseContext);
  const saved = useContext(SavedTraceContext);
  const [adding, setAdding] = useState(false);
  const [choice, setChoice] = useState("new");
  const [title, setTitle] = useState("");
  const [withLead, setWithLead] = useState(true);
  const [status, setStatus] = useState("");
  const [error, setError] = useState<unknown>(null);
  useEffect(() => {
    setAdding(false);
    setStatus("");
    setError(null);
  }, [item, lead]);
  if (!ctx) return null;
  const file = ctx.file;
  const inCase = saved && saved.case === file.id ? saved.trace : null;
  const leadRef: RecordRef | null = inCase && lead !== undefined ? { kind: "lead", trace: inCase, lead } : null;
  const itemRef = itemRecord(chain, target, item);
  const what = target === "address" ? "address" : "transaction";
  const add = async () => {
    setError(null);
    const refs = [itemRef, ...(leadRef && withLead ? [leadRef] : [])];
    try {
      const done = await addToFinding(file, choice, refs, title.trim() || `About ${what} ${shortId(item)}`);
      setStatus(choice === "new" ? `Added as finding ${done}: write it up on the case page.` : `Added to finding ${done}.`);
      setAdding(false);
    } catch (e) {
      setError(e);
    }
  };
  return (
    <div className="memory-actions">
      <div className="actions">
        <BookmarkButton
          file={file}
          target={itemRef}
          name={`${target === "address" ? "Address" : "Transaction"} ${shortId(item)}`}
        />
        {leadRef && <BookmarkButton file={file} target={leadRef} name={`Lead ${leadRef.lead + 1} of ${inCase}`} />}
        {!adding && (
          <button type="button" className="btn subtle" data-act="add-finding" onClick={() => setAdding(true)}>
            Add to a finding…
          </button>
        )}
        {status && (
          <span className="small">
            {status} <a href={href({ page: "case", id: file.id })}>Open the case</a>
          </span>
        )}
        <Announce text={status} />
      </div>
      {adding && (
        <div className="actions" style={{ alignItems: "flex-end" }}>
          <label className="field">
            <span>Finding</span>
            <select value={choice} onChange={(e) => setChoice(e.target.value)}>
              <option value="new">A new finding</option>
              {file.findings.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.id}: {f.title}
                </option>
              ))}
            </select>
          </label>
          {choice === "new" && (
            <label className="field" style={{ flex: "1 1 220px" }}>
              <span>Title</span>
              <input
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={`About ${what} ${shortId(item)}`}
              />
            </label>
          )}
          {leadRef && (
            <label className="check small">
              <input type="checkbox" checked={withLead} onChange={(e) => setWithLead(e.target.checked)} /> with lead{" "}
              {leadRef.lead + 1} of this saved trace
            </label>
          )}
          <button type="button" className="btn" onClick={() => void add()}>
            Add the {what}
          </button>
          <button type="button" className="btn subtle" onClick={() => setAdding(false)}>
            Cancel
          </button>
        </div>
      )}
      <ErrorBox error={error} />
    </div>
  );
}
