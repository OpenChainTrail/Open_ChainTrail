// Where a trace's pictures are kept (ADR-0075): in the case the trace is saved in, or, for a
// trace outside a case, in this window until ChainTrail closes. One interface for both, so the
// board, the tray and the reports read and change them the same way.

import { call } from "../api/client";
import type { CaseFile, CasePicture, PictureCrop } from "../api/types";
import { type NewPicture, changeHeld, dropHeld, fromBase64, heldPictures, holdPicture, orderHeld, toBase64 } from "./snips";

/** A picture's file as read: null with the reason when it is gone or no longer gives its
 * fingerprint. */
export interface PictureBytes {
  data: Uint8Array | null;
  problem: string | null;
}

export interface PictureChange {
  words?: string;
  /** The words the editor started from (a case refuses a change made over another one). */
  previousWords?: string;
  left_out?: boolean;
  crop?: PictureCrop;
  whole?: boolean;
  own?: boolean;
}

export interface PictureSource {
  /** Kept in a case (else in this window). */
  inCase: boolean;
  /** Where a new picture is kept, in words. */
  where: string;
  list: CasePicture[];
  /** `keepDetails`: keep the file as it is, with the details a camera or phone hides in it
   * (only when the person ticks it, ADR-0090; else the case takes them out). */
  add(rec: NewPicture, data: Uint8Array, keepDetails?: boolean): Promise<string | null>;
  bytes(p: CasePicture): Promise<PictureBytes>;
  change(p: CasePicture, c: PictureChange): Promise<void>;
  /** The investigator's order for one part's pictures. */
  order(ids: string[]): Promise<void>;
  remove(p: CasePicture): Promise<void>;
}

const CASE_WHERE = "It is kept in this case, with its fingerprint.";
const HELD_WHERE = "It is kept until OpenChainTrail closes; save the trace to a case to keep it with the trace.";

/** The pictures of one saved trace of a case (`trace`), or all the case's (`null`). */
export function caseSource(file: CaseFile, trace: string | null, update: (f: CaseFile) => void): PictureSource {
  const list = (file.pictures ?? []).filter((p) => trace === null || p.trace === trace);
  return {
    inCase: true,
    where: CASE_WHERE,
    list,
    async add(rec, data, keepDetails = false) {
      try {
        update(
          await call("case_picture_add", {
            id: file.id,
            kind: rec.kind,
            trace: rec.trace ?? null,
            view: rec.view ?? null,
            lead: rec.lead ?? null,
            follow: rec.follow ?? null,
            points: rec.points ?? [],
            shows: rec.shows,
            words: rec.words,
            taken_at: rec.taken_at,
            data: toBase64(data),
            keep_details: keepDetails,
          }),
        );
        return null;
      } catch (e) {
        return e instanceof Error ? e.message : String(e);
      }
    },
    async bytes(p) {
      try {
        const v = await call("case_picture_image", { id: file.id, picture: p.id });
        return v.data ? { data: fromBase64(v.data), problem: null } : { data: null, problem: v.problem ?? "Its file could not be read." };
      } catch (e) {
        return { data: null, problem: e instanceof Error ? e.message : String(e) };
      }
    },
    async change(p, c) {
      update(
        await call("case_picture_update", {
          id: file.id,
          picture: p.id,
          words: c.words ?? null,
          previous_words: c.previousWords ?? null,
          left_out: c.left_out ?? null,
          crop: c.crop ?? null,
          whole: c.whole ?? false,
          own: c.own ?? null,
        }),
      );
    },
    async order(ids) {
      update(await call("case_pictures_order", { id: file.id, pictures: ids }));
    },
    async remove(p) {
      update(await call("case_picture_remove", { id: file.id, picture: p.id }));
    },
  };
}

/** The pictures kept in this window for a trace outside a case. */
export function heldSource(key: string): PictureSource {
  const list = heldPictures(key);
  return {
    inCase: false,
    where: HELD_WHERE,
    list,
    async add(rec, data) {
      const r = holdPicture(key, rec, data);
      return typeof r === "string" ? r : null;
    },
    async bytes(p) {
      const h = heldPictures(key).find((x) => x.id === p.id);
      return h ? { data: h.data, problem: null } : { data: null, problem: "It is no longer kept." };
    },
    async change(p, c) {
      changeHeld(key, p.id, c);
    },
    async order(ids) {
      orderHeld(key, ids);
    },
    async remove(p) {
      dropHeld(key, p.id);
    },
  };
}
