// Snips (ADR-0075): pictures of a trace's views, and pictures the investigator supplied, placed
// in the report by what they show. This module is the record, the caption, the placement and the
// order, as pure functions, and the pictures kept in this window for a trace outside a case.
//
// The caption is written from the record, never read from the picture. The investigator's own
// words are always printed as theirs. A picture's fingerprint is of the file as it was taken: a
// crop is kept as an area and applied where the picture is shown or printed.

import type { CasePicture, PictureCrop, PictureFormat } from "../api/types";
import type { BoardView } from "./boardView";
import { formatInt, formatShare, formatUtc } from "./format";
import { leadPath, nodeById } from "./graph";
import { sha256Hex } from "./sha256";
import type { Trace } from "./model";

/** Longest words of the investigator's on a picture (`cases/pictures.rs`). */
export const MAX_WORDS = 2_000;
/** Most pictures kept in this window for one trace outside a case. */
export const MAX_HELD = 50;
/** Most points a snip records as in view. */
export const MAX_POINTS = 500;
/** Largest picture file, and widest or tallest picture, a case keeps. */
export const MAX_BYTES = 10 * 1024 * 1024;
export const MAX_SIDE = 8_000;

/** The tabs' names in a caption. */
export const VIEW_NAMES: Record<BoardView, string> = {
  story: "Story",
  graph: "Graph",
  route: "Route map",
  river: "River",
  space: "3D",
  timeline: "Timeline",
};

/** Said beside every picture the investigator supplied. */
export const SUPPLIED_NOTE =
  "Supplied by the person making this report. OpenChainTrail did not make or check it; its fingerprint shows only that it is the file they added.";
/** The heading of the part of a trace's report with the pictures placed nowhere else. */
export const OWN_HEADING = "Your pictures";
/** Said under "Your pictures" in a report. */
export const OWN_GUIDE =
  "Pictures the person making this report took of this trace's views in OpenChainTrail. Each caption is written by OpenChainTrail from what was chosen on screen when it was taken; the words under it are theirs. A picture shows a view of the trace: it states nothing the trace above does not.";
/** Said at the start of a case report's part with the supplied pictures. */
export const SUPPLIED_GUIDE =
  "Pictures the person making this report added to the case from elsewhere, for example a service's reply. OpenChainTrail did not make or check them: what each shows is in their words.";
/** The heading of a case report's part with the supplied pictures. */
export const SUPPLIED_HEADING = "Pictures supplied by the person making this report";
/** The heading above a lead's pictures in its details. */
export const LEAD_PICTURES = "Pictures of this lead";

/** A lead's number as the reports give it: largest first, from 1. */
export function leadNumber(t: Trace, index: number): number {
  const order = t.leads.map((l, i) => ({ l, i })).sort((a, b) => (b.l.equiv > a.l.equiv ? 1 : b.l.equiv < a.l.equiv ? -1 : 0));
  return order.findIndex((x) => x.i === index) + 1;
}

/** What a snip shows, in the app's words, from its record: the tab, the lead chosen (with whose
 * trace it is) and how many points the investigator hid. */
export function snipShows(o: {
  view: BoardView;
  /** The trace whose lead was chosen (a followed trace's own, ADR-0074). */
  trace: Trace;
  lead: number | null;
  follow: number | null;
  hidden: number;
}): string {
  const parts = [VIEW_NAMES[o.view]];
  const l = o.lead !== null ? o.trace.leads[o.lead] : undefined;
  if (l && o.lead !== null) {
    const of = o.follow !== null ? ` of trace ${o.follow}, followed on by you` : "";
    parts.push(`lead ${leadNumber(o.trace, o.lead)}${of} (${l.title}, ${formatShare(l.equiv, o.trace.shareBase)} of the traced amount)`);
  }
  if (o.hidden > 0) parts.push(`${formatInt(o.hidden)} point${o.hidden === 1 ? "" : "s"} hidden by you`);
  return parts.join(", ");
}

/** When it was taken: the local time on screen, UTC in a report (as every time there). */
export function takenText(at: number, inReport: boolean): string {
  if (inReport) return `taken ${formatUtc(at)}`;
  const d = new Date(at * 1000);
  return `taken ${d.toLocaleDateString(undefined, { day: "numeric", month: "short" })}, ${d.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}`;
}

/** A picture's title in a report. */
export function pictureTitle(p: CasePicture): string {
  return p.kind === "supplied" ? "Supplied picture" : `Your picture: ${p.shows}`;
}

/** The lines printed under a picture in a report: what it shows and when, the investigator's
 * words as theirs, and its fingerprint. */
export function pictureCaption(p: CasePicture): string[] {
  if (p.kind === "supplied") return [`What it shows, in the words of the person making this report: ${p.words}`, SUPPLIED_NOTE, ...suppliedFingerprint(p)];
  const out = [`${capital(p.shows)}, ${takenText(p.taken_at, true)}${p.crop ? "; a part of the picture as taken" : ""}. Taken in OpenChainTrail; the caption is written from what was chosen on screen, not read from the picture.`];
  if (p.words) out.push(`In the words of the person who took it: ${p.words}`);
  out.push(`SHA-256 of the picture as taken: ${p.sha256}`);
  return out;
}

/** A supplied picture's fingerprint lines: of the file as kept, and, where the details a camera
 * or phone hides in a file were taken out (ADR-0090), of the file as added. */
function suppliedFingerprint(p: CasePicture): string[] {
  const h = p.hidden;
  if (!h) return [`SHA-256 of the file as added: ${p.sha256}`];
  if (h.kept)
    return [`SHA-256 of the file as added: ${p.sha256}. The file keeps the details a camera or phone hides in it, as the person making this report chose.`];
  return [
    `SHA-256 of the file as kept: ${p.sha256}. OpenChainTrail took out the details a camera or phone hides in a file (it may say where and with what a picture was taken); what the picture shows is as added.`,
    ...(h.added_sha256 ? [`SHA-256 of the file as added: ${h.added_sha256}`] : []),
  ];
}

function capital(s: string): string {
  return s ? s[0]!.toUpperCase() + s.slice(1) : s;
}

/** The picture's id without the board's prefix of a followed trace (`t2~a:1x` is `a:1x` of trace 2). */
function localId(id: string, follow: number | undefined): string | null {
  const m = /^t(\d+)~(.*)$/.exec(id);
  if (!m) return follow === undefined ? id : null;
  return Number(m[1]) === follow ? m[2]! : null;
}

/** How far along the chosen lead's route the picture starts: the fewest hops from the start of a
 * point of the route in view. Pictures without a lead, or with none of the route in view, come last. */
export function routePosition(p: CasePicture, t: Trace): number {
  if (p.lead === undefined || p.lead >= t.leads.length) return Infinity;
  const on = leadPath(t, p.lead).nodes;
  let best = Infinity;
  for (const id of p.points ?? []) {
    const local = localId(id, p.follow);
    if (local === null || !on.has(local)) continue;
    const n = nodeById(t, local);
    if (n && n.hop < best) best = n.hop;
  }
  return best;
}

function idNumber(id: string): number {
  return Number(id.slice(1)) || 0;
}

/** Pictures of one part in report order: along the route, then by the time taken; then the
 * investigator's places (`place`), the others filling the places left in that order. */
export function inOrder<P extends CasePicture>(ps: readonly P[], t: Trace | null): P[] {
  const pos = new Map(ps.map((p) => [p.id, t ? routePosition(p, t) : Infinity]));
  const sorted = [...ps].sort((a, b) => pos.get(a.id)! - pos.get(b.id)! || a.taken_at - b.taken_at || idNumber(a.id) - idNumber(b.id));
  const placed = sorted.filter((p) => p.place !== undefined).sort((a, b) => a.place! - b.place!);
  const free = sorted.filter((p) => p.place === undefined);
  const slots: (P | null)[] = sorted.map(() => null);
  for (const p of placed) {
    let i = Math.min(Math.max(p.place! - 1, 0), slots.length - 1);
    while (i < slots.length && slots[i]) i++;
    if (i >= slots.length) i = slots.indexOf(null);
    slots[i] = p;
  }
  return slots.map((s) => s ?? free.shift()!);
}

/** A trace's pictures by where its report prints them (ADR-0075 point 6). */
export interface Placed<P extends CasePicture> {
  /** After the route of a lead drawn as a main route, by the lead's index. */
  main: Map<number, P[]>;
  /** After the trace's 3D picture. */
  space: P[];
  /** In a lead's details, by the lead's index. */
  lead: Map<number, P[]>;
  /** Under "Your pictures" at the end of the trace's part. */
  own: P[];
}

/** Where each picture of one trace goes. `main`: the leads the report draws as main routes;
 * `details`: whether the report prints the leads' details. A picture of a followed trace's lead
 * is placed by `byTrace` first. */
export function placeInTrace<P extends CasePicture>(ps: readonly P[], t: Trace, main: readonly number[], details = true): Placed<P> {
  const out: Placed<P> = { main: new Map(), space: [], lead: new Map(), own: [] };
  const add = (m: Map<number, P[]>, k: number, p: P) => m.set(k, [...(m.get(k) ?? []), p]);
  for (const p of ps) {
    if (p.kind !== "view" || p.left_out) continue;
    const lead = p.lead !== undefined && p.lead < t.leads.length ? p.lead : null;
    if (p.own || p.follow !== undefined) out.own.push(p);
    else if (p.view === "space") out.space.push(p);
    else if (lead !== null && main.includes(lead)) add(out.main, lead, p);
    else if (lead !== null && details) add(out.lead, lead, p);
    else out.own.push(p);
  }
  for (const [k, v] of out.main) out.main.set(k, inOrder(v, t));
  for (const [k, v] of out.lead) out.lead.set(k, inOrder(v, t));
  out.space = inOrder(out.space, null);
  out.own = inOrder(out.own, null);
  return out;
}

/** A board's pictures split between its first trace and the traces followed on from it that the
 * report prints (ADR-0074): a picture of a followed trace's lead goes to that trace, its lead and
 * points as that trace has them; one of a followed trace the report does not print stays with the
 * first trace, under "Your pictures". */
export function byTrace<P extends CasePicture>(ps: readonly P[], printed: ReadonlySet<number>): { first: P[]; followed: Map<number, P[]> } {
  const first: P[] = [];
  const followed = new Map<number, P[]>();
  for (const p of ps) {
    if (p.follow === undefined || !printed.has(p.follow)) {
      first.push(p);
      continue;
    }
    const local: P = { ...p, follow: undefined, points: (p.points ?? []).map((id) => localId(id, p.follow)).filter((x): x is string => x !== null) };
    followed.set(p.follow, [...(followed.get(p.follow) ?? []), local]);
  }
  return { first, followed };
}

/** The tray's parts, in report order, with the pictures of each in order. */
export interface TrayPart<P extends CasePicture> {
  key: string;
  title: string;
  pictures: P[];
}

/** A trace's pictures as the tray lists them: the parts in the order the report prints them. */
export function trayParts<P extends CasePicture>(ps: readonly P[], t: Trace, main: readonly number[]): TrayPart<P>[] {
  const placed = placeInTrace(ps, t, main);
  const out: TrayPart<P>[] = [];
  const leadName = (i: number) => `lead ${leadNumber(t, i)} (${t.leads[i]!.title})`;
  for (const [i, v] of [...placed.main].sort((a, b) => main.indexOf(a[0]) - main.indexOf(b[0])))
    out.push({ key: `main:${i}`, title: `After the main route to ${leadName(i)}`, pictures: v });
  if (placed.space.length > 0) out.push({ key: "space", title: "With the 3D picture", pictures: placed.space });
  for (const [i, v] of [...placed.lead].sort((a, b) => leadNumber(t, a[0]) - leadNumber(t, b[0])))
    out.push({ key: `lead:${i}`, title: `In the details of ${leadName(i)}`, pictures: v });
  if (placed.own.length > 0) out.push({ key: "own", title: OWN_HEADING, pictures: placed.own });
  const out_ = ps.filter((p) => p.left_out);
  if (out_.length > 0) out.push({ key: "left-out", title: "Left out of the reports", pictures: inOrder(out_, null) });
  return out;
}

/** The part a picture can be moved to (and back): "Your pictures", or where it belongs. */
export function canMoveToOwn(p: CasePicture): boolean {
  return p.kind === "view" && !p.own;
}

/** A crop dragged out on a picture shown at `shown` pixels wide: in the picture's own pixels,
 * inside it; null when it is too small to mean a part. */
export function cropFrom(
  a: { x: number; y: number },
  b: { x: number; y: number },
  shown: { width: number; height: number },
  size: { width: number; height: number },
): PictureCrop | null {
  const kx = size.width / Math.max(shown.width, 1);
  const ky = size.height / Math.max(shown.height, 1);
  const clamp = (v: number, max: number) => Math.min(Math.max(v, 0), max);
  const x0 = Math.round(clamp(Math.min(a.x, b.x) * kx, size.width));
  const y0 = Math.round(clamp(Math.min(a.y, b.y) * ky, size.height));
  const x1 = Math.round(clamp(Math.max(a.x, b.x) * kx, size.width));
  const y1 = Math.round(clamp(Math.max(a.y, b.y) * ky, size.height));
  if (x1 - x0 < 8 || y1 - y0 < 8) return null;
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
}

/** The kind and size a picture's own header gives (the checks `cases/pictures.rs` makes). */
export function pictureHeader(b: Uint8Array): { format: PictureFormat; width: number; height: number } | null {
  const png = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  const u32 = (i: number) => ((b[i]! << 24) | (b[i + 1]! << 16) | (b[i + 2]! << 8) | b[i + 3]!) >>> 0;
  if (b.length >= 24 && png.every((x, i) => b[i] === x) && String.fromCharCode(...b.slice(12, 16)) === "IHDR")
    return { format: "png", width: u32(16), height: u32(20) };
  if (b.length >= 4 && b[0] === 0xff && b[1] === 0xd8) {
    let i = 2;
    while (i + 4 <= b.length) {
      if (b[i] !== 0xff) return null;
      const m = b[i + 1]!;
      if (m === 0xff) {
        i += 1;
        continue;
      }
      if ((m >= 0xd0 && m <= 0xd8) || m === 0x01) {
        i += 2;
        continue;
      }
      const len = (b[i + 2]! << 8) | b[i + 3]!;
      if (len < 2) return null;
      if (m >= 0xc0 && m <= 0xcf && m !== 0xc4 && m !== 0xc8 && m !== 0xcc) {
        if (i + 9 > b.length) return null;
        return { format: "jpeg", height: (b[i + 5]! << 8) | b[i + 6]!, width: (b[i + 7]! << 8) | b[i + 8]! };
      }
      i += 2 + len;
    }
  }
  return null;
}

// ---- Pictures kept in this window (a trace outside a case) -----------------------------

/** A picture kept in this window: its record and its file. */
export interface HeldPicture extends CasePicture {
  data: Uint8Array;
}

/** What identifies a trace in this window: its chain, direction, start and when it ran. */
export function traceKey(t: Trace): string {
  return `${t.chain}|${t.direction}|${t.seed}|${t.generatedAt ?? 0}`;
}

const held = new Map<string, HeldPicture[]>();
let nextHeld = 1;
const events = new EventTarget();

export function heldPictures(key: string): HeldPicture[] {
  return held.get(key) ?? [];
}

/** Calls `f` after any change to the pictures kept in this window; returns the way to stop. */
export function onHeldChange(f: () => void): () => void {
  events.addEventListener("change", f);
  return () => events.removeEventListener("change", f);
}

function changed(key: string, list: HeldPicture[]) {
  if (list.length === 0) held.delete(key);
  else held.set(key, list);
  events.dispatchEvent(new Event("change"));
}

/** The new record of a picture, before it is kept. */
export type NewPicture = Omit<CasePicture, "id" | "sha256" | "bytes" | "format" | "width" | "height">;

/** Keeps a picture in this window; an error in words when it cannot be kept. */
export function holdPicture(key: string, rec: NewPicture, data: Uint8Array): HeldPicture | string {
  const list = heldPictures(key);
  if (list.length >= MAX_HELD) return `At most ${MAX_HELD} pictures are kept for a trace outside a case: save it to a case to keep more.`;
  const head = pictureHeader(data);
  if (!head) return "This is not a PNG or JPEG picture.";
  if (data.length > MAX_BYTES || head.width > MAX_SIDE || head.height > MAX_SIDE) return "This picture is too large to keep.";
  const p: HeldPicture = { ...rec, id: `s${nextHeld++}`, ...head, bytes: data.length, sha256: sha256Hex(data), data };
  changed(key, [...list, p]);
  return p;
}

/** Changes a kept picture's words, crop, part or whether it is printed (never its file). */
export function changeHeld(key: string, id: string, patch: Partial<Pick<CasePicture, "words" | "left_out" | "crop" | "own">> & { whole?: boolean }): void {
  const list = heldPictures(key).map((p) => {
    if (p.id !== id) return p;
    const q: HeldPicture = { ...p };
    if (patch.words !== undefined) q.words = patch.words.trim();
    if (patch.left_out !== undefined) q.left_out = patch.left_out || undefined;
    if (patch.whole) q.crop = undefined;
    else if (patch.crop) q.crop = patch.crop;
    if (patch.own !== undefined && Boolean(patch.own) !== Boolean(p.own)) {
      q.own = patch.own || undefined;
      q.place = undefined;
    }
    return q;
  });
  changed(key, list);
}

/** The investigator's order for one part: the first listed takes place 1. */
export function orderHeld(key: string, ids: readonly string[]): void {
  changed(
    key,
    heldPictures(key).map((p) => (ids.includes(p.id) ? { ...p, place: ids.indexOf(p.id) + 1 } : p)),
  );
}

export function dropHeld(key: string, id: string): void {
  changed(
    key,
    heldPictures(key).filter((p) => p.id !== id),
  );
}

/** Pictures that could not be moved into a case, kept in this window again. */
export function restoreHeld(key: string, list: readonly HeldPicture[]): void {
  changed(key, [...heldPictures(key), ...list]);
}

/** The pictures kept for a trace, taken out of this window (they were saved into a case). */
export function takeHeld(key: string): HeldPicture[] {
  const list = heldPictures(key);
  changed(key, []);
  return list;
}

/** Bytes as standard base64 (RFC 4648 with padding), for the case's commands. */
export function toBase64(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
}

export function fromBase64(text: string): Uint8Array {
  const bin = atob(text);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
