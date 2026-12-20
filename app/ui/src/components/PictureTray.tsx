// The picture tray (ADR-0075 point 7): a trace's or a case's pictures in report order, part by
// part. Each can be put earlier or later in its part (dragged, or with its buttons), moved to
// "Your pictures" and back, left out of the reports and put back, cropped (kept as an area: the
// file never changes), given other words, or removed.

import { type DragEvent, useEffect, useId, useState } from "react";
import type { CasePicture, PictureCrop } from "../api/types";
import { hiddenWords } from "../lib/pictureClean";
import type { PictureBytes, PictureSource } from "../lib/pictureSource";
import { MAX_WORDS, type TrayPart, canMoveToOwn, takenText } from "../lib/snips";
import { ErrorBox } from "./bits";
import { CropPicker, usePictureUrl } from "./SnipSheet";

/** A picture's file, read once for the tray. */
function usePictureBytes(source: PictureSource, p: CasePicture): PictureBytes | null {
  const [got, setGot] = useState<PictureBytes | null>(null);
  useEffect(() => {
    let live = true;
    void source.bytes(p).then((b) => {
      if (live) setGot(b);
    });
    return () => {
      live = false;
    };
    // The file never changes: read again only for another picture.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [p.id, p.sha256, source.inCase]);
  return got;
}

function Thumb({ source, p }: { source: PictureSource; p: CasePicture }) {
  const got = usePictureBytes(source, p);
  const url = usePictureUrl(got?.data ?? null, p.format);
  if (got && !got.data) return <p className="warn small">{got.problem}</p>;
  if (!url) return <div className="tray-thumb tray-thumb-wait" aria-hidden="true" />;
  // A crop shows as the part kept: the picture moved and cut to it.
  const c = p.crop;
  const style = c
    ? {
        width: `${(p.width / c.width) * 100}%`,
        marginLeft: `${(-c.x / c.width) * 100}%`,
        marginTop: `${(-c.y / c.width) * 100}%`,
      }
    : undefined;
  return (
    <div className="tray-thumb" style={c ? { aspectRatio: `${c.width} / ${c.height}` } : { aspectRatio: `${p.width} / ${p.height}` }}>
      <img src={url} alt={p.kind === "supplied" ? `Supplied: ${p.words}` : p.shows} style={style} />
    </div>
  );
}

function CropEditor({ source, p, onDone }: { source: PictureSource; p: CasePicture; onDone: (c: PictureCrop | null | "whole") => void }) {
  const got = usePictureBytes(source, p);
  const url = usePictureUrl(got?.data ?? null, p.format);
  const [crop, setCrop] = useState<PictureCrop | null>(p.crop ?? null);
  if (!url) return null;
  return (
    <div className="tray-crop">
      <CropPicker url={url} size={p} crop={crop} onCrop={setCrop} label={`Crop: ${p.shows || p.words}`} />
      <p className="small muted">Drag out the part to show. The picture as taken is kept, with its fingerprint; the reports print the part and say so.</p>
      <div className="actions">
        <button type="button" className="btn primary" disabled={!crop} onClick={() => onDone(crop)}>
          Keep this part
        </button>
        {p.crop && (
          <button type="button" className="btn" onClick={() => onDone("whole")}>
            Show all of it
          </button>
        )}
        <button type="button" className="btn subtle" onClick={() => onDone(null)}>
          Cancel
        </button>
      </div>
    </div>
  );
}

function TrayItem({
  source,
  p,
  part,
  index,
  onMove,
  onError,
}: {
  source: PictureSource;
  p: CasePicture;
  part: TrayPart<CasePicture>;
  index: number;
  onMove: (from: number, to: number) => void;
  onError: (e: unknown) => void;
}) {
  const id = useId();
  const [words, setWords] = useState(p.words);
  const [cropping, setCropping] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => setWords(p.words), [p.words]);
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      onError(e);
    } finally {
      setBusy(false);
    }
  };
  const leftOut = Boolean(p.left_out);
  const n = part.pictures.length;
  return (
    <li
      className="tray-item"
      data-picture={p.id}
      draggable={!leftOut && n > 1}
      onDragStart={(e: DragEvent<HTMLLIElement>) => {
        e.dataTransfer.setData("application/x-chaintrail-picture", JSON.stringify({ part: part.key, index }));
        e.dataTransfer.effectAllowed = "move";
      }}
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes("application/x-chaintrail-picture")) e.preventDefault();
      }}
      onDrop={(e) => {
        const raw = e.dataTransfer.getData("application/x-chaintrail-picture");
        if (!raw) return;
        e.preventDefault();
        const from = JSON.parse(raw) as { part: string; index: number };
        if (from.part === part.key && from.index !== index) onMove(from.index, index);
      }}
    >
      <Thumb source={source} p={p} />
      <div className="tray-text">
        <p className="tray-caption">
          {p.kind === "supplied" ? "Supplied by you" : p.shows}
          {p.kind === "view" && <span className="muted">, {takenText(p.taken_at, false)}</span>}
          {p.crop && <span className="muted"> (a part of it)</span>}
        </p>
        <label className="field" htmlFor={`${id}-words`}>
          <span className="small">{p.kind === "supplied" ? "What it shows, in your words" : "Your words"}</span>
          <textarea
            id={`${id}-words`}
            rows={2}
            maxLength={MAX_WORDS}
            value={words}
            disabled={busy}
            onChange={(e) => setWords(e.target.value)}
            onBlur={() => {
              if (words.trim() !== p.words) void run(() => source.change(p, { words, previousWords: p.words }));
            }}
          />
        </label>
        <p className="small muted mono" title="SHA-256 of the picture as kept: the reports and the evidence bundle print it">
          SHA-256 {p.sha256.slice(0, 16)}…
        </p>
        {p.hidden && (
          <p className="small muted" data-act="picture-hidden">
            {p.hidden.kept
              ? `Kept with the details its file hides (${hiddenWords(p.hidden.found)}), as you chose: they go with it into reports and exports.`
              : `The details its file hid (${hiddenWords(p.hidden.found)}) were taken out when it was added.`}
          </p>
        )}
        {cropping ? (
          <CropEditor
            source={source}
            p={p}
            onDone={(c) => {
              setCropping(false);
              if (c === "whole") void run(() => source.change(p, { whole: true }));
              else if (c) void run(() => source.change(p, { crop: c }));
            }}
          />
        ) : (
          <div className="tray-actions" role="group" aria-label={`Picture ${index + 1} of ${n}`}>
            {!leftOut && (
              <>
                <button type="button" className="btn small" disabled={busy || index === 0} onClick={() => onMove(index, index - 1)}>
                  Earlier
                </button>
                <button type="button" className="btn small" disabled={busy || index === n - 1} onClick={() => onMove(index, index + 1)}>
                  Later
                </button>
              </>
            )}
            {p.kind === "view" && !leftOut && (
              <button type="button" className="btn small" disabled={busy} onClick={() => void run(() => source.change(p, { own: canMoveToOwn(p) }))}>
                {canMoveToOwn(p) ? "Move to Your pictures" : "Back to where it belongs"}
              </button>
            )}
            <button type="button" className="btn small" disabled={busy} data-act="picture-leave-out" onClick={() => void run(() => source.change(p, { left_out: !leftOut }))}>
              {leftOut ? "Put back in the reports" : "Leave out of the reports"}
            </button>
            <button type="button" className="btn small" disabled={busy} onClick={() => setCropping(true)}>
              Crop…
            </button>
            {removing ? (
              <>
                <button type="button" className="btn small" disabled={busy} data-act="picture-remove" onClick={() => void run(() => source.remove(p))}>
                  Remove it for good
                </button>
                <button type="button" className="btn small subtle" disabled={busy} onClick={() => setRemoving(false)}>
                  Keep it
                </button>
              </>
            ) : (
              <button type="button" className="btn small subtle" disabled={busy} onClick={() => setRemoving(true)}>
                Remove…
              </button>
            )}
          </div>
        )}
      </div>
    </li>
  );
}

/** The tray: each part with its pictures in report order. */
export function PictureTray({ source, parts, empty }: { source: PictureSource; parts: TrayPart<CasePicture>[]; empty: string }) {
  const [error, setError] = useState<unknown>(null);
  if (parts.length === 0) return <p className="muted small">{empty}</p>;
  const move = (part: TrayPart<CasePicture>, from: number, to: number) => {
    const ids = part.pictures.map((p) => p.id);
    const [x] = ids.splice(from, 1);
    ids.splice(Math.max(0, Math.min(to, ids.length)), 0, x!);
    setError(null);
    source.order(ids).catch(setError);
  };
  return (
    <div className="picture-tray" data-act="picture-tray">
      {parts.map((part) => (
        <section key={part.key} className="tray-part" data-part={part.key}>
          <h4>{part.title}</h4>
          <ol>
            {part.pictures.map((p, i) => (
              <TrayItem key={p.id} source={source} p={p} part={part} index={i} onMove={(a, b) => move(part, a, b)} onError={setError} />
            ))}
          </ol>
        </section>
      ))}
      <ErrorBox error={error} />
    </div>
  );
}
