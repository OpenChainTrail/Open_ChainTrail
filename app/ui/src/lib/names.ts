// How a point of a trace is named where there is little room: the Story's step lines, the
// graph's captions, the Route table, the river's ends.
//
// Two rules, both display only (the label itself, its source and its basis are unchanged and
// shown in full in the details and the reports):
// - A court caption is long ("Defendant property, United States v. 280 Virtual Currency
//   Accounts (D.D.C. 1:20-cv-02396)"): in a line it is its first words ("Defendant property"),
//   the whole caption a click away.
// - Where two different addresses in one view carry the same name, each gets its short address
//   ("Defendant property 0x8bb6…1fc5 → Defendant property 0x742b…4ca9"), so the steps and the
//   points can be told apart.
// - Any other long name is cut to what tells it apart: a case's
//   name and year from "Case (2021): …", or the name its document gives the address, the identity before "Likely …: …", a trailing remark in
//   brackets, a web address to its host, and past `LINE_MAX` characters the first words (a
//   name with no spaces keeps its head and its tail). Straight quotes inside a name become
//   curly single ones, so a name in quotes never holds the same quotes.

import { shortId } from "./format";
import type { Trace } from "./model";

/** Captions of US court cases and forfeiture notices: the words before the case's own name. */
const CAPTIONS: RegExp[] = [
  // "Defendant property, United States v. …", "Seized funds, United States v. …"
  /^(.{4,60}?), (?:United States|U\.S\.|USA) v\. /,
  // "Property in a US forfeiture notice (…)", "Property named in a forfeiture case, W.D. Wash. (…)"
  /^(Property (?:named )?in a (?:US )?forfeiture (?:case|notice))[ ,(]/,
];

/** Characters a name may have in a line before it is cut. */
export const LINE_MAX = 40;

/** A label's name for a line: a court caption's first words, a long name cut to what tells it
 * apart, a short one as it is (with curly quotes inside). Display only. */
export function shortLabel(name: string): string {
  // "Property in a US forfeiture case (2026, our no. 60688)": the number tells one case from another.
  const ours = /^Property in a (US forfeiture case) \((?:\d{4}, )?(our no\. \d+)\)$/.exec(name);
  if (ours) return `${ours[1]}, ${ours[2]}`;
  for (const re of CAPTIONS) {
    const m = re.exec(name);
    if (m) return m[1]!;
  }
  // "Sent to a contract that calls itself Seaport": the whole sentence is in the details.
  const contract = /^Sent to a contract that calls itself (.+)$/.exec(name)?.[1];
  if (contract) return `Contract “${clipName(contract, LINE_MAX - 11)}”`;
  // "Colonial Pipeline ransom (2021): the FBI's "Subject Address"": a name a document itself gives
  // the address. Any other words after the year describe it, and the case is what a reader knows:
  // "Silk Road 2012 (per a complaint)", never the first words of a sentence.
  const year = /^(.{3,80}?) \((\d{4})\): (.{3,})$/.exec(name);
  if (year) {
    const own = innerQuotes(year[3]!.replace(/^the /i, ""));
    if (/‘/.test(own) && own.length <= LINE_MAX) return capital(own);
    // That the money was seized there is the answer, not a description: "Colonial Pipeline ransom 2021, seized".
    const seized = /\bseized\b(?: in \d{4})?/.exec(own)?.[0];
    if (seized) return fitSeized(`${year[1]} ${year[2]}, ${seized}`, LINE_MAX);
    const paper = /\b(complaint|affidavit|indictment|warrant)\b/.exec(own)?.[1];
    const known = `${year[1]} ${year[2]}`;
    const said = paper ? `${known} (per ${/^[aeiou]/.test(paper) ? "an" : "a"} ${paper})` : known;
    return said.length <= LINE_MAX ? said : lineName(known, LINE_MAX);
  }
  let n = innerQuotes(name);
  if (n.length <= LINE_MAX) return n;
  // "Likely Bybit (exchange): deposit swept together with 388 other addresses": who first.
  const likely = /^(Likely [^:]{2,60}): ./.exec(n);
  if (likely && likely[1]!.length <= LINE_MAX) return likely[1]!;
  // "Funds at rest (still held as of block 26588489)": the remark in brackets is in the details.
  while (n.length > LINE_MAX) {
    const m = /^(.{3,}?) \([^()]*\)$/.exec(n);
    if (!m) break;
    n = m[1]!;
  }
  if (n.length <= LINE_MAX) return n;
  // A web address: its host.
  const url = /^(?:https?:\/\/)?((?:[a-z0-9-]+\.)+[a-z]{2,})\/\S*$/i.exec(n);
  if (url) return `${url[1]}/…`;
  if (!/\s/.test(n)) return `${n.slice(0, LINE_MAX - 14)}…${n.slice(-12)}`;
  const words = n.slice(0, LINE_MAX - 1);
  const cut = words.lastIndexOf(" ");
  return `${(cut > LINE_MAX / 2 ? words.slice(0, cut) : words).replace(/[\s,;:—–-]+$/, "")}…`;
}

/** Split a sentence around shortened ids so the UI can keep each id in one piece. */
export function shortAddressPieces(text: string): { text: string; address: boolean }[] {
  const pieces: { text: string; address: boolean }[] = [];
  const re = /(?:0x)?[A-Za-z0-9]{2,12}…[A-Za-z0-9]{2,12}/g;
  let from = 0;
  for (const match of text.matchAll(re)) {
    const start = match.index;
    if (start > from) pieces.push({ text: text.slice(from, start), address: false });
    pieces.push({ text: match[0], address: true });
    from = start + match[0].length;
  }
  if (from < text.length) pieces.push({ text: text.slice(from), address: false });
  return pieces.length > 0 ? pieces : [{ text, address: false }];
}

const SEIZED = /^(.+?)( \d{4})?(, seized(?: in \d{4})?)((?: \S{4,8}…\S{4,6})?)$/;

/** A name that says the money was seized, in `max` characters: its year goes first, then its last words, never "seized". */
function fitSeized(name: string, max: number): string {
  const m = SEIZED.exec(name);
  if (!m || name.length <= max) return name;
  // Where the short address leaves no room, the year it was seized in goes before the word itself.
  for (const end of [`${m[3]}${m[4]}`, `, seized${m[4]}`]) {
    const bare = `${m[1]}${end}`;
    if (bare.length <= max) return bare;
    if (end.length + 6 <= max) return `${m[1]!.slice(0, max - end.length - 1).trimEnd()}…${end}`;
  }
  return `${m[1]}${m[3]}${m[4]}`;
}

/** A point name's display cap, shared by 2D and 3D so their words stay equally short. */
export function clipName(name: string, max = 32): string {
  if (name.length <= max) return name;
  const seized = fitSeized(name, max);
  if (seized.length <= max) return seized;
  // A name that ends in the short address telling it from another point of the same name
  // (`distinctNames`) is cut before that address, never through it: three points all reading
  // "Addresses on the affidavit's tr…" could not be told apart.
  const id = / (\S{4,8}…\S{4,6})$/.exec(name);
  // What it is, in brackets, goes before any of its name does: the point's icon says it too.
  const own = (id ? name.slice(0, id.index) : name).replace(/(\S) \([^()]*\)$/, "$1");
  const bare = id ? `${own} ${id[1]}` : own;
  if (bare.length <= max) return bare;
  if (id && id[1]!.length + 6 < max) return `${own.slice(0, max - id[1]!.length - 2).trimEnd()}… ${id[1]}`;
  return `${own.slice(0, max - 1).trimEnd()}…`;
}

const LOW = " (Low)";

/** A name as the 2D and 3D views draw it; `low`: from a label of low confidence, said so (ADR-0083). */
export function drawnName(name: string, low: boolean): string {
  // What a contract calls itself names nobody and takes a line more: the details say it.
  if (/^Contract “/.test(name)) return "Sent to a contract";
  return low ? `${clipName(name, 26)}${LOW}` : clipName(name);
}

/** A name and, at its end, the short address telling it from another of the same name. */
const NAMED_ID = /^(.*) (\S{4,8}…\S{4,6})$/;
/** The short address a name ends in to tell it apart, or null. */
export function idInName(name: string): string | null {
  return NAMED_ID.exec(name)?.[2] ?? null;
}

/** A name for one line of `max` characters. A name that ends in the short address telling it from
 * another of the same name keeps that address: its remark in brackets goes first, then its last
 * words, and at the least the address stands alone. A name without one is cut at a word. */
export function lineName(name: string, max: number): string {
  // That the name is a weak one is never what is cut.
  if (name.endsWith(LOW)) return `${lineName(name.slice(0, -LOW.length), Math.max(1, max - LOW.length))}${LOW}`;
  if (name.length <= max) return name;
  const seized = fitSeized(name, max);
  if (seized.length <= max) return seized;
  const m = NAMED_ID.exec(name);
  if (m) {
    let words = m[1]!.replace(/ \([^()]*\)$|, owner unknown$/, "");
    const id = m[2]!;
    if (words.length + 1 + id.length <= max) return `${words} ${id}`;
    while (words.includes(" ")) {
      words = words.slice(0, words.lastIndexOf(" ")).replace(/[\s,;:—–-]+$/, "");
      if (words.length + 2 + id.length <= max) return `${words}… ${id}`;
    }
    if (id.length <= max) return id;
  }
  const cut = name.slice(0, Math.max(max - 1, 1));
  const word = cut.lastIndexOf(" ");
  return `${(word > max / 2 ? cut.slice(0, word) : cut).replace(/[\s,;:—–-]+$/, "")}…`;
}

/** `"a term"` inside a name as `‘a term’`, and a lone straight quote between letters as `’`. */
export function innerQuotes(name: string): string {
  return name.replace(/"([^"]+)"/g, "‘$1’").replace(/(\p{L})"(\p{L})/gu, "$1’$2");
}

/** A name inside a sentence, in curly double quotes, its own quotes made single ones. */
export function quoted(name: string): string {
  return `“${innerQuotes(name)}”`;
}

/** A label's short name inside a headline: in curly double quotes, unless the name already
 * holds quoted words of its own ("FBI's ‘Subject Address’"), which mark it well enough; quotes
 * inside quotes read as noise. */
export function labelName(name: string): string {
  const n = shortLabel(name);
  return /[‘“]/.test(n) ? n : `“${n}”`;
}

function capital(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Whether `shortLabel` leaves words out (the full name is then shown on click). */
export function isShortened(name: string): boolean {
  return shortLabel(name) !== name;
}

/** A point to name: its name in the view (a label, a lead's title or a short address) and the
 * address it stands for, when it is one. */
export interface Named {
  key: string;
  name: string;
  address: string | null;
}

/** Each point's name for one view: `shortLabel`, and the short address where another address
 * in the view reads the same. A point whose name is its address is left as it is. */
export function distinctNames(points: Named[]): Map<string, string> {
  const addressesOf = new Map<string, Set<string>>();
  for (const p of points) {
    if (!p.address || isAddressName(p)) continue;
    const n = shortLabel(p.name);
    (addressesOf.get(n) ?? addressesOf.set(n, new Set()).get(n)!).add(p.address);
  }
  const out = new Map<string, string>();
  for (const p of points) {
    if (!p.address || isAddressName(p)) {
      out.set(p.key, p.name);
      continue;
    }
    const n = shortLabel(p.name);
    out.set(p.key, (addressesOf.get(n)?.size ?? 0) > 1 ? `${n} ${shortId(p.address, 6, 4)}` : n);
  }
  return out;
}

function isAddressName(p: Named): boolean {
  return !!p.address && (p.name === p.address || p.name === shortId(p.address, 8, 6) || p.name === shortId(p.address, 6, 4));
}

const cache = new WeakMap<Trace, Map<string, string>>();

/** Every point's name for lines in one trace (graph node id → name), worked out once per trace:
 * every view of the trace names a point the same way. */
export function traceNames(t: Trace): Map<string, string> {
  let names = cache.get(t);
  if (!names) {
    names = distinctNames(t.graph.nodes.map((n) => ({ key: n.id, name: n.label.replace(/\n/g, " "), address: n.address })));
    cache.set(t, names);
  }
  return names;
}

/** What a title says after it of a label the trace did not stop on (`possiblyWords` in `leadNames.ts`): the
 * name there is only possible, never the end's. */
const POSSIBLY = /; a (?:[a-z]+-confidence )?label(?: \([^()]*\))? calls it .*$/;

/** The name in the title of an end that has one, "Bitso (exchange)" or "Likely Bitso (exchange):
 * deposit address", or null ("Likely service: deposit address", "Sent to a contract (not
 * identified)"). What it is stands in the last brackets before the colon: a name can have its
 * own ("Chainflip (cross-chain swaps) (bridge)"). */
export function nameInTitle(title: string): string | null {
  return /^(?:Likely )?(.+?) \((?!not identified\))[^()]+\)(?::|$)/.exec(unlistedTitle(title).replace(POSSIBLY, ""))?.[1] ?? null;
}

/** The title of an end at a listed person's deposit address at a service, the listing first (ADR-0165). */
export const listedTitle = (person: string, title: string): string => `On a sanctions list (${person}): ${title}`;

/** A title without the listing it opens with. */
export const unlistedTitle = (title: string): string => title.replace(/^On a sanctions list \(.*?\): /, "");
