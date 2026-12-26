// The case page's pictures (ADR-0075 points 7 and 8): every saved trace's snips in the order the
// case report prints them, and the pictures the investigator supplies from elsewhere (pasted,
// dropped, or chosen with "Add a picture…"), each with their own words, in a part of their own.

import { type DragEvent, useEffect, useId, useRef, useState } from "react";
import { call } from "../api/client";
import type { CaseFile, CasePicture, CaseTraceView, HiddenKind, PictureFormat } from "../api/types";
import { formatInt } from "../lib/format";
import { toTrace } from "../lib/model";
import { cleanPicture, hiddenWords } from "../lib/pictureClean";
import { caseSource } from "../lib/pictureSource";
import { routeLeads } from "../lib/reportSections";
import { MAX_BYTES, MAX_SIDE, MAX_WORDS, SUPPLIED_GUIDE, SUPPLIED_HEADING, type TrayPart, inOrder, pictureHeader, trayParts } from "../lib/snips";
import { ErrorBox, useLoad } from "./bits";
import { caseChanged } from "./CaseNotes";
import { PictureTray } from "./PictureTray";
import { usePictureUrl } from "./SnipSheet";
import { FormSheet } from "./Sheet";

/** A picture from elsewhere, read and checked, waiting for the investigator's words. */
export interface SuppliedDraft {
  data: Uint8Array;
  format: PictureFormat;
  width: number;
  height: number;
  name: string;
  /** The details a camera or phone hides in its file (ADR-0090); empty when it holds none. */
  hidden: HiddenKind[];
}

/** Reads a pasted, dropped or chosen file as a picture the case can keep; a reason in words when
 * it cannot (the checks the case makes again on keeping it). */
export async function readSupplied(f: File): Promise<SuppliedDraft | string> {
  if (f.size > MAX_BYTES) return `The picture is larger than ${formatInt(MAX_BYTES / 1024 / 1024)} MB.`;
  const data = new Uint8Array(await f.arrayBuffer());
  const head = pictureHeader(data);
  if (!head) return "Only PNG and JPEG pictures can be added.";
  if (head.width > MAX_SIDE || head.height > MAX_SIDE) return `The picture is wider or taller than ${formatInt(MAX_SIDE)} pixels.`;
  return { data, ...head, name: f.name, hidden: cleanPicture(data, head.format)?.found ?? [] };
}

/** The picture files among what was pasted or dropped. */
function imageFiles(list: FileList | null | undefined): File[] {
  return [...(list ?? [])].filter((f) => f.type === "image/png" || f.type === "image/jpeg" || /\.(png|jpe?g)$/i.test(f.name));
}

function lower(s: string): string {
  return s.charAt(0).toLowerCase() + s.slice(1);
}

/** The case's pictures as the tray lists them: each saved trace's parts in the order the case
 * report prints the traces, then the supplied pictures. A trace that could not be read lists its
 * pictures in the order taken. */
export function casePictureParts(file: CaseFile, views: ReadonlyMap<string, CaseTraceView | null>): TrayPart<CasePicture>[] {
  const all = file.pictures ?? [];
  const out: TrayPart<CasePicture>[] = [];
  for (const e of file.traces) {
    const ps = all.filter((p) => p.kind === "view" && p.trace === e.id);
    if (ps.length === 0) continue;
    const v = views.get(e.id);
    if (v) {
      const t = toTrace(v.view);
      for (const part of trayParts(ps, t, routeLeads(t))) out.push({ ...part, key: `${e.id}:${part.key}`, title: `${e.title}: ${lower(part.title)}` });
    } else {
      out.push({ key: `${e.id}:all`, title: `${e.title}: in the order taken (the saved trace could not be read)`, pictures: inOrder(ps, null) });
    }
  }
  const supplied = all.filter((p) => p.kind === "supplied");
  const kept = supplied.filter((p) => !p.left_out);
  const left = supplied.filter((p) => p.left_out);
  if (kept.length > 0) out.push({ key: "supplied", title: SUPPLIED_HEADING, pictures: inOrder(kept, null) });
  if (left.length > 0) out.push({ key: "supplied:left-out", title: "Supplied, left out of the reports", pictures: inOrder(left, null) });
  return out;
}

function SuppliedSheet({ file, draft, onClose, opener }: { file: CaseFile; draft: SuppliedDraft; onClose: () => void; opener: HTMLElement | null }) {
  const id = useId();
  const url = usePictureUrl(draft.data, draft.format);
  const [words, setWords] = useState("");
  // Off unless the person ticks it (ADR-0090).
  const [keepDetails, setKeepDetails] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const keep = async () => {
    if (!words.trim()) {
      setError("Say what the picture shows, in your words: the report prints them with it.");
      return;
    }
    setBusy(true);
    setError(null);
    const problem = await caseSource(file, null, caseChanged).add(
      { kind: "supplied", shows: "", words, taken_at: Math.floor(Date.now() / 1000) },
      draft.data,
      draft.hidden.length > 0 && keepDetails,
    );
    setBusy(false);
    if (problem) setError(problem);
    else onClose();
  };
  return (
    <FormSheet title="Add this picture to the case?" onClose={onClose} opener={opener} className="snip-sheet">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void keep();
        }}
      >
        {url && <img className="supplied-preview" src={url} alt={`The picture to add: ${draft.name || "pasted"}`} />}
        <p className="small muted">{SUPPLIED_GUIDE}</p>
        {draft.hidden.length > 0 && (
          <div className="hidden-details" data-act="hidden-details">
            <p className="small">
              <strong>This file also holds {hiddenWords(draft.hidden)}.</strong> OpenChainTrail takes these out when it adds the picture; what the picture shows does
              not change.
            </p>
            <details className="fold">
              <summary className="small">Why</summary>
              <p className="small muted">
                A phone or camera writes these details into the file, often without saying so. Kept, they would go with the picture into every report and
                exported case file, and could tell whoever reads them where you were and what phone you have. Keep the original only if you need them, for
                example as evidence of when a photo was taken.
              </p>
            </details>
            <label className="check small">
              <input type="checkbox" checked={keepDetails} disabled={busy} data-act="keep-details" onChange={(e) => setKeepDetails(e.target.checked)} />
              Keep the original file, with its hidden details (they may say where the picture was taken and with what phone)
            </label>
          </div>
        )}
        <label className="field" htmlFor={`${id}-words`}>
          <span>What it shows, in your words</span>
          <textarea
            id={`${id}-words`}
            rows={3}
            maxLength={MAX_WORDS}
            value={words}
            disabled={busy}
            aria-required="true"
            data-act="supplied-words"
            placeholder="For example: the exchange's reply of 3 May, page 2"
            onChange={(e) => setWords(e.target.value)}
          />
        </label>
        <div className="actions">
          <button type="submit" className="btn primary" disabled={busy} data-act="supplied-keep">
            {busy ? "Adding…" : "Add to the case"}
          </button>
          <button type="button" className="btn subtle" disabled={busy} onClick={onClose}>
            Discard
          </button>
        </div>
        {error && <ErrorBox error={error} />}
      </form>
    </FormSheet>
  );
}

/** The trace views the tray places pictures by: only the saved traces that have pictures. */
function useTraceViews(file: CaseFile) {
  const ids = [...new Set((file.pictures ?? []).flatMap((p) => (p.trace ? [p.trace] : [])))].sort();
  return useLoad(async () => {
    const m = new Map<string, CaseTraceView | null>();
    for (const trace of ids) m.set(trace, await call("case_trace", { id: file.id, trace }).catch(() => null));
    return m;
  }, [file.id, ids.join(",")]);
}

export function CasePictures({ file }: { file: CaseFile }) {
  const views = useTraceViews(file);
  const [draft, setDraft] = useState<SuppliedDraft | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [over, setOver] = useState(false);
  const chooser = useRef<HTMLInputElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const count = (file.pictures ?? []).length;

  const take = async (files: File[]) => {
    setProblem(null);
    const f = files[0];
    if (!f) return;
    const r = await readSupplied(f);
    if (typeof r === "string") setProblem(r);
    else setDraft(r);
  };

  // A picture pasted anywhere on the case page but into a text field (where a paste is text).
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (el?.closest("input, textarea, select, [contenteditable='true']")) return;
      const files = imageFiles(e.clipboardData?.files);
      if (files.length === 0) return;
      e.preventDefault();
      void take(files);
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, []);

  const hasFiles = (e: DragEvent) => e.dataTransfer.types.includes("Files");
  const parts = views.data ? casePictureParts(file, views.data) : null;
  return (
    <section
      className={`panel case-pictures${over ? " drop-over" : ""}`}
      style={{ display: "grid", gap: 12 }}
      data-act="case-pictures"
      onDragOver={(e) => {
        if (!hasFiles(e)) return;
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        if (!hasFiles(e)) return;
        e.preventDefault();
        setOver(false);
        void take(imageFiles(e.dataTransfer.files));
      }}
    >
      <div className="panel-head" style={{ marginBottom: 0 }}>
        <h2>Pictures</h2>
        <span className="muted small">{formatInt(count)}</span>
      </div>
      <p className="muted small">
        Pictures of the saved traces' views, taken with Snip on a trace's board, go into the reports where they belong by what they show, along the route and then by the
        time taken. A picture from elsewhere (a screenshot, a scan of a reply) goes in a part of its own, marked as supplied by you. Paste one, drop it here, or
        choose a file.
      </p>
      <div className="actions">
        <button type="button" className="btn" ref={addButton} data-act="add-picture" onClick={() => chooser.current?.click()}>
          Add a picture…
        </button>
        <input
          ref={chooser}
          type="file"
          accept="image/png,image/jpeg"
          hidden
          data-act="add-picture-file"
          onChange={(e) => {
            void take(imageFiles(e.target.files));
            e.target.value = "";
          }}
        />
      </div>
      {problem && <ErrorBox error={problem} />}
      {count === 0 ? null : parts ? (
        <PictureTray source={caseSource(file, null, caseChanged)} parts={parts} empty="No pictures yet." />
      ) : (
        <p className="muted small">Reading the saved traces the pictures are of…</p>
      )}
      {draft && <SuppliedSheet file={file} draft={draft} onClose={() => setDraft(null)} opener={addButton.current} />}
    </section>
  );
}
