// The sheet a snip opens on (ADR-0075 point 2): the picture, an area to keep dragged out on it,
// the caption the app writes, the investigator's own words, and Keep or Discard. Nothing is kept
// before Keep. The same crop picker crops a kept picture in the tray, where the crop is kept as
// an area and the file never changes.

import { type PointerEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import type { PictureCrop, PictureFormat } from "../api/types";
import { MAX_WORDS, cropFrom, takenText } from "../lib/snips";
import { mimeOf } from "../lib/svgPicture";
import { ErrorBox } from "./bits";
import { FormSheet } from "./Sheet";

/** An object URL for picture bytes, given back when they change or the component goes. */
export function usePictureUrl(bytes: Uint8Array | null, format: PictureFormat): string | null {
  const url = useMemo(() => (bytes ? URL.createObjectURL(new Blob([bytes as BlobPart], { type: mimeOf(format) })) : null), [bytes, format]);
  useEffect(() => () => {
    if (url) URL.revokeObjectURL(url);
  }, [url]);
  return url;
}

/** A picture with an area to drag out on it (a pointer, a finger or a pen). */
export function CropPicker({
  url,
  size,
  crop,
  onCrop,
  label,
}: {
  url: string;
  size: { width: number; height: number };
  crop: PictureCrop | null;
  onCrop: (c: PictureCrop | null) => void;
  label: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ a: { x: number; y: number }; b: { x: number; y: number } } | null>(null);
  const at = (e: PointerEvent<HTMLDivElement>) => {
    const r = box.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const shown = () => {
    const r = box.current?.getBoundingClientRect();
    return { width: r?.width ?? 1, height: r?.height ?? 1 };
  };
  // The area on screen: the one being dragged, else the kept crop.
  const area = (() => {
    if (drag) {
      return { left: Math.min(drag.a.x, drag.b.x), top: Math.min(drag.a.y, drag.b.y), width: Math.abs(drag.a.x - drag.b.x), height: Math.abs(drag.a.y - drag.b.y) };
    }
    if (!crop) return null;
    const s = shown();
    const kx = s.width / size.width;
    const ky = s.height / size.height;
    return { left: crop.x * kx, top: crop.y * ky, width: crop.width * kx, height: crop.height * ky };
  })();
  return (
    <div
      ref={box}
      className="crop-picker"
      data-cropped={crop ? "" : undefined}
      // As wide as fits, and no taller than about half the screen: the box keeps the picture's
      // shape, so a point on it is a point of the picture.
      style={{ aspectRatio: `${size.width} / ${size.height}`, width: `min(100%, calc(44vh * ${size.width} / ${size.height}))` }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        const p = at(e);
        setDrag({ a: p, b: p });
      }}
      onPointerMove={(e) => {
        if (drag) setDrag({ ...drag, b: at(e) });
      }}
      onPointerUp={() => {
        if (!drag) return;
        const c = cropFrom(drag.a, drag.b, shown(), size);
        setDrag(null);
        if (c) onCrop(c);
      }}
      onPointerCancel={() => setDrag(null)}
    >
      <img src={url} alt={label} draggable={false} />
      {area && <div className="crop-area" style={area} aria-hidden="true" />}
    </div>
  );
}

export interface SnipDraft {
  png: Uint8Array;
  width: number;
  height: number;
  /** The app's caption, written from what was chosen on screen. */
  shows: string;
  takenAt: number;
}

export function SnipSheet({
  draft,
  where,
  onKeep,
  onClose,
  opener,
}: {
  draft: SnipDraft;
  /** Where it will be kept, in words. */
  where: string;
  /** Keeps it; an error in words when it could not be kept. */
  onKeep: (words: string, crop: PictureCrop | null) => Promise<string | null>;
  onClose: () => void;
  opener: HTMLElement | null;
}) {
  const id = useId();
  const url = usePictureUrl(draft.png, "png");
  const [crop, setCrop] = useState<PictureCrop | null>(null);
  const [words, setWords] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const keep = async () => {
    setBusy(true);
    setError(null);
    const problem = await onKeep(words, crop);
    setBusy(false);
    if (problem) setError(problem);
    else onClose();
  };
  return (
    <FormSheet title="Keep this picture?" onClose={onClose} opener={opener} className="snip-sheet">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void keep();
        }}
      >
        {url && <CropPicker url={url} size={draft} crop={crop} onCrop={setCrop} label={`The picture: ${draft.shows}`} />}
        <p className="small muted">
          {crop ? "Only the part marked will be kept. " : "Drag out an area on the picture to keep only that part. "}
          {crop && (
            <button type="button" className="linklike" onClick={() => setCrop(null)}>
              Keep all of it
            </button>
          )}
        </p>
        <p className="snip-caption" data-act="snip-caption">
          {draft.shows}, {takenText(draft.takenAt, false)}
        </p>
        <p className="small muted">The app writes this caption from what is chosen on screen; the reports print it with the picture. {where}</p>
        <label className="field" htmlFor={`${id}-words`}>
          <span>Your words (optional)</span>
          <textarea
            id={`${id}-words`}
            rows={2}
            maxLength={MAX_WORDS}
            value={words}
            disabled={busy}
            placeholder="What you want a reader to see in it. Printed under it as your words."
            onChange={(e) => setWords(e.target.value)}
          />
        </label>
        <div className="actions">
          <button type="submit" className="btn primary" disabled={busy} data-act="snip-keep">
            {busy ? "Keeping…" : "Keep"}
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
