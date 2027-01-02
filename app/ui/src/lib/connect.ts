// "Are these wallets connected?" (ADR-0115): the words and the drawing's places for a
// comparison the service made. Nothing is decided here: which links count, how much and who is
// in a group come from the service. The wallets asked about are numbered as they were pasted,
// the ones found between them have letters, so a sentence can name them without long addresses.

import type { AccountChain, Chain, ConnectAddressView, ConnectControlView, ConnectGroupView, ConnectLinkView, ConnectOthersView, ConnectSearchView, ConnectSetAsideView, ConnectView, LinkKind } from "../api/types";
import type { FieldError } from "./formError";
import { formatInt, formatUtc, plural } from "./format";

/** The most addresses compared at once (`ct_service::connect::MAX_ADDRESSES`). */
export const MAX_COMPARED = 20;

/** How far the search further out goes: the usual limits and the most a person can set
 * (`ct_service::connect::ConnectLimits`, `MAX_WALLETS`, `MAX_STEPS`). */
export interface Reach {
  wallets: number;
  steps: number;
}
export const USUAL_REACH: Reach = { wallets: 60, steps: 3 };
export const MOST_REACH: Reach = { wallets: 5000, steps: 50 };

/** The limits typed, or what is wrong with one of them. An empty field is the usual limit. */
export function readReach(wallets: string, steps: string): Reach | FieldError<"wallets" | "steps"> {
  const typed = { wallets, steps };
  const out = { ...USUAL_REACH };
  for (const field of ["wallets", "steps"] as const) {
    const s = typed[field].trim();
    if (!s) continue;
    const n = /^\d+$/.test(s) ? Number(s) : 0;
    if (n < 1 || n > MOST_REACH[field])
      return { field, message: `${field === "wallets" ? "Extra wallets to check" : "Steps out from yours"}: give a whole number from 1 to ${MOST_REACH[field]}.` };
    out[field] = n;
  }
  return out;
}

/** The longest the search can take, in words: a wallet took up to a second when it was tried. */
export function reachTime(wallets: number): string {
  const minutes = Math.ceil(wallets / 60);
  return minutes < 2 ? "about a minute" : minutes < 90 ? `about ${minutes} minutes` : `about ${plural(Math.round(minutes / 60), "hour")}`;
}

/** The next larger limits where a limit ended the search: only the one that ended it is raised.
 * Null where none did, or it is at its most. */
export function furtherReach(s: ConnectSearchView): Reach | null {
  const now = { wallets: s.max_wallets, steps: s.max_steps };
  if (s.end === "limit" && now.wallets < MOST_REACH.wallets) return { ...now, wallets: Math.min(now.wallets * 5, MOST_REACH.wallets) };
  if (s.end === "step_limit" && now.steps < MOST_REACH.steps) return { ...now, steps: Math.min(now.steps + 3, MOST_REACH.steps) };
  return null;
}

/** The addresses in pasted text, once each, in order: split at anything no address holds. A
 * bc1 address in capitals, as some QR codes give it, is the same address. */
export function pastedAddresses(text: string): string[] {
  const found = text.split(/[^0-9A-Za-z]+/).filter((x) => x.length >= 26);
  return [...new Set(found.map((x) => (/^(BC1[0-9A-Z]+|0x[0-9a-fA-F]+)$/.test(x) ? x.toLowerCase() : x)))];
}

/** The chain pasted addresses are written for; `null` where they are of several. An 0x address
 * is the same on Ethereum and its rollups, so `evm` says which of them is meant. */
export function pastedChain(addresses: string[], evm: AccountChain = "ethereum"): Chain | null {
  const of = new Set(addresses.map((a): Chain => (a.startsWith("0x") ? evm : /^T.{33}$/.test(a) ? "tron" : "bitcoin")));
  return of.size > 1 ? null : ([...of][0] ?? "bitcoin");
}

/** A to Z, then A2, B2. */
function letter(n: number): string {
  return String.fromCharCode(65 + (n % 26)) + (n < 26 ? "" : String(Math.floor(n / 26) + 1));
}

/** "1", "2" for those asked about; "A", "B" for those found between them that a sign or a group
 * names (the others were read and say nothing). */
export function marks(v: Pick<ConnectView, "addresses" | "groups" | "links">): Map<string, string> {
  const out = new Map<string, string>();
  const named = new Set([...v.groups.flatMap((g) => g.between), ...v.links.flatMap((l) => l.wallets)]);
  let asked = 0;
  let between = 0;
  for (const a of v.addresses) if (a.asked || named.has(a.address)) out.set(a.address, a.asked ? String(++asked) : letter(between++));
  return out;
}

function list(items: string[]): string {
  return items.length < 2 ? (items[0] ?? "") : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;
}

/** "Wallets 1, 2 and A". */
export function walletsText(addresses: string[], m: Map<string, string>): string {
  const order = [...m.keys()];
  const names = [...addresses].sort((x, y) => order.indexOf(x) - order.indexOf(y)).map((a) => m.get(a) ?? a);
  return `${names.length === 1 ? "Wallet" : "Wallets"} ${list(names)}`;
}

/** The answer in one sentence. How sure it is stands beside it (`ownerText` and the group's level). */
export function headline(v: ConnectView): string {
  const n = v.addresses.filter((a) => a.asked).length;
  const sizes = v.groups.map((g) => g.members.length);
  if (sizes.length === 0 && v.controls.length > 0) {
    const holders = new Set(v.controls.map((c) => c.holder));
    return holders.size === 1
      ? `${controlText(v.controls, marks(v))}.`
      : `${new Set(v.controls.map((c) => c.over)).size} of the ${n} wallets are under another's full control.`;
  }
  // Joined further out than the search was tried: Low.
  const are = v.groups.some((g) => g.claim.kind !== "fact" && g.claim.confidence === "low") ? "are possibly connected" : "are connected";
  switch (v.answer) {
    case "all":
      return n === 2 ? `Both wallets ${are}.` : `All ${n} wallets ${are}.`;
    case "some":
      return sizes.length === 1 ? `${sizes[0]} of the ${n} wallets ${are}.` : `${sizes.length} groups of wallets ${are}: ${list(sizes.map(String))} wallets.`;
    case "weak":
      return "Only weak links between these wallets.";
    case "none_found":
      return "No link found between these wallets.";
  }
}

/** Who holds a group, worded as the conclusion it is. An exchange's customers' wallets have one holder,
 * who is not the person asked about; a key that signed for several (Tron) shows control, not one person. */
export function ownerText(v: ConnectView, g: ConnectGroupView): string {
  if (byKey(v)) return v.links.some((l) => l.kind === "one_key" && g.members.every((a) => l.wallets.includes(a))) ? "One key signed for them" : "Shared keys signed for them";
  if (g.maybe_service) return "Likely one service";
  const word = g.claim.kind !== "fact" && g.claim.confidence === "low" ? "Possibly" : "Likely";
  return g.swept_into || g.emptied_among ? `${word} one owner or one service` : `${word} one owner`;
}

/** The one line of caution under the answer, where there is one to give. */
export function caution(v: ConnectView): string | null {
  const over = [...new Set(v.controls.map((c) => c.over))];
  if (over.length > 0) return `If its owner did not set this up, ${walletsText(over, marks(v)).replace(/^W/, "w")} ${over.length === 1 ? "is" : "are"} taken over.`;
  if (v.groups.length > 0 && byKey(v)) return "A service can hold this key.";
  if (v.groups.some((g) => g.maybe_service || g.swept_into || g.emptied_among)) return "These can be customers of one service.";
  if (v.answer === "weak") return "One owner is not shown.";
  if (v.answer === "none_found") return "A link can still exist.";
  return null;
}

/** "Wallet 2 has full control over wallets 1 and 3", of what one wallet holds. */
export function controlText(of: ConnectControlView[], m: Map<string, string>): string {
  return `${walletsText([of[0]!.holder], m)} has full control over ${walletsText(of.map((c) => c.over), m).replace(/^W/, "w")}`;
}

/** Whether the groups rest on keys that signed for several accounts (Tron): proof of control, which is
 * not the same as one owner. */
function byKey(v: ConnectView): boolean {
  return v.chain === "tron" && v.groups.length > 0;
}

/** Those asked about that are in no group. */
export function outsiders(v: ConnectView): string[] {
  const inGroup = new Set(v.groups.flatMap((g) => g.members));
  return v.addresses.filter((a) => a.asked && !inGroup.has(a.address)).map((a) => a.address);
}

/** Whether a sign joins wallets into a group (Medium or more). */
export function isStrong(s: Pick<ConnectLinkView, "claim">): boolean {
  return s.claim.kind === "fact" || s.claim.confidence !== "low";
}

/** What happened, in the words the picture and the list under it both use. */
export const SIGN_NAMES: Record<LinkKind | "control", string> = {
  control: "Full control",
  one_key: "Same key",
  first_ether: "Sent its first ether",
  spent_together: "Spent together",
  change: "Kept the change",
  emptied_together: "Emptied into one wallet",
  pass_through: "Handed back in one block",
  paid: "Sent money",
  shared_receiver: "Paid one wallet",
};

/** The same with how often, where it was more than once. */
export function signName(s: Pick<ConnectLinkView, "kind" | "both_ways" | "tx_count">): string {
  const name = s.kind === "paid" && s.both_ways ? "Sent money both ways" : SIGN_NAMES[s.kind];
  return s.tx_count > 1 && s.kind !== "emptied_together" && s.kind !== "shared_receiver" ? `${name}, ${formatInt(s.tx_count)} times` : name;
}

/** "Wallet 4 to wallet 5" where one of two sent the money, else who shares the sign. */
export function signWallets(s: ConnectLinkView, m: Map<string, string>): string {
  const way = direction(s);
  return way ? `Wallet ${m.get(way[0])} to wallet ${m.get(way[1])}` : walletsText(s.wallets, m);
}

/** Who sent and who received, where a sign of two wallets has one direction. */
function direction(s: ConnectLinkView): [string, string] | null {
  const from = s.kind === "change" ? s.wallets.find((a) => a !== s.change) : s.payer;
  const to = s.kind === "change" ? s.change : s.wallets.find((a) => a !== from);
  return s.wallets.length === 2 && from && to ? [from, to] : null;
}

/** Something they share that was not counted. */
export function setAsideText(s: ConnectSetAsideView, m: Map<string, string>): string {
  const who = walletsText(s.used_by, m);
  const times = "txids" in s && s.tx_count > 1 ? ` ${formatInt(s.tx_count)} times` : "";
  switch (s.why) {
    case "named":
      return `${who} used ${s.entity}.`;
    case "busy":
      return `${who} used one busy address (${s.at_least ? "at least " : ""}${plural(s.tx_count, "transaction")}).`;
    case "contract":
      return `${who} used one contract.`;
    case "payer":
      return `${who} were paid by one address.`;
    case "coin_join":
      return `${who} mixed coins together${times} (CoinJoin).`;
    case "trade":
      return `${who} signed what looks like a purchase together${times}.`;
    case "deposit":
      return `${who} signed what looks like a traders' deposit together${times}.`;
  }
}

/** What was not read, each in one line. */
export function limits(v: ConnectView, m = marks(v)): string[] {
  const cut = v.addresses.filter((a) => a.asked && !a.whole).map((a) => a.address);
  const end = v.search?.end;
  return [
    ...(cut.length > 0 ? [`Older payments of ${walletsText(cut, m).replace(/^W/, "w")} were not read.`] : []),
    ...(v.not_looked_at > 0 || (end && end !== "joined" && end !== "nothing_left") ? ["Not every route was checked."] : []),
  ];
}

/** What an address's own activity says, beside it. */
export function activityText(a: ConnectAddressView): string {
  const n = `${a.at_least ? "at least " : ""}${plural(a.tx_count, "transaction")}`;
  if (a.busy) return `${n}, as busy as a service's wallet`;
  if (a.deposit) return `${n}, emptied as an exchange empties a customer's address`;
  return n;
}

/** What a screen reader is told when the answer comes: the headline with how sure it is. */
export function spokenAnswer(v: ConnectView): string {
  if (v.groups.length === 0) return headline(v);
  const levels = [...new Set(v.groups.map((g) => (g.claim.kind === "fact" ? "" : g.claim.confidence)))].join(" and ");
  return `${headline(v)} ${[...new Set(v.groups.map((g) => ownerText(v, g)))].join(", ")}: inferred, ${levels} confidence.`;
}

/** The wallets each of those pasted leads to, without the ones the groups list. */
export function furtherOthers(v: ConnectView): ConnectOthersView[] {
  const told = new Set(v.groups.flatMap((g) => g.between));
  return (v.search?.others ?? []).filter((o) => o.count > o.others.length || o.others.some((a) => !told.has(a)));
}

/** The wallets of a list added to those pasted, as many as fit. */
export function withThese(v: ConnectView, others: string[]): string[] {
  const asked = v.addresses.filter((a) => a.asked).map((a) => a.address);
  return [...asked, ...others.filter((o) => !asked.includes(o))].slice(0, MAX_COMPARED);
}

// ---- the drawing --------------------------------------------------------------------------

export interface MapRow {
  address: string;
  mark: string;
  asked: boolean;
  /** The group it is in (its place in `ConnectView.groups`), or null. */
  group: number | null;
  /** The middle of its card. */
  y: number;
}
export interface MapHub {
  address: string;
  /** Its mark, where it is one of the wallets too. */
  mark: string | null;
  kind: LinkKind;
  /** Wallets that belong to it. */
  from: string[];
  strong: boolean;
  /** How many other wallets were emptied into it in the same go. */
  others: number;
  y: number;
}
export interface MapArc {
  kind: LinkKind | "control";
  /** The upper and the lower of the two. */
  a: string;
  b: string;
  strong: boolean;
  /** Which ends have an arrowhead: money, or the right to move it, went there. None where both signed. */
  heads: ("a" | "b")[];
  text: string;
  /** 0: the two are neighbours, joined by a straight line between their cards. Else how far left it bows. */
  lane: number;
}
export interface ConnectMap {
  rows: MapRow[];
  hubs: MapHub[];
  arcs: MapArc[];
  lanes: number;
  height: number;
}

export const CARD_H = 52;
/** From one card's middle to the next: room between them for the line and its name. */
export const ROW_H = 98;
/** Above the first card of a group, for the group's own name. */
export const BAND_TOP = 34;
const BAND_GAP = 46;

/** Wallets so that those with a link stand under each other, as far as one column can: a line is followed
 * from its end, strong links first. */
function inOrder(wallets: string[], links: readonly { wallets: string[]; strong: boolean }[], after?: string): string[] {
  const left = new Set(wallets);
  const near = (a: string, strong: boolean) => links.filter((l) => l.strong === strong && l.wallets.includes(a)).flatMap((l) => l.wallets);
  const next = (a: string | undefined, strong: boolean) => (a === undefined ? undefined : near(a, strong).find((b) => left.has(b)));
  const degree = (a: string) => new Set(near(a, true).filter((b) => b !== a)).size || 99;
  const out: string[] = [];
  while (left.size > 0) {
    let run: string[] = [];
    const add = (a: string, end: "head" | "tail") => {
      left.delete(a);
      run = end === "tail" ? [...run, a] : [a, ...run];
    };
    const last = out[out.length - 1] ?? after;
    add(next(last, true) ?? next(last, false) ?? [...left].reduce((p, q) => (degree(q) < degree(p) ? q : p)), "tail");
    for (let grown = true; grown; ) {
      grown = false;
      for (const strong of [true, false])
        for (const end of ["tail", "head"] as const) {
          const a = grown ? undefined : next(end === "tail" ? run[run.length - 1] : run[0], strong);
          if (a === undefined) continue;
          add(a, end);
          grown = true;
        }
    }
    out.push(...run);
  }
  return out;
}

/** Wallets in a column, group by group, with the addresses several used in a second column. Neighbours are
 * joined by a straight line, others by an arc at the side. One line for two wallets, the strongest; a weak
 * one inside a group only between neighbours. */
export function connectMap(v: ConnectView): ConnectMap {
  const m = marks(v);
  const groupOf = new Map<string, number>();
  v.groups.forEach((g, i) => [...g.members, ...g.between].forEach((a) => groupOf.set(a, i)));
  const shown = v.addresses.filter((a) => m.has(a.address));
  const asked = new Map(shown.map((a) => [a.address, a.asked]));
  const direct = [
    ...v.controls.map((c) => ({ wallets: [c.holder, c.over], strong: true })),
    ...v.links.filter((l) => l.via === null).map((l) => ({ wallets: l.wallets, strong: isStrong(l) })),
  ];
  let y = 0;
  const rows: MapRow[] = [];
  for (const group of [...v.groups.keys(), null]) {
    const of = shown.map((a) => a.address).filter((a) => (groupOf.get(a) ?? null) === group);
    if (of.length === 0) continue;
    y += (rows.length > 0 ? BAND_GAP : 0) + (group === null ? 0 : BAND_TOP);
    for (const a of inOrder(of, direct, rows[rows.length - 1]?.address)) {
      rows.push({ address: a, mark: m.get(a)!, asked: asked.get(a)!, group, y: y + CARD_H / 2 });
      y += ROW_H;
    }
    y -= ROW_H - CARD_H - (group === null ? 0 : 14);
  }
  const place = new Map(rows.map((r, i) => [r.address, i]));
  const at = (a: string) => rows[place.get(a)!]!.y;
  const together = (a: string, b: string) => groupOf.has(a) && groupOf.get(a) === groupOf.get(b);
  const hubs = v.links
    .filter((s) => s.via !== null && (isStrong(s) || !s.wallets.every((a) => together(a, s.wallets[0]!))))
    .map((s): MapHub => {
      const wave = v.waves.filter((w) => w.to === s.via).sort((p, q) => q.count - p.count)[0];
      const mid = s.wallets.reduce((t, a) => t + at(a), 0) / s.wallets.length;
      return { address: s.via!, mark: m.get(s.via!) ?? null, kind: s.kind, from: [...s.wallets].sort((p, q) => at(p) - at(q)), strong: isStrong(s), others: wave && s.kind === "emptied_together" ? Math.max(0, wave.count - s.wallets.length) : 0, y: mid };
    })
    .sort((p, q) => p.y - q.y);
  // Hubs keep a distance from each other, moved down where they would touch.
  hubs.forEach((h, i) => {
    if (i > 0) h.y = Math.max(h.y, hubs[i - 1]!.y + CARD_H + 20);
  });
  const joined = new Set<string>();
  const arcs: MapArc[] = [];
  const arc = (kind: MapArc["kind"], of: string[], strong: boolean, to: string[], text: string) => {
    const [a, b] = [...of].sort((p, q) => place.get(p)! - place.get(q)!) as [string, string];
    const beside = place.get(b)! - place.get(a)! === 1;
    if (joined.has(`${a}|${b}`) || (!strong && together(a, b) && !beside)) return;
    joined.add(`${a}|${b}`);
    arcs.push({ kind, a, b, strong, heads: [...(to.includes(a) ? ["a" as const] : []), ...(to.includes(b) ? ["b" as const] : [])], text, lane: beside ? 0 : 1 });
  };
  for (const c of v.controls) arc("control", [c.holder, c.over], true, [c.over], SIGN_NAMES.control);
  // A sign of several wallets is drawn from each to the next, down the column.
  for (const s of v.links.filter((x) => x.via === null)) {
    const of = [...s.wallets].sort((p, q) => place.get(p)! - place.get(q)!);
    const way = direction(s);
    const to = s.kind === "pass_through" || s.both_ways ? s.wallets : way ? [way[1]] : [];
    for (const [n, b] of of.slice(1).entries()) arc(s.kind, [of[n]!, b], isStrong(s), to, `${signName(s)} · ${formatUtc(s.time).slice(0, 10)}`);
  }
  // Arcs beside each other where they would cross the same rows.
  const bowed = arcs.filter((l) => l.lane > 0).sort((p, q) => at(p.b) - at(p.a) - (at(q.b) - at(q.a)));
  bowed.forEach((l, i) => {
    const taken = new Set(bowed.slice(0, i).filter((k) => at(k.a) < at(l.b) && at(l.a) < at(k.b)).map((k) => k.lane));
    while (taken.has(l.lane)) l.lane += 1;
  });
  return { rows, hubs, arcs, lanes: Math.max(0, ...arcs.map((l) => l.lane)), height: Math.max(y, ...hubs.map((h) => h.y + CARD_H / 2)) };
}
