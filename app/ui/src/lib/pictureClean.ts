// The details a camera or phone hides in a picture's file (ADR-0090): where it was taken (a GPS
// position), the camera or phone, a name, the time and more. The case takes them out when a
// picture is added (`cases/pictures/clean.rs`), unless the person chooses to keep the file as it
// is. This is the same cleaner, byte for byte: the sheet uses it to say what a picture holds
// before it is added, and mock mode keeps pictures as the service does. Both are tested on the
// same files (`crates/ct-service/tests/fixtures/pictures`) and give the same bytes.
//
// Taken out at the level of the file's own parts, never by drawing the picture again: what the
// picture shows stays byte for byte. Kept: what draws it and its colours, and a JPEG's
// orientation, written again as the only entry of a new EXIF record.

import type { HiddenKind, PictureFormat } from "../api/types";

/** In the order the app names them. */
const KINDS: readonly HiddenKind[] = ["location", "camera", "author", "other"];

export interface Cleaned {
  bytes: Uint8Array;
  /** In the order of `KINDS`, each once; never empty. */
  found: HiddenKind[];
}

type Found = Set<HiddenKind>;

function list(f: Found): HiddenKind[] {
  return KINDS.filter((k) => f.has(k));
}

/** The file without its hidden details; null when it holds none (kept as it is). */
export function cleanPicture(b: Uint8Array, format: PictureFormat): Cleaned | null {
  const found: Found = new Set();
  const bytes = format === "jpeg" ? cleanJpeg(b, found) : cleanPng(b, found);
  const kinds = list(found);
  return kinds.length > 0 ? { bytes, found: kinds } : null;
}

/** What the hidden details are, in words: "where it was taken, the camera or phone and other
 * details" (the service's `hidden_words`). */
export function hiddenWords(found: readonly HiddenKind[]): string {
  const words = found.map((k) =>
    k === "location"
      ? "where it was taken"
      : k === "camera"
        ? "the camera or phone"
        : k === "author"
          ? "a name"
          : found.length === 1
            ? "details such as the time or the software"
            : "other details",
  );
  if (words.length <= 1) return words[0] ?? "";
  return `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;
}

function startsWith(b: Uint8Array, prefix: readonly number[] | string): boolean {
  const p = typeof prefix === "string" ? ascii(prefix) : prefix;
  if (b.length < p.length) return false;
  for (let i = 0; i < p.length; i++) if (b[i] !== p[i]) return false;
  return true;
}

function ascii(s: string): number[] {
  return [...s].map((c) => c.charCodeAt(0));
}

function contains(b: Uint8Array, needle: readonly number[] | string): boolean {
  const n = typeof needle === "string" ? ascii(needle) : needle;
  if (n.length === 0) return false;
  outer: for (let i = 0; i + n.length <= b.length; i++) {
    for (let j = 0; j < n.length; j++) if (b[i + j] !== n[j]) continue outer;
    return true;
  }
  return false;
}

/** Bytes gathered in order, without a copy per part. */
class Out {
  private parts: Uint8Array[] = [];
  private n = 0;
  push(b: Uint8Array | readonly number[]) {
    const u = b instanceof Uint8Array ? b : Uint8Array.from(b);
    this.parts.push(u);
    this.n += u.length;
  }
  bytes(): Uint8Array {
    const out = new Uint8Array(this.n);
    let at = 0;
    for (const p of this.parts) {
      out.set(p, at);
      at += p.length;
    }
    return out;
  }
}

// ---- JPEG ------------------------------------------------------------------------------

const EXIF = "Exif\0\0";

/** The EXIF record a cleaned JPEG keeps: one entry, its orientation (big-endian TIFF). */
export function orientationSegment(o: number): number[] {
  return [
    0xff, 0xe1, 0x00, 0x22,
    ...ascii(EXIF),
    ...ascii("MM"), 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x01,
    0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01,
    (o >> 8) & 0xff, o & 0xff,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
  ];
}

function cleanJpeg(b: Uint8Array, found: Found): Uint8Array {
  const n = b.length;
  const out = new Out();
  out.push([0xff, 0xd8]);
  let i = 2;
  let exifSeen = false;
  let ended = false;
  while (i < n) {
    if (b[i] !== 0xff) {
      // Bytes where a part should start: not the picture's.
      found.add("other");
      while (i < n && b[i] !== 0xff) i++;
      continue;
    }
    while (i + 1 < n && b[i + 1] === 0xff) i++;
    if (i + 1 >= n) {
      found.add("other");
      i = n;
      break;
    }
    const m = b[i + 1]!;
    if (m === 0xd9) {
      out.push([0xff, 0xd9]);
      i += 2;
      ended = true;
      break;
    }
    if ((m >= 0xd0 && m <= 0xd8) || m === 0x01) {
      out.push([0xff, m]);
      i += 2;
      continue;
    }
    if (m === 0x00 || i + 4 > n) {
      found.add("other");
      i = m === 0x00 ? i + 2 : n;
      continue;
    }
    const len = (b[i + 2]! << 8) | b[i + 3]!;
    if (len < 2) {
      found.add("other");
      i = n;
      break;
    }
    const end = Math.min(i + 2 + len, n);
    const payload = b.subarray(Math.min(i + 4, end), end);
    let keep: boolean;
    const exif = m === 0xe1 && startsWith(payload, EXIF);
    if (m === 0xe0) keep = startsWith(payload, "JFIF\0") && len === 16 && payload[12] === 0 && payload[13] === 0;
    else if (m === 0xe2) keep = startsWith(payload, "ICC_PROFILE\0");
    else if (m === 0xee) keep = startsWith(payload, "Adobe");
    else if (m === 0xe1) {
      if (exif) {
        const info = readExif(payload.subarray(EXIF.length));
        for (const k of info.kinds) found.add(k);
        if (!exifSeen && info.orientation !== null && info.orientation >= 2 && info.orientation <= 8) out.push(orientationSegment(info.orientation));
        exifSeen = true;
      } else xmpKinds(payload, found);
      keep = false;
    } else if (m === 0xed) {
      iptcKinds(payload, found);
      keep = false;
    } else keep = !((m >= 0xe3 && m <= 0xef) || m === 0xfe);
    if (keep) out.push(b.subarray(i, end));
    // An EXIF record counts by what it holds: its orientation alone is no hidden detail.
    else if (!exif) found.add("other");
    i = end;
    if (m === 0xda) {
      // The compressed scan runs to the next marker that is neither a stuffed byte nor a restart.
      let j = i;
      while (j < n) {
        if (b[j] === 0xff && j + 1 < n && (b[j + 1] === 0x00 || (b[j + 1]! >= 0xd0 && b[j + 1]! <= 0xd7))) j += 2;
        else if (b[j] === 0xff) break;
        else j++;
      }
      out.push(b.subarray(i, j));
      i = j;
    }
  }
  // Pictures and records appended after the end of the picture.
  if (ended && i < n) found.add("other");
  return out.bytes();
}

interface ExifInfo {
  kinds: HiddenKind[];
  orientation: number | null;
}

function readExif(t: Uint8Array): ExifInfo {
  const f: Found = new Set();
  let orientation: number | null = null;
  let le: boolean;
  if (startsWith(t, [0x49, 0x49, 0x2a, 0x00])) le = true;
  else if (startsWith(t, [0x4d, 0x4d, 0x00, 0x2a])) le = false;
  else return { kinds: ["other"], orientation: null };
  const u16 = (at: number): number | null => (at + 2 <= t.length ? (le ? t[at]! | (t[at + 1]! << 8) : (t[at]! << 8) | t[at + 1]!) : null);
  const u32 = (at: number): number | null =>
    at + 4 <= t.length ? (le ? (t[at]! | (t[at + 1]! << 8) | (t[at + 2]! << 16) | (t[at + 3]! << 24)) >>> 0 : ((t[at]! << 24) | (t[at + 1]! << 16) | (t[at + 2]! << 8) | t[at + 3]!) >>> 0) : null;
  type Entry = { tag: number; kind: number; count: number; value: number };
  const ifd = (at: number): { entries: Entry[]; next: number } | null => {
    const count = u16(at);
    if (count === null) return null;
    const entries: Entry[] = [];
    for (let k = 0; k < count; k++) {
      const e = at + 2 + 12 * k;
      const tag = u16(e);
      const kind = u16(e + 2);
      const c = u32(e + 4);
      if (tag === null || kind === null || c === null || e + 12 > t.length) return null;
      entries.push({ tag, kind, count: c, value: e + 8 });
    }
    const next = u32(at + 2 + 12 * count);
    return next === null ? null : { entries, next };
  };
  const first = u32(4);
  const ifd0 = first === null ? null : ifd(first);
  if (!ifd0) return { kinds: ["other"], orientation: null };
  // A second directory: a thumbnail of the picture as taken.
  if (ifd0.next !== 0) f.add("other");
  for (const e of ifd0.entries) {
    if (e.tag === 0x0112 && e.kind === 3 && e.count === 1) orientation = u16(e.value);
    else if (e.tag === 0x010f || e.tag === 0x0110) f.add("camera");
    else if (e.tag === 0x013b || e.tag === 0x8298 || e.tag === 0x9c9d) f.add("author");
    else if (e.tag === 0x8825) {
      const at = u32(e.value);
      const gps = at === null ? null : ifd(at);
      if (gps) {
        if (gps.entries.some((g) => g.tag === 0x0002 || g.tag === 0x0004)) f.add("location");
        f.add("other");
      } else f.add("location"); // a position that cannot be read may still be one
    } else if (e.tag === 0x8769) {
      const at = u32(e.value);
      const sub = at === null ? null : ifd(at);
      for (const s of sub?.entries ?? []) {
        if (s.tag === 0xa430) f.add("author");
        else if (s.tag === 0xa431 || s.tag === 0xa433 || s.tag === 0xa434 || s.tag === 0xa435) f.add("camera");
      }
      f.add("other");
    } else f.add("other");
  }
  return { kinds: list(f), orientation };
}

/** The kinds of details XMP text names, by its properties' names. */
function xmpKinds(x: Uint8Array, found: Found) {
  const groups: [HiddenKind, string[]][] = [
    ["location", ["GPSLatitude", "GPSLongitude", "photoshop:City", "Iptc4xmpCore:Location", "LocationCreated", "LocationShown"]],
    ["camera", ["tiff:Make", "tiff:Model", "aux:SerialNumber", "aux:Lens", "exifEX:LensModel", "exifEX:BodySerialNumber"]],
    ["author", ["dc:creator", "dc:rights", "tiff:Artist", "photoshop:Author", "xmpRights:Owner", "Iptc4xmpCore:CreatorContactInfo"]],
  ];
  for (const [kind, names] of groups) if (names.some((n) => contains(x, n))) found.add(kind);
  found.add("other");
}

/** The kinds of details an IPTC record names by its datasets (2:80 by-line, 2:116 copyright;
 * 2:90 city, 2:92 sub-location, 2:95 province, 2:101 country). */
function iptcKinds(x: Uint8Array, found: Found) {
  if (contains(x, [0x1c, 0x02, 0x50]) || contains(x, [0x1c, 0x02, 0x74])) found.add("author");
  if ([0x5a, 0x5c, 0x5f, 0x65].some((d) => contains(x, [0x1c, 0x02, d]))) found.add("location");
  found.add("other");
}

// ---- PNG -------------------------------------------------------------------------------

/** The PNG chunks that draw the picture and its colours. */
const PNG_KEEP = new Set(["IHDR", "PLTE", "IDAT", "IEND", "tRNS", "cHRM", "gAMA", "iCCP", "sBIT", "sRGB", "cICP", "mDCV", "cLLI", "bKGD", "hIST", "pHYs"]);

function cleanPng(b: Uint8Array, found: Found): Uint8Array {
  const n = b.length;
  const out = new Out();
  out.push(b.subarray(0, Math.min(8, n)));
  let i = 8;
  let ended = false;
  while (i + 8 <= n) {
    const len = ((b[i]! << 24) | (b[i + 1]! << 16) | (b[i + 2]! << 8) | b[i + 3]!) >>> 0;
    const kind = String.fromCharCode(b[i + 4]!, b[i + 5]!, b[i + 6]!, b[i + 7]!);
    const end = Math.min(i + 12 + len, n);
    const data = b.subarray(Math.min(i + 8, end), Math.min(i + 8 + len, end));
    // A chunk the picture needs, or one named as needed (an upper-case first letter) that this
    // list does not know: a viewer cannot draw the picture without it.
    const first = b[i + 4]!;
    const keep = PNG_KEEP.has(kind) || (first >= 0x41 && first <= 0x5a);
    if (keep) out.push(b.subarray(i, end));
    else {
      if (kind === "eXIf") for (const k of readExif(data).kinds) found.add(k);
      else if (kind === "tEXt" || kind === "zTXt" || kind === "iTXt") textKinds(kind, data, found);
      found.add("other");
    }
    i = end;
    if (kind === "IEND") {
      ended = true;
      break;
    }
  }
  // Bytes after the end of the picture, or a part too short to be a chunk.
  if (i < n && (ended || i + 8 > n)) found.add("other");
  return out.bytes();
}

function textKinds(kind: string, data: Uint8Array, found: Found) {
  let keyEnd = data.indexOf(0);
  if (keyEnd < 0) keyEnd = data.length;
  const key = String.fromCharCode(...data.subarray(0, keyEnd));
  if (key === "XML:com.adobe.xmp") {
    // An iTXt chunk's text, when not compressed: keyword, NUL, the compression flag, …
    if (kind === "iTXt" && data[keyEnd + 1] === 0) xmpKinds(data.subarray(keyEnd), found);
  } else if (["author", "artist", "copyright", "owner"].includes(key.toLowerCase())) found.add("author");
}
