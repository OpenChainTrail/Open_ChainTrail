// A forward trace paid into a service that swaps coins from one chain to another, THORChain
// (ADR-0104) or NEAR Intents (ADR-0125): the words said under the Story's answer, at the lead's
// details and in a report. Kinds of knowledge are kept apart wherever this is said: what the
// service's own record states (its statement; NEAR Intents' is written on NEAR's public ledger),
// what the chain paid out on shows (a fact of that chain, read by this app's own reader of it),
// and how the two belong together: the record names the paying transaction, or one payment there
// fits what the record says, which is an inference and said as one. Nothing here changes a lead,
// an amount or an end of the trace: the trace still stops at the service, and "Continue on …"
// starts a new trace on the other chain at the payment out. Of a third service, Bridgers, the Bitcoin
// payment itself says where the money went or came from: lib/bridgers.ts (ADR-0147). A fourth, Relay, writes
// one number on both chains: lib/relay.ts (ADR-0180). Where none of them has a record: lib/ownAddress.ts (ADR-0184).

import type { Chain, SwapOutView, SwapView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { BRIDGERS, bridgersNote } from "./bridgers";
import { formatUnits, formatUnitsShort, formatUtcDate, shortId } from "./format";
import type { Trace } from "./model";
import { OWN_ADDRESS, ownAddressNote } from "./ownAddress";
import { RELAY, relayNote } from "./relay";
import type { Route } from "./route";

/** THORChain's record writes hundred-millionths of a coin, whatever the coin (ADR-0104). */
const RECORD_DECIMALS = 8;

/** How a service and its record are named. */
interface Words {
  what: string;
  /** The record, at the start of a sentence and with the service's name. */
  its: string;
  record: string;
  /** Beside the note's heading: what the note rests on. */
  basis: string;
  read: (payment: string) => string;
  pool: string;
  unchecked: string;
}

const THORCHAIN: Words = {
  what: "a network that swaps coins across chains",
  its: "Its record",
  record: "THORChain's record",
  basis: "its own record",
  read: (payment) =>
    `What was read: THORChain's own record of the payment ${payment}, from one of the network's nodes. What the record says is the network's statement, not a fact of the ledger this trace reads.`,
  pool: "A swap pays out from the network's pooled funds: the payment out is what the network paid for this payment, in another coin, not the same coins. The address paid is the one the sender of the payment in asked for; the ledgers do not say who holds it.",
  unchecked: `The network's record is not among the facts "Check secondary source" checks. No amount and no end in this result was changed by this note.`,
};

const NEAR_LEDGER = "NEAR's public ledger";

const NEAR_INTENTS: Words = {
  what: "a service that swaps coins across chains",
  its: NEAR_LEDGER,
  record: NEAR_LEDGER,
  basis: NEAR_LEDGER,
  read: (payment) =>
    `What was read: ${NEAR_LEDGER}, on which NEAR Intents keeps its accounts, for the payment ${payment}, through FastNEAR's index of it. It is another ledger than the one this trace reads, and what it says of a payment out is what the service wrote there.`,
  pool: "The service pays out from money it holds: the payment out is what it paid for this payment, not the same coins. The address paid is the one the sender of the payment in asked for; the ledgers do not say who holds it.",
  unchecked: `What ${NEAR_LEDGER} says is not among the facts "Check secondary source" checks. No amount and no end in this result was changed by this note.`,
};

const wordsOf = (s: SwapView): Words => (s.service === "NEAR Intents" ? NEAR_INTENTS : THORCHAIN);

export interface SwapOutLine {
  out: SwapOutView;
  /** What the record states and what the chain shows. */
  text: string;
  /** The chain shows a payment that fits, which the record does not name: an inference. */
  inferred: boolean;
  /** Only "possibly" this payment's: followed when asked, never by itself. */
  possible?: boolean;
  /** "shown": the chain shows the payment; "open": not read or not there yet; "differs". */
  state: "shown" | "open" | "differs";
  /** The trace to carry on with, where the chain shows the payment and this app reads that chain. */
  next: { route: Route; label: string } | null;
}

export interface SwapNote {
  found: SwapView;
  /** One short sentence for the screen. */
  short: string;
  /** What it rests on, beside the heading. */
  basis: string;
  /** The row's name under the answer, where it is not "Swapped through …". */
  label?: string;
  /** The heading of its part of a report, where it is not "Swapped through …". */
  heading?: string;
  /** For a table cell beside the end. */
  cell: string;
  outs: SwapOutLine[];
  /** What was read, from whom, and what it does not establish. */
  means: string[];
  /** The trace's leads at the address paid (indexes into `Trace.leads`). */
  leads: number[];
}

export function paidIn(s: SwapView): string {
  return `${formatUnitsShort(s.amount, s.asset.decimals)} ${s.asset.symbol}`;
}

function recorded(o: SwapOutView): string {
  const decimals = o.decimals === undefined ? RECORD_DECIMALS : o.decimals;
  return decimals === null ? `${o.recorded} smallest units of ${o.symbol}` : `${formatUnitsShort(o.recorded, decimals)} ${o.symbol}`;
}

function recipient(o: SwapOutView): string {
  return o.recipient ? shortId(o.recipient) : "an address it writes in a form this app does not know";
}

/** What the payment there is short of the amount in the record, where both are in one unit. */
function shortOf(o: SwapOutView): string {
  if (o.shown.seen !== "paid" || o.decimals !== o.shown.asset.decimals) return "";
  const less = BigInt(o.recorded) - BigInt(o.shown.amount);
  return less > 0n ? `, ${formatUnits(less.toString(), o.decimals)} ${o.shown.asset.symbol} less than the record states` : "";
}

export function timeSpan(seconds: number): string {
  if (seconds < 120) return `${seconds} second${seconds === 1 ? "" : "s"}`;
  return seconds < 7_200 ? `${Math.round(seconds / 60)} minutes` : `${Math.round(seconds / 3_600)} hours`;
}

/** The trace on the other chain: at the paying transaction and its recipient, with the traced
 * part of the payment as its share where the trace followed only a part of the payment in. From a
 * payment the service made (`back`), the payment into it there, traced further back. */
export function swapRoute(s: SwapView, o: SwapOutView): Route | null {
  if (o.shown.seen !== "paid" || o.chain === null || o.tx === null) return null;
  const part = BigInt(s.traced) < BigInt(s.amount) ? o.shown.traced : undefined;
  if (part !== undefined && BigInt(part) <= 0n) return null;
  if (o.chain === "bitcoin") {
    const share = part === undefined ? undefined : Number(part);
    if (share !== undefined && !Number.isSafeInteger(share)) return null;
    return { page: "trace", params: { txid: o.tx, to: o.recipient, direction: "forward", share, run: true } };
  }
  const chain = o.chain;
  const to = s.back ? o.shown.matched?.payee : o.recipient;
  if (!to) return null;
  return {
    page: "atrace",
    chain,
    params: { chain, hash: o.tx, to, token: o.shown.asset.contract ?? undefined, direction: s.back ? "backward" : "forward", share: part, run: true },
  };
}

export function chainName(o: SwapOutView): string {
  return o.chain === null ? o.chain_name : CHAIN_NAMES[o.chain as Chain];
}

function outLine(s: SwapView, o: SwapOutView): SwapOutLine {
  const w = wordsOf(s);
  const where = chainName(o);
  const what = o.refund ? `gave back ${recorded(o)}` : `paid out ${recorded(o)}`;
  const says = `${w.record} says ${w === THORCHAIN ? "it" : s.service} ${what} on ${where} to ${recipient(o)}`;
  const line = (text: string, state: SwapOutLine["state"] = "open", inferred = false, next: SwapOutLine["next"] = null): SwapOutLine => ({ out: o, text, state, inferred, next });
  if (w === THORCHAIN && o.tx === null) return line(`${says}, on its own ledger, which this app does not read.`);
  if (o.chain === null) {
    return line(`${says}. This app does not read ${where}${o.recipient ? ": look the address up in an explorer of that chain" : ""}.`);
  }
  const seen = o.shown;
  if (seen.seen === "not_read") return line(`${says}. ${where} was not read to confirm it: ${seen.reason}`);
  if (seen.seen === "unclear") return line(`${says}. Which payment there that was is not known: ${seen.reason}.`);
  if (seen.seen === "differs") return line(`${says}, but ${where} does not show that payment as recorded: ${seen.reason}`, "differs");
  const paid = `${formatUnitsShort(seen.amount, seen.asset.decimals)} ${seen.asset.symbol}`;
  const when = seen.time !== null ? ` on ${formatUtcDate(seen.time)}` : "";
  const settled = seen.confirmed ? "" : " (not yet in a block when read)";
  const route = swapRoute(s, o);
  const next = route ? { route, label: `Continue on ${where}` } : null;
  if (seen.matched) {
    const m = seen.matched;
    return line(
      `${says}. ${where} shows a payment that fits: ${paid} from the service's wallet ${shortId(m.payer)} to that address${when}${settled}, ${timeSpan(m.seconds)} later${shortOf(o)}. The record does not name the transaction: that it is this one is inferred from the wallet, the address, the coin, the amount and the time.`,
      "shown",
      true,
      next,
    );
  }
  const names = seen.names_deposit === true ? " The paying transaction itself names this payment as the one it answers." : "";
  return line(`${says}. ${where} shows that payment: ${paid} to that address${when}${settled}${shortOf(o)}.${names}`, "shown", false, next);
}

export function swapNotes(t: Trace): SwapNote[] {
  const back = t.direction !== "forward";
  return (t.source.view.swaps ?? []).flatMap((found): SwapNote[] => {
    if ((found.back ?? false) !== back) return [];
    if (found.service === BRIDGERS) return bridgersNote(t, found);
    if (found.service === RELAY) return relayNote(t, found);
    if (found.service === OWN_ADDRESS) return ownAddressNote(t, found);
    if (found.record.status === "own_address") return [];
    const leads = found.leads.filter((i) => i < t.leads.length);
    const e = found.service;
    const w = wordsOf(found);
    const near = w === NEAR_INTENTS;
    const into = `${paidIn(found)} went into ${e}, ${w.what}`;
    const labelled = near ? "" : " (labelled address)";
    const r = found.record;
    let short: string;
    let cell: string;
    let outs: SwapOutLine[] = [];
    // The coin itself still lies where the trace ends; what was paid out for it came from others.
    let rests = found.unspent ? ` The ${found.asset.symbol} paid in still lies at that address: the service has not used it yet.` : "";
    if (r.status === "no_record") {
      if (found.unspent) {
        // The bridge serves others too: held there and not credited to the service.
        short = `${paidIn(found)} lies at an address of the Bitcoin bridge ${e} uses. ${w.record} does not show it credited to ${e}, so where it went on is not known.`;
        rests = "";
      } else {
        short = near
          ? `${into}. ${w.record} does not show this payment credited, so where it went on is not known.`
          : `${into}${labelled}. ${e} has no record of this payment, so where it went on is not known.`;
      }
      cell = `${e}: no record of this payment`;
    } else if (r.status === "not_read") {
      short = near ? `${into}. ${w.record} could not be read for this payment: ${r.reason}` : `${into}${labelled}. Its record of this payment could not be read: ${r.reason}`;
      cell = `${e}: record not read`;
    } else if (r.status === "mixed") {
      short = `${into}. ${w.record} shows it credited to an account that held other money too, so which payment out was for this one is not known.`;
      cell = `${e}: mixed with other money in its account`;
    } else {
      outs = r.outs.map((o) => outLine(found, o));
      const shown = outs.filter((o) => o.state === "shown");
      const first = shown[0] ?? outs[0];
      const inside = r.inside ?? [];
      if (!first && inside.length > 0) {
        short = `${into}. ${w.record} says it was moved to another account inside the service (${inside.map((a) => shortId(a)).join(", ")}), and from there it is not followed.`;
        cell = `${e}: moved to an account inside the service`;
      } else if (!first) {
        short = `${into}. ${near ? w.record : `${e}'s record`} ${r.pending ? "says the swap is not finished" : "names no payment out"}.`;
        cell = `${e}: ${r.pending ? "swap not finished" : "no payment out recorded"}`;
      } else {
        const o = first.out;
        const where = chainName(o);
        const did = o.refund ? "gave it back" : `paid out ${recorded(o)}`;
        const confirmed =
          first.state === "shown" ? `, and ${where} shows ${first.inferred ? "a payment that fits" : "that payment"}` : first.state === "differs" ? `, but ${where} does not show it as recorded` : "";
        const rest = outs.length > 1 ? ` (${outs.length} payments out in all)` : "";
        short = `${into}. ${w.its} says it ${did} on ${where} to ${recipient(o)}${confirmed}${rest}.${r.pending ? " The record says the swap is not finished." : ""}`;
        cell = `${w.record}: ${did} on ${where} to ${recipient(o)}`;
      }
    }
    short += rests;
    const at = r.status === "recorded" || r.status === "mixed" ? r.tx : null;
    const paidOut = r.status === "recorded" ? r.outs.flatMap((o) => (o.record_tx ? [o.record_tx] : [])) : [];
    const means = [
      w.read(shortId(found.deposit_tx)),
      ...(at ? [`The transactions there: ${at} credited the payment${paidOut.length > 0 ? `, ${paidOut.join(", ")} paid out` : ""}.`] : []),
      ...(r.status === "recorded" && r.memo ? [`The instruction the payment carried, as the network read it: ${r.memo}`] : []),
      ...(r.status === "recorded" && outs.length > 0 && (r.inside ?? []).length > 0
        ? [`A part of it was moved to another account inside the service (${r.inside!.map((a) => shortId(a)).join(", ")}) and is not followed from there.`]
        : []),
      ...(outs.some((o) => o.state === "shown" && !o.inferred)
        ? ["Where it says a chain shows the payment out, this app read the paying transaction from that chain itself: that it pays the address the recorded amount is a fact of that chain."]
        : []),
      ...(outs.some((o) => o.inferred)
        ? ["Where it says a chain shows a payment that fits, this app read that payment from the chain itself, and it is a fact there. That it is the payment the record means is an inference: no second payment came as close to what the record says."]
        : []),
      w.pool,
      ...(found.unspent
        ? ["The coin paid in is a claim of the service's bridge now. The service spends such coins for whichever payment it makes next, so where this coin goes later says nothing about this payment."]
        : []),
      ...(BigInt(found.traced) < BigInt(found.amount)
        ? [`This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in; "Continue" follows the same part of the payment out.`]
        : []),
      w.unchecked,
    ];
    return [{ found, short, cell, basis: w.basis, outs, means, leads }];
  });
}

/** A coin that lies unspent at a swap service which has credited it: the service's now, whatever was paid out for
 * it. Said as "Still held where it arrived" it read as money that could still be stopped there (ADR-0125), so such
 * an end is a group of its own. */
export interface SwappedEnd {
  service: string;
  /** The chains its record says it paid out on ("Tron"), or gave the money back on; null where it names none. */
  paid: string | null;
  refunded: string | null;
}

/** That end, from the record; null where no record credits the coin, or the coin is spent. */
export function swappedEnd(s: SwapView): SwappedEnd | null {
  if (!s.unspent || s.back || (s.record.status !== "recorded" && s.record.status !== "mixed")) return null;
  const outs = s.record.status === "recorded" ? s.record.outs : [];
  const on = (refund: boolean) => [...new Set(outs.filter((o) => o.refund === refund).map(chainName))].join(" and ") || null;
  return { service: s.service, paid: on(false), refunded: on(true) };
}

/** An end's name in every list, heading and report. */
export function swappedTitle(e: SwappedEnd): string {
  if (e.paid) return `Swapped through ${e.service}, paid out on ${e.paid}`;
  return e.refunded ? `Went into ${e.service}, given back on ${e.refunded}` : `Went into ${e.service}, a swap service`;
}

/** The lead under that name; its fact (the coin is unspent) stays. */
export function asSwapped<L extends { title: string; kind: { kind: string } }>(l: L, s: SwapView): L {
  const swapped = l.kind.kind === "at_rest" ? swappedEnd(s) : null;
  if (!swapped) return l;
  const title = swappedTitle(swapped);
  return { ...l, swapped, title, plain: title };
}

/** What such ends share, for one bar over them: a chain is said only where it is every end's. */
export function sharedSwap(t: Trace, leads: readonly number[]): SwappedEnd | null {
  const ends = leads.map((i) => t.leads[i]?.swapped);
  const first = ends[0];
  if (!first || !ends.every((e) => e?.service === first.service)) return null;
  const same = ends.every((e) => e!.paid === first.paid && e!.refunded === first.refunded);
  return same ? first : { service: first.service, paid: null, refunded: null };
}

/** Those ends as the words after "an amount of it …"; null where one of them is anything else. */
export function heldAfterSwap(t: Trace, leads: readonly number[]): string | null {
  const e = sharedSwap(t, leads);
  if (!e) return null;
  const did = e.paid ? ` that paid out on ${e.paid} by its own record` : e.refunded ? ` that gave it back on ${e.refunded} by its own record` : "";
  return `went into ${e.service}, a swap service${did}`;
}

/** What a lead's end means, where it is such a coin; else null (`leadMeaning` says it). */
export function heldMeaning(t: Trace, leadIndex: number): string | null {
  const service = heldAfterSwap(t, [leadIndex]) ? swapAt(swapNotes(t), leadIndex)?.found.service : null;
  return service ? `The coin has not moved since: it is still in this unspent output. It belongs to ${service} now, which spends such coins later for whichever payment it makes, so that it rests here says nothing about where the money went.` : null;
}

/** The note at a lead's address, if any. */
export function swapAt(notes: SwapNote[], leadIndex: number): SwapNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
