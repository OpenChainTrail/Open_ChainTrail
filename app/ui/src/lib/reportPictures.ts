// The investigator's pictures read for a report (ADR-0075): each one's file, checked against its
// fingerprint where it is kept, and the part a crop keeps. Left-out pictures are not read.

import type { CasePicture } from "../api/types";
import type { PictureSource } from "./pictureSource";
import type { FollowedPart, ReportPicture } from "./report";
import { byTrace } from "./snips";
import { croppedPng } from "./svgPicture";

export async function loadReportPictures(source: PictureSource, list: readonly CasePicture[] = source.list): Promise<ReportPicture[]> {
  const out: ReportPicture[] = [];
  for (const p of list) {
    if (p.left_out) continue;
    const got = await source.bytes(p);
    if (!got.data) {
      out.push({ ...p, image: null, problem: got.problem });
      continue;
    }
    if (!p.crop) {
      out.push({ ...p, image: { bytes: got.data, format: p.format, width: p.width, height: p.height }, original: got.data, problem: null });
      continue;
    }
    const part = await croppedPng(got.data, p.format, p.crop).catch(() => null);
    out.push(
      part
        ? { ...p, image: { bytes: part.png, format: "png", width: part.width, height: part.height }, original: got.data, problem: null }
        : { ...p, image: null, original: got.data, problem: "The part to show could not be cut from it on this computer." },
    );
  }
  return out;
}

/** A board's pictures for its report: the first trace's, and each followed trace's the report
 * prints (ADR-0074), read and split by `byTrace`. */
export async function boardPictures(source: PictureSource, followed: readonly FollowedPart[]): Promise<{ pictures: ReportPicture[]; followed: FollowedPart[] }> {
  const all = source.list.length > 0 ? await loadReportPictures(source) : [];
  const split = byTrace(all, new Set(followed.map((f) => f.n)));
  return { pictures: split.first, followed: followed.map((f) => ({ ...f, pictures: split.followed.get(f.n) ?? [] })) };
}
