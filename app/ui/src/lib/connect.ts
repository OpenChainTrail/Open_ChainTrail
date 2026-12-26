// "Are these wallets connected?" (ADR-0115): the words and the drawing's places for a
// comparison the service made. Nothing is decided here: which links count, how much and who is
// in a group come from the service. The wallets asked about are numbered as they were pasted,
// the ones found between them have letters, so a sentence can name them without long addresses.

import type { AccountChain, Chain, ConnectAddressView, ConnectControlView, ConnectLinkView, ConnectOthersView, ConnectSearchView, ConnectSetAsideView, ConnectView, ConnectWaveView, LinkKind } from "../api/types";
import type { FieldError } from "./formError";
import { CHAIN_NAMES } from "./assets";
import { formatInt, formatUtc, formatUtcTime, plural } from "./format";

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

/** The answer in one sentence, always "probably" for one owner. */
export function headline(v: ConnectView): string {
  const n = v.addresses.filter((a) => a.asked).length;
  const sizes = v.groups.map((g) => g.members.length);
  if (byKey(v)) {
    const one = v.links.some((l) => l.kind === "one_key" && v.groups[0]!.members.every((a) => l.wallets.includes(a)));
    const who = v.answer === "some" ? `${sizes[0]} of the ${n} wallets` : n === 2 ? "both wallets" : `all ${n} wallets`;
    if (sizes.length > 1) return `${sizes.length} groups found: ${list(sizes.map((s) => `${s} wallets`))}, each joined by keys that signed for several of them.`;
    return one ? `One key signed for ${who}.` : `Keys that signed for several of them join ${who}.`;
  }
  if (sizes.length === 0 && v.controls.length > 0) {
    const holders = new Set(v.controls.map((c) => c.holder));
    return holders.size === 1
      ? `${controlText(v.controls, marks(v))}.`
      : `${new Set(v.controls.map((c) => c.over)).size} of the ${n} wallets are under another's full control.`;
  }
  // Joined further out than the search was tried: Low, so not "probably".
  const word = v.groups.some((g) => g.claim.kind !== "fact" && g.claim.confidence === "low") ? "possibly" : "probably";
  // An exchange's customers' wallets have one holder, who is not the person asked about.
  const only = v.groups.length === 1 ? v.groups[0]! : null;
  const owner = only?.maybe_service
    ? "one holder, likely a service such as an exchange"
    : only?.swept_into || only?.emptied_among
      ? "one holder, possibly a service such as an exchange"
      : "one owner";
  const each = v.groups.some((g) => g.maybe_service || g.swept_into || g.emptied_among) ? "one holder" : "one owner";
  switch (v.answer) {
    case "all":
      return n === 2 ? `Both wallets ${word} have ${owner}.` : `All ${n} wallets ${word} have ${owner}.`;
    case "some":
      return sizes.length === 1
        ? `${sizes[0]} of the ${n} wallets ${word} have ${owner}.`
        : `${sizes.length} groups found: ${list(sizes.map((s) => `${s} wallets`))}, each group ${word} with ${each}.`;
    case "weak":
      return "Only weak links: nothing here shows one owner.";
    case "none_found":
      return "No link found between these wallets.";
  }
}

/** "Wallet 2 has full control over wallets 1 and 3", of what one wallet holds. */
export function controlText(of: ConnectControlView[], m: Map<string, string>): string {
  return `${walletsText([of[0]!.holder], m)} has full control over ${walletsText(of.map((c) => c.over), m).replace(/^W/, "w")}`;
}

/** What the right is, and whether the account's own key still has it. */
export function controlMeaning(c: ConnectControlView, m: Map<string, string>): string {
  const over = m.get(c.over);
  return `The key of wallet ${m.get(c.holder)} alone can move everything in wallet ${over} and change who may. ${
    c.own_key ? `Wallet ${over}'s own key can too.` : `Wallet ${over}'s own key alone no longer has that right, though it may still be able to pay.`
  }`;
}

/** What full control does not say. */
export const CONTROL_LIMIT =
  "This is a fact, read from the account as it is now. It does not say who holds the wallets: people give this right to a second key of their own, and a thief takes it. If you did not set it up, treat that wallet as taken over.";

/** Whether the groups rest on keys that signed for several accounts (Tron): proof of control, which is
 * not the same as one owner. */
function byKey(v: ConnectView): boolean {
  return v.chain === "tron" && v.groups.length > 0;
}

/** What the page looks for on a chain where little joins wallets. */
export function chainNote(chain: Chain): string {
  if (chain === "bitcoin") return "";
  return chain === "tron"
    ? "On Tron only one key that signed for two accounts joins them. Full control of one over another is shown as a fact, everything else as dealings."
    : `On ${CHAIN_NAMES[chain]} OpenChainTrail has no tested sign that proves one owner, so it joins no wallets and lists who dealt with whom.`;
}
const unproven = (v: ConnectView) => (v.chain === "bitcoin" ? "" : ` ${chainNote(v.chain)}`);

/** What stands under the headline: what the answer does not say. */
export function underHeadline(v: ConnectView): string {
  switch (v.answer) {
    case "all":
    case "some": {
      const out = outsiders(v);
      if (byKey(v))
        return `Whoever held ${v.links.filter((l) => l.kind === "one_key").length === 1 ? "that key" : "such a key"} could move the funds of each at the time. That is proof of control, not of one person: a service holds the keys of many customers, and a thief can take an owner's rights.${out.length === 0 ? "" : ` ${walletsText(out, marks(v))} ${out.length === 1 ? "is" : "are"} not joined by any key that was seen.`}`;
      const rest = out.length === 0 ? "" : ` ${walletsText(out, marks(v))} ${out.length === 1 ? "does" : "do"} not fit in by any strong sign.`;
      return `This is OpenChainTrail's own conclusion from public payments, not a fact. Who the owner is, the chain does not say.${rest}`;
    }
    case "weak":
      if (v.controls.length > 0) return CONTROL_LIMIT;
      return `They dealt with each other, or with the same address. Different people do that too, and so do two victims of one thief.${unproven(v)}`;
    case "none_found":
      if (v.controls.length > 0) return CONTROL_LIMIT;
      if (v.chain !== "bitcoin") return `That does not mean they are unconnected.${unproven(v)}`;
      return "That does not mean they are unconnected: one person can keep wallets apart so that no payment shows it.";
  }
}

/** Those asked about that are in no group. */
export function outsiders(v: ConnectView): string[] {
  const inGroup = new Set(v.groups.flatMap((g) => g.members));
  return v.addresses.filter((a) => a.asked && !inGroup.has(a.address)).map((a) => a.address);
}

/** The kinds of sign the groups rest on. */
export function groupKinds(v: ConnectView): LinkKind[] {
  const grouped = new Set(v.groups.flatMap((g) => [...g.members, ...g.between]));
  return [...new Set(v.links.filter((l) => isStrong(l) && l.wallets.every((a) => grouped.has(a))).map((l) => l.kind))];
}

/** How "one owner" can be wrong, for the place that says it: by the kinds of sign it rests on. */
export function canBeWrong(kinds: LinkKind[]): string[] {
  const used = new Set(kinds);
  const out: string[] = [];
  if (used.has("one_key")) out.push("One key shows control, not a person: a service signs with its customers' keys, and a thief may hold those of others.");
  if (used.has("spent_together"))
    out.push("Two people who build one transaction together look the same as one owner, as in some trades, a PayJoin or a Lightning channel both pay into.");
  if (used.has("change")) out.push("Which part of a payment was its change is told by its pattern: a payment to two other people can look the same.");
  if (used.has("emptied_together")) out.push("Two people who each empty a wallet to pay one receiver within the hour look like one owner.");
  if (used.has("spent_together") || used.has("emptied_together"))
    out.push("So do the customers of a service that holds their coins, such as an exchange, and the victims of someone who stole the keys of several people.");
  if (used.has("pass_through")) out.push("A service that hands a customer's coins straight back looks the same as the customer.");
  return out;
}

/** Whether a sign joins wallets into a group (Medium or more). */
export function isStrong(s: Pick<ConnectLinkView, "claim">): boolean {
  return s.claim.kind === "fact" || s.claim.confidence !== "low";
}

export const SIGN_NAMES: Record<LinkKind, string> = {
  one_key: "One key runs them",
  first_ether: "Gave the other its first ether",
  spent_together: "Spent together",
  change: "Took the change of its payment",
  emptied_together: "Emptied together",
  pass_through: "Handed back in the same block",
  paid: "One paid the other",
  shared_receiver: "Paid the same address",
};

/** The same for the drawing, which also shows full control. */
export const arcName = (kind: MapArc["kind"]): string => (kind === "control" ? "Full control of one over the other" : SIGN_NAMES[kind]);

/** What happened, in one sentence; the shared address stands beside it. */
export function signText(s: ConnectLinkView, m: Map<string, string>): string {
  const who = walletsText(s.wallets, m);
  switch (s.kind) {
    case "one_key":
      if (!s.via) return `One private key runs ${who.replace("Wallets", "wallets")}: they are two forms of one address.`;
      return `One key signed transactions of ${who.replace("Wallets", "wallets")}. The address below is the key's own.`;
    case "first_ether":
      return `One of ${who.replace("Wallets", "wallets")} gave the other its first ether. Often that is one owner, but people also open wallets for others.`;
    case "spent_together":
      return `${who} were spent together in ${s.tx_count === 1 ? "one transaction" : plural(s.tx_count, "transaction")}, which takes the ${s.wallets.length === 2 ? "keys of both" : "keys of all of them"}.`;
    case "emptied_together":
      return `${who} were each emptied into the same address within the hour${isStrong(s) ? ", and a second sign agrees" : "; nothing else agrees, and two people paying one receiver look the same"}.`;
    case "change": {
      const payers = s.wallets.filter((a) => a !== s.change);
      return `${walletsText([s.change!], m)} took the change of ${s.tx_count === 1 ? "a payment" : plural(s.tx_count, "payment")} by ${walletsText(payers, m).replace(/^Wallet/, "wallet")}.`;
    }
    case "pass_through":
      return `One of ${who.replace("Wallets", "wallets")} only took the other's coins and handed them back in the same block.`;
    case "paid":
      return s.both_ways ? `${who} paid each other.` : `One of ${who.replace("Wallets", "wallets")} paid the other.`;
    case "shared_receiver":
      return `${who} paid the same quiet address.`;
  }
}

/** "31 wallets were emptied into one address on 2026-11-02 between 00:53 and 01:02 UTC." */
export function waveText(w: ConnectWaveView): string {
  const from = formatUtc(w.from_time);
  const day = from.slice(0, 10);
  const same = formatUtc(w.to_time).slice(0, 10) === day;
  const clock = (t: number) => formatUtcTime(t).slice(0, 5);
  const when =
    w.from_time === w.to_time
      ? `on ${day} at ${clock(w.from_time)} UTC, in one block`
      : same
        ? `on ${day} between ${clock(w.from_time)} and ${clock(w.to_time)} UTC`
        : `between ${from} and ${formatUtc(w.to_time)}`;
  return `${formatInt(w.count)} wallets were emptied into one address ${when}.`;
}

function count(s: { tx_count: number }, what: string): string {
  return s.tx_count === 1 ? `one ${what}` : plural(s.tx_count, what);
}

/** Why something they share was not counted. */
export function setAsideText(s: ConnectSetAsideView, m: Map<string, string>): string {
  const who = walletsText(s.used_by, m);
  switch (s.why) {
    case "named":
      return `${who} dealt with an address labelled ${s.entity}. Many people do, so it links nobody.`;
    case "busy":
      return `${who} dealt with a busy address (${formatInt(s.tx_count)} transactions). Many people do, so it links nobody.`;
    case "contract":
      return `${who} used the same contract. Many people do, so it links nobody.`;
    case "payer":
      return `${who} were paid by the same address. Anyone can pay several people, so it links nobody.`;
    case "coin_join":
      return `${who} are together in ${count(s, "CoinJoin")}: strangers build such a transaction together.`;
    case "trade":
      return `${who} signed ${count(s, "transaction")} that ${s.tx_count === 1 ? "looks" : "look"} like a purchase: a buyer and a seller sign it together, so it links nobody.`;
    case "deposit":
      return `${who} signed ${count(s, "transaction")} that ${s.tx_count === 1 ? "looks" : "look"} like the deposit two traders lock up together, as on Bisq, so it links nobody.`;
  }
}

/** What was not read, or not read whole. */
export function limits(v: ConnectView, m = marks(v)): string[] {
  const out: string[] = [];
  const cut = v.addresses.filter((a) => a.asked && !a.whole);
  for (const a of cut)
    if (v.chain !== "bitcoin" && a.read === 0)
      out.push(`Wallet ${m.get(a.address)}: none of its newest movements that were read is a payment that counts here, so an older one can be missing.`);
    else out.push(`Wallet ${m.get(a.address)}: only the newest ${v.chain === "bitcoin" ? `${formatInt(a.read)} of ${plural(a.tx_count, "transaction")}` : plural(a.read, "movement")} were read, so an older link can be missing.`);
  if (v.not_looked_at > 0)
    out.push(`${plural(v.not_looked_at, "more address", "more addresses")} that several of them used ${v.not_looked_at === 1 ? "was" : "were"} not looked at.`);
  if (v.chain === "tron") out.push("Only the newest 200 transactions each wallet sent were checked for the key that signed them.");
  if (v.chain === "tron") out.push("Full control is shown where one of these wallets has it alone, as the accounts stand now: not rights shared by several keys, nor those held by an address you did not paste.");
  if (v.chain !== "bitcoin") out.push("Counted are payments in the chain's own coin and in USDT and USDC from their issuers' own contracts. Other tokens can name a payer who never paid.");
  else out.push("Coins paid to a bare public key, as in Bitcoin's first years, are not filed under an address, so such payments are not seen.");
  return out;
}

/** What an address's own activity says, beside it. */
export function activityText(a: ConnectAddressView): string {
  const n = `${a.at_least ? "at least " : ""}${plural(a.tx_count, "transaction")}`;
  if (a.busy) return `${n}, as busy as a service's wallet`;
  if (a.deposit) return `${n}, emptied as an exchange empties a customer's address`;
  return n;
}

/** How far the search further out went, in one sentence. */
export function searchText(s: ConnectSearchView): string {
  const read = `OpenChainTrail also read ${plural(s.read, "wallet")} you did not paste`;
  switch (s.end) {
    case "joined":
      return `${read}, and through them all of yours are joined.`;
    case "limit":
      return `${read}, the most you allowed, so a longer way between yours can be missing.`;
    case "step_limit":
      return `${read}. Strong signs lead further than the ${plural(s.max_steps, "step")} out you allowed, so a longer way between yours can be missing.`;
    case "nothing_left":
      return s.read === 0 ? "No strong sign leads from yours to any other wallet." : `${read}. No strong sign leads further.`;
    case "stopped":
      return `${read} before you stopped it, so a way between yours can be missing.`;
    case "refused":
      return `${read} before the data source stopped answering, so a way between yours can be missing. Compare again to go on.`;
  }
}

/** What a screen reader is told when the answer comes: the headline with how sure it is. */
export function spokenAnswer(v: ConnectView): string {
  if (v.groups.length === 0) return headline(v);
  const levels = [...new Set(v.groups.map((g) => (g.claim.kind === "fact" ? "" : g.claim.confidence)))].join(" and ");
  return `${headline(v)} Inferred, ${levels} confidence, not a fact.`;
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
  a: string;
  b: string;
  strong: boolean;
  /** How far left the arc bows, in steps. */
  lane: number;
}
export interface ConnectMap {
  rows: MapRow[];
  hubs: MapHub[];
  arcs: MapArc[];
  height: number;
}

export const ROW_H = 44;
const GAP = 18;

/** Wallets in a column, group by group, with the addresses several used in a second column and
 * direct links as arcs at the side. Weak links only where nothing stronger joins the same two. */
export function connectMap(v: ConnectView): ConnectMap {
  const m = marks(v);
  const groupOf = new Map<string, number>();
  v.groups.forEach((g, i) => [...g.members, ...g.between].forEach((a) => groupOf.set(a, i)));
  const shown = v.addresses.filter((a) => m.has(a.address));
  const ordered = [...shown].sort((x, y) => (groupOf.get(x.address) ?? 99) - (groupOf.get(y.address) ?? 99) || Number(y.asked) - Number(x.asked));
  let y = ROW_H / 2;
  let last: number | null | undefined;
  const rows = ordered.map((a): MapRow => {
    const group = groupOf.get(a.address) ?? null;
    if (last !== undefined && group !== last) y += GAP;
    last = group;
    const row = { address: a.address, mark: m.get(a.address)!, asked: a.asked, group, y };
    y += ROW_H;
    return row;
  });
  const at = new Map(rows.map((r) => [r.address, r.y]));
  const hubs = v.links
    .filter((s) => s.via !== null && (isStrong(s) || !s.wallets.every((a) => groupOf.has(a) && groupOf.get(a) === groupOf.get(s.wallets[0]!))))
    .map((s): MapHub => {
      const wave = v.waves.filter((w) => w.to === s.via).sort((p, q) => q.count - p.count)[0];
      const mid = s.wallets.reduce((t, a) => t + (at.get(a) ?? 0), 0) / s.wallets.length;
      return { address: s.via!, mark: m.get(s.via!) ?? null, kind: s.kind, from: s.wallets, strong: isStrong(s), others: wave && s.kind === "emptied_together" ? Math.max(0, wave.count - s.wallets.length) : 0, y: mid };
    })
    .sort((p, q) => p.y - q.y);
  // Hubs keep a row's distance from each other, moved down where they would touch.
  hubs.forEach((h, i) => {
    if (i > 0) h.y = Math.max(h.y, hubs[i - 1]!.y + ROW_H + 8);
  });
  const joined = new Set<string>();
  const arcs: MapArc[] = [];
  const arc = (kind: MapArc["kind"], a: string, b: string, strong: boolean) =>
    arcs.push({ kind, a, b, strong, lane: Math.min(6, Math.max(1, Math.round((at.get(b)! - at.get(a)!) / ROW_H))) });
  for (const c of v.controls) {
    const [a, b] = [c.holder, c.over].sort((p, q) => at.get(p)! - at.get(q)!) as [string, string];
    if (joined.has(`${a}|${b}`)) continue;
    joined.add(`${a}|${b}`);
    arc("control", a, b, true);
  }
  // A sign of several wallets is drawn from each to the next, down the column.
  for (const s of v.links.filter((x) => x.via === null)) {
    const wallets = [...s.wallets].sort((p, q) => at.get(p)! - at.get(q)!);
    const strong = isStrong(s);
    for (const [n, b] of wallets.slice(1).entries()) {
      const a = wallets[n]!;
      const pair = `${a}|${b}`;
      const together = groupOf.has(a) && groupOf.get(a) === groupOf.get(b);
      if (joined.has(pair) || (!strong && together)) continue;
      joined.add(pair);
      arc(s.kind, a, b, strong);
    }
  }
  const bottom = Math.max(y - ROW_H / 2, ...hubs.map((h) => h.y + ROW_H / 2), ROW_H);
  return { rows, hubs, arcs, height: bottom };
}
