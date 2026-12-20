// The findings tray over the trace board: while a point of the graph, a lead or a transfer is
// dragged with a case open, the case's findings show along the bottom of the board, with "New
// finding" first. Dropping on one adds what was dragged to it as a record (lib/findingDrop.ts);
// the finding is written up on the case page. Nothing is added without a drop on a finding.
//
// The keyboard way to the same thing is "Add to a finding…" in the details of a selection.

import { type DragEvent, useContext, useEffect, useState } from "react";
import { ApiError } from "../api/client";
import { DRAG_TYPE, DROP_ATTR, type DragState, type Dragged, NEW_FINDING, drag, newFindingTitle, parseDragged } from "../lib/findingDrop";
import { href } from "../lib/route";
import { SavedTraceContext, addToFinding } from "./CaseMemory";
import { CaseContext } from "./CaseNotes";
import { Announce } from "./Announce";

/** How long the note of what was added stays (it can be closed sooner). */
const NOTE_MS = 12_000;

/** Props that make an element a drag source for `dragged`, when a case is open; none otherwise. */
export function useFindingDrag(): (dragged: Dragged | null) => Record<string, unknown> {
  const ctx = useContext(CaseContext);
  return (dragged) =>
    ctx && dragged
      ? {
          draggable: true,
          "data-finding-drag": "",
          onDragStart: (e: DragEvent<HTMLElement>) => {
            e.dataTransfer.setData(DRAG_TYPE, JSON.stringify(dragged));
            // Also as text: dropped in a note or another program, it reads as the ids.
            e.dataTransfer.setData("text/plain", dragged.records.map((r) => ("address" in r ? r.address : "txid" in r ? r.txid : "")).filter(Boolean).join("\n"));
            e.dataTransfer.effectAllowed = "copy";
            drag.start(dragged);
          },
          onDragEnd: () => drag.end(),
        }
      : {};
}

/** The trace on this page as saved in the open case (its id), so its leads can be records. */
export function useSavedTraceInCase(): string | null {
  const ctx = useContext(CaseContext);
  const saved = useContext(SavedTraceContext);
  return ctx && saved && saved.case === ctx.file.id ? saved.trace : null;
}

/** Whether a browser drag carries records of ours. */
function ours(e: DragEvent): boolean {
  return Array.from(e.dataTransfer.types).includes(DRAG_TYPE);
}

export function FindingsTray() {
  const ctx = useContext(CaseContext);
  const [state, setState] = useState<DragState | null>(drag.current());
  const [note, setNote] = useState<{ text: string; finding: string } | null>(null);
  const [error, setError] = useState("");
  useEffect(() => drag.subscribe(setState), []);
  useEffect(() => {
    if (!note) return;
    const t = setTimeout(() => setNote(null), NOTE_MS);
    return () => clearTimeout(t);
  }, [note]);
  const file = ctx?.file ?? null;

  // A drop, from the browser's drag or from the graph's own.
  useEffect(() => {
    if (!file) return;
    return drag.onDrop(async (target, dragged) => {
      setError("");
      setNote(null);
      try {
        const id = await addToFinding(file, target, dragged.records, newFindingTitle(dragged));
        const f = target === NEW_FINDING ? null : file.findings.find((x) => x.id === target);
        setNote({
          finding: id,
          text: f ? `Added ${dragged.name} to finding ${id}, “${f.title}”.` : `Added ${dragged.name} as a new finding, ${id}: write it up on the case page.`,
        });
      } catch (e) {
        setError(`Not added: ${e instanceof ApiError || e instanceof Error ? e.message : String(e)}`);
      }
    });
  }, [file]);

  if (!file) return null;
  const target = (id: string, title: string, sub?: string) => (
    <li key={id}>
      <div
        className={`tray-target${state?.over === id ? " over" : ""}${id === NEW_FINDING ? " new" : ""}`}
        {...{ [DROP_ATTR]: id }}
        onDragEnter={(e) => {
          if (!ours(e)) return;
          e.preventDefault();
          drag.over(id);
        }}
        onDragOver={(e) => {
          if (!ours(e)) return;
          e.preventDefault();
          e.dataTransfer.dropEffect = "copy";
          drag.over(id);
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) drag.over(null);
        }}
        onDrop={(e) => {
          if (!ours(e)) return;
          e.preventDefault();
          const d = drag.current()?.dragged ?? parseDragged(e.dataTransfer.getData(DRAG_TYPE));
          if (d) drag.drop(id, d);
          drag.end();
        }}
      >
        <span className="tray-title">{title}</span>
        {sub && <span className="tray-sub">{sub}</span>}
      </div>
    </li>
  );
  return (
    <>
      {state && (
        <section className="findings-tray" aria-label="Findings of the open case">
          <p className="tray-head">
            Drop {state.dragged.name} on a finding of <strong>{file.title}</strong> to add it there
          </p>
          <ul>
            {target(NEW_FINDING, "+ New finding", "titled after what you drop")}
            {[...file.findings].reverse().map((f) =>
              target(f.id, `${f.id}: ${f.title}`, `${f.records.length} record${f.records.length === 1 ? "" : "s"}`),
            )}
          </ul>
        </section>
      )}
      {!state && (note || error) && (
        <div className={`tray-note${error ? " tray-error" : ""}`} role={error ? "alert" : undefined}>
          <span>{error || note?.text}</span>
          {note && <a href={href({ page: "case", id: file.id })}>Open the case</a>}
          <button
            type="button"
            className="note-close"
            aria-label="Close this note"
            onClick={() => {
              setNote(null);
              setError("");
            }}
          >
            <span aria-hidden="true">×</span>
          </button>
        </div>
      )}
      <Announce text={state ? "" : note?.text} />
    </>
  );
}
