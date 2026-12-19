// "Save to case": keeps a trace as it was found (its request, result and what is on screen)
// in a case on this computer, with an optional note.

import { useEffect, useRef, useState } from "react";
import { call } from "../api/client";
import type { AccountTraceRequest, AccountTraceView, CaseFile, CaseSummary, TraceKind, TraceRequest, TraceView } from "../api/types";
import { setCurrentCase, useCurrentCase } from "../lib/cases";
import { aboutEmpty, sessionAbout } from "../lib/reportAbout";
import { formatUtcDate } from "../lib/format";
import { href } from "../lib/route";
import { ErrorBox } from "./bits";
import { caseChanged } from "./CaseNotes";
import { FormSheet } from "./Sheet";
import { savedViewState } from "./TraceBoard";

/** What a trace page knows about the trace on screen, to save it. */
export interface Saveable {
  kind: TraceKind;
  request: TraceRequest | AccountTraceRequest;
  view: TraceView | AccountTraceView;
  /** What is on screen, kept with it; absent: the page's (a trace followed on a board has none
   * of its own, ADR-0074). */
  viewState?: null;
}

export const NEW = "__new__";

/**
 * Saves into the case chosen, making it first when the choice is a new case. A case made here
 * is passed to `created` before the trace is added, so that a retry after a failed add goes into
 * it instead of making another empty case.
 */
export async function saveTraceInCase(
  choice: string,
  newTitle: string,
  cases: CaseSummary[] | null,
  calls: { create: (title: string) => Promise<CaseFile>; add: (id: string) => Promise<CaseFile> },
  created: (c: CaseSummary) => void,
): Promise<{ id: string; title: string; file: CaseFile }> {
  let id = choice;
  let title = cases?.find((c) => c.id === choice)?.title ?? "";
  if (choice === NEW) {
    const c = await calls.create(newTitle);
    id = c.id;
    title = c.title;
    created({ id: c.id, title: c.title, created_at: c.created_at, updated_at: c.updated_at, traces: c.traces.length, annotations: c.annotations.length, findings: c.findings.length });
  }
  return { id, title, file: await calls.add(id) };
}

export function SaveToCase({ save }: { save: Saveable }) {
  const current = useCurrentCase();
  const [open, setOpen] = useState(false);
  const [cases, setCases] = useState<CaseSummary[] | null>(null);
  const [choice, setChoice] = useState<string>("");
  const [title, setTitle] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ id: string; title: string; trace: string } | null>(null);
  // The form opens over the page (review 5: in the results panel its Save button was below the
  // edge of the window); the focus comes back to this button.
  const opener = useRef<HTMLButtonElement>(null);
  const caseSelect = useRef<HTMLSelectElement>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    call("case_list", {}).then(
      (l) => {
        setCases(l.cases);
        const known = current && l.cases.some((c) => c.id === current.id);
        setChoice(known ? current!.id : l.cases[0]?.id ?? NEW);
        // The first choice of the form, once it can be made (it is disabled while the list loads).
        requestAnimationFrame(() => caseSelect.current?.focus());
      },
      (e) => {
        setCases([]);
        setChoice(NEW);
        setError(e);
      },
    );
    // Once per opening.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const button = (
    <button
      type="button"
      className="btn"
      ref={opener}
      onClick={() => {
        setDone(null);
        setOpen(true);
      }}
    >
      Save to case…
    </button>
  );
  if (!open)
    return (
      <>
        {button}
        {done && (
          <p className="small saved-note" role="status" style={{ flexBasis: "100%" }}>
            Saved in case <a href={href({ page: "case", id: done.id })}>{done.title}</a>.{" "}
            <a href={href({ page: "ctrace", id: done.id, trace: done.trace })}>Open the saved trace</a>
          </p>
        )}
      </>
    );

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const { id, title: caseTitle, file } = await saveTraceInCase(
        choice,
        title.trim() || `Investigation ${formatUtcDate(Date.now() / 1000)}`,
        cases,
        {
          create: (t) => call("case_create", { title: t }),
          add: (to) =>
            call("case_add_trace", {
              id: to,
              kind: save.kind,
              request: save.request,
              view: save.view,
              view_state: save.viewState === null ? null : savedViewState(),
              note: note.trim() || null,
            }),
        },
        (c) => {
          // The case now exists: a retry saves into it.
          setCases((l) => [c, ...(l ?? [])]);
          setChoice(c.id);
        },
      );
      // Details given for the reports while the trace was outside a case go with it into a case
      // that has none (ADR-0068); a case's own details are never replaced from here.
      const kept = sessionAbout();
      const withAbout = !aboutEmpty(kept) && aboutEmpty(file.about) ? await call("case_update", { id, about: kept }).catch(() => file) : file;
      caseChanged(withAbout);
      // Saved traces are appended.
      const added = file.traces[file.traces.length - 1]!;
      setCurrentCase({ id, title: caseTitle });
      setDone({ id, title: caseTitle, trace: added.id });
      setOpen(false);
      setNote("");
      setTitle("");
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      {button}
      <FormSheet title="Save to case" onClose={() => setOpen(false)} opener={opener.current} className="save-sheet">
        <form
          className="save-to-case"
          onSubmit={(e) => {
            e.preventDefault();
            if (!busy && cases !== null) void submit();
          }}
        >
          <p className="small muted">
            The case keeps this trace as it is now (with its settings, the chain height and the label data used), so it
            can be reopened, checked and run again later. It is kept on this computer only.
          </p>
          <label className="field">
            <span>Case</span>
            <select ref={caseSelect} value={choice} onChange={(e) => setChoice(e.target.value)} disabled={cases === null}>
              {cases?.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.title} ({c.traces} trace{c.traces === 1 ? "" : "s"})
                </option>
              ))}
              <option value={NEW}>New case…</option>
            </select>
          </label>
          {choice === NEW && (
            <label className="field">
              <span>Name of the new case</span>
              <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder={`Investigation ${formatUtcDate(Date.now() / 1000)}`} maxLength={200} />
            </label>
          )}
          <label className="field">
            <span>Note on this trace (optional)</span>
            <textarea rows={2} value={note} onChange={(e) => setNote(e.target.value)} />
          </label>
          <div className="actions">
            <button type="submit" className="btn primary" disabled={busy || cases === null}>
              {busy ? "Saving…" : "Save"}
            </button>
            <button type="button" className="btn subtle" onClick={() => setOpen(false)}>
              Cancel
            </button>
          </div>
          <ErrorBox error={error} />
        </form>
      </FormSheet>
    </>
  );
}
