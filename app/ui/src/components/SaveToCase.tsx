// "Save to case": keeps a trace as it was found (its request, result and what is on screen)
// in a case on this computer, with an optional note.

import { worthOf } from "../lib/worth";
import { useEffect, useRef, useState } from "react";
import { call } from "../api/client";
import type { AccountTraceRequest, AccountTraceView, CaseFile, CaseSummary, TraceKind, TraceRequest, TraceView } from "../api/types";
import { setCurrentCase, useCurrentCase } from "../lib/cases";
import { keepDraft, readDraft } from "../lib/drafts";
import { carryAbout, sessionAbout, noteSavedTo } from "../lib/reportAbout";
import { type HeldPicture, restoreHeld, takeHeld, toBase64, traceKey } from "../lib/snips";
import type { AnyTrace } from "../lib/graph";
import { savedTitle } from "../lib/savedTitle";
import { toTrace } from "../lib/model";
import { freezeAtHand, keptReading } from "../lib/freezeRead";
import { lookFound } from "../lib/autoLook";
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
  /** The person marked the payment as their own: the saved trace says "your" as the live one did. */
  own?: boolean;
}

/** What is on screen, with the mark "this is my own payment" and what the look one step past the
 * deposit address found (`view`'s own) beside it, and what the address paid held when it was read. */
export function keptViewState(own: boolean, view: object): unknown {
  const s = savedViewState();
  const look = lookFound(view);
  const freeze = freezeAtHand(toTrace(view as AnyTrace));
  const worth = worthOf(toTrace(view as AnyTrace));
  return own || look || freeze || worth ? { ...s, ...(own ? { own: true } : {}), ...(look ? { look } : {}), ...(freeze ? { freeze: keptReading(freeze) } : {}), ...(worth ? { worth } : {}) } : s;
}

/** A name for a new case nobody named: the day, numbered where that day's name is taken (before:
 * two cases of one name, and a trace saved into the wrong one). */
export function defaultCaseTitle(cases: readonly Pick<CaseSummary, "title">[] | null, day: string): string {
  const base = `Investigation ${day}`;
  const taken = new Set(cases?.map((c) => c.title));
  if (!taken.has(base)) return base;
  let n = 2;
  while (taken.has(`${base} (${n})`)) n += 1;
  return `${base} (${n})`;
}

/** Whether a case already holds this very result: the same start, direction and moment. */
export function alreadyIn(file: Pick<CaseFile, "traces">, view: Saveable["view"]): boolean {
  const t = toTrace(view);
  return file.traces.some((e) => e.seed === t.seed && e.direction === t.direction && e.generated_at === view.generated_at);
}

export const NEW = "__new__";

/** The pictures kept in this window for a trace, moved into the case it was just saved in as
 * that saved trace's (their time, words, crop and part kept). One that could not be moved stays
 * in this window. The case as the last change left it. */
export async function movePictures(file: CaseFile, trace: string, key: string): Promise<CaseFile> {
  let last = file;
  const failed: HeldPicture[] = [];
  for (const p of takeHeld(key)) {
    try {
      last = await call("case_picture_add", {
        id: file.id,
        kind: "view",
        trace,
        view: p.view ?? null,
        lead: p.lead ?? null,
        follow: p.follow ?? null,
        points: p.points ?? [],
        shows: p.shows,
        words: p.words,
        taken_at: p.taken_at,
        data: toBase64(p.data),
      });
      const added = (last.pictures ?? [])[(last.pictures ?? []).length - 1];
      if (added && (p.crop || p.left_out || p.own))
        last = await call("case_picture_update", { id: file.id, picture: added.id, crop: p.crop ?? null, left_out: p.left_out ?? null, own: p.own ?? null });
    } catch {
      failed.push(p);
    }
  }
  if (failed.length > 0) restoreHeld(key, failed);
  return last;
}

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
  // What is typed here is kept until the trace is saved (`lib/drafts.ts`).
  const draftKey = `save:${traceKey(toTrace(save.view))}`;
  const [draft] = useState(() => readDraft<{ title: string; note: string }>(draftKey));
  const [title, setTitle] = useState(draft?.title ?? "");
  const [note, setNote] = useState(draft?.note ?? "");
  useEffect(() => keepDraft(draftKey, title || note ? { title, note } : null), [draftKey, title, note]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [done, setDone] = useState<{ id: string; title: string; trace: string; of: Saveable["view"] } | null>(null);
  // The form opens over the page (before: in the results panel its Save button was below the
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

  const unnamed = defaultCaseTitle(cases, formatUtcDate(Date.now() / 1000));
  // Said before it is saved a second time into the same case; saving again stays possible.
  const [held, setHeld] = useState<string | null>(null);
  useEffect(() => {
    if (!open || !choice || choice === NEW) return;
    let on = true;
    call("case_get", { id: choice }).then(
      (file) => on && setHeld(alreadyIn(file, save.view) ? choice : null),
      () => {},
    );
    return () => {
      on = false;
    };
  }, [open, choice, save.view]);

  // Saved, the way to the saved trace stands where the button stood: the row keeps its height, and
  // the button no longer offers what has just been done (before: a line of its own under it).
  const kept = done !== null && done.of === save.view ? done : null;
  const button = (
    <>
      {kept && (
        <>
          <a className="btn saved-open" href={href({ page: "ctrace", id: kept.id, trace: kept.trace })} title={`Saved in case ${kept.title}`}>
            <span aria-hidden="true">✓ </span>Open the saved trace
          </a>
          <span className="sr-only" role="status">
            Saved in case {kept.title}.
          </span>
        </>
      )}
      <button type="button" className={kept ? "linklike small" : "btn"} ref={opener} onClick={() => setOpen(true)}>
        {kept ? "Save again…" : "Save to case…"}
      </button>
    </>
  );
  if (!open) return button;

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const { id, title: caseTitle, file } = await saveTraceInCase(
        choice,
        title.trim() || unnamed,
        cases,
        {
          create: (t) => call("case_create", { title: t }),
          add: (to) =>
            call("case_add_trace", {
              id: to,
              kind: save.kind,
              request: save.request,
              view: save.view,
              view_state: save.viewState === null ? null : keptViewState(save.own === true, save.view),
              note: note.trim() || null,
              title: savedTitle(toTrace(save.view)),
            }),
        },
        (c) => {
          // The case now exists: a retry saves into it.
          setCases((l) => [c, ...(l ?? [])]);
          setChoice(c.id);
        },
      );
      // Saved traces are appended.
      const added = file.traces[file.traces.length - 1]!;
      // Details given for the reports while the trace was outside a case go with it (ADR-0068);
      // the name and reference a case already has are never replaced from here.
      const key = traceKey(toTrace(save.view));
      const kept = sessionAbout(key);
      // Details typed for it later, still outside the case, follow it there (`carryAbout`).
      noteSavedTo(id, key, added.id);
      const [carried] = await carryAbout(kept, { get: async () => file, update: (to, trace, about) => call("case_update_trace", { id: to, trace, about }) }, [{ id, trace: added.id }]);
      const withAbout = carried ?? file;
      // The pictures taken of it in this window go with it (ADR-0075); a followed trace saved
      // from its section has none of its own (they stay with the board's first trace).
      caseChanged(save.viewState === null ? withAbout : await movePictures(withAbout, added.id, key));
      setCurrentCase({ id, title: caseTitle });
      setDone({ id, title: caseTitle, trace: added.id, of: save.view });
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
          {held === choice && choice !== NEW && (
            <p className="small" role="status">
              This result is already saved in this case. Saving it again adds a second copy.
            </p>
          )}
          {choice === NEW && (
            <label className="field">
              <span>Name of the new case</span>
              <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder={unnamed} maxLength={200} />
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
