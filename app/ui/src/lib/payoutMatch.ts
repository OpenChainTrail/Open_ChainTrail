// A forward trace paid into FixedFloat or SideShift, which take one coin and pay out another
// (ADR-0134, TRACING.md §4.10): the words said under the Story's answer, at the lead's details and
// in a report about which of the service's own payments out was possibly made for it. That the
// payment out was made is a fact of its chain; that it was made for this money is an inference
// from its worth and its time, said as "possibly" with its chance wherever it is shown. The trace
// ends at the service as before, and goes on at the payment out only when the person presses
// "Follow it": never by itself, because no ledger joins the two payments.
//
// SideShift publishes its finished swaps with their exact amounts. Where one of them has exactly
// this payment's amount at that time, what came out is said in the list's words (ADR-0143, §4.11).

import type { AssetView, Chain, Claim, ListSilent, ListedPaid, PayoutFound, PayoutMatchView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { formatInt, formatUnits, formatUnitsShort, formatUtc, shortId, whose } from "./format";
import type { Trace } from "./model";
import type { Route } from "./route";

type Listed = Extract<PayoutFound, { status: "listed" }>;

/** A payment out of the service, as its chain shows it. */
export interface PaidOut {
  chain: Chain;
  tx: string;
  recipient: string;
  asset: AssetView;
  amount: string;
  traced: string;
  time: number;
  after: number;
}

export interface PayoutMatchNote {
  found: PayoutMatchView;
  /** The payment out, where one was named. */
  paid: PaidOut | null;
  /** The inference that this is what was paid out for it; null where nothing was found. */
  claim: Claim | null;
  /** One short sentence or two for the screen. */
  short: string;
  /** For a table cell beside the end. */
  cell: string;
  /** What was compared, what it does not establish and what to do. */
  means: string[];
  /** The trace that starts at the payment out, for "Follow it"; null where none can. */
  follow: Route | null;
  /** The trace's leads at the service (indexes into `Trace.leads`). */
  leads: number[];
}

/** What is said first on a trace that "Follow it" started, and in its reports. */
export const MATCHED_START_TITLE = "Starts at a payment only possibly made for this money.";
export const MATCHED_START_TEXT =
  "The money went into a swap service. The payment out this trace starts at fits it by amount and time, but no ledger joins the two. Everything below is about that payment out: it is a lead until the service confirms it.";

/** A named payment out has the same said by the service's evidence. */
const UNCHANGED = "No amount and no end in this result was changed by this note.";

/** "95 seconds later", "12 minutes later"; chains' clocks differ by some seconds. */
function later(seconds: number): string {
  if (seconds < 1) return "at about the same time";
  if (seconds === 1) return "1 second later";
  if (seconds < 120) return `${formatInt(seconds)} seconds later`;
  return `${formatInt(Math.round(seconds / 60))} minutes later`;
}

/** The networks SideShift's list names most, by their usual names. */
const NETWORKS: Record<string, string> = {
  ...CHAIN_NAMES,
  bsc: "BNB Smart Chain",
  solana: "Solana",
  liquid: "Liquid",
  polygon: "Polygon",
  litecoin: "Litecoin",
  ton: "TON",
  bitcoincash: "Bitcoin Cash",
  doge: "Dogecoin",
  ripple: "the XRP Ledger",
  avax: "Avalanche",
  hyperevm: "HyperEVM",
  cardano: "Cardano",
  sui: "Sui",
};

/** "12.5 SOL on Solana", "1,436.546048 USDT on Tron": what the list says was paid out, exact where
 * that is up to 8 decimals, because it is what to look for on that network. */
export function listedText(o: { coin: string; network: string; amount: string }): string {
  const [whole = "0", part = ""] = o.amount.split(".");
  const units = whole + part;
  const amount = part.length > 8 ? formatUnitsShort(units, part.length) : formatUnits(units, part.length, part.length);
  return `${amount} ${o.coin} on ${NETWORKS[o.network] ?? o.network}`;
}

/** Why the service's own list did not tell, in one sentence. */
function silentText(why: ListSilent, s: string): string {
  const list = `${whose(s)} own list of finished swaps`;
  if (why === "several") return `${list} has more than one of this amount at that time, so it cannot tell which one this was.`;
  if (why === "absent") return `${list} has none of this amount at that time.`;
  if (why === "hole") return `${list} was not saved without a gap at that time, so it was not used. It has been saved since 24 December 2026.`;
  return `The saved copy of ${list} could not be read just now: trace again later to look there too.`;
}

/** The payment out of a note, where one was named. */
function paidOut(o: PayoutFound): PaidOut | null {
  if (o.status === "named") return o;
  return o.status === "listed" && o.paid.seen === "found" ? o.paid : null;
}

/** Why the payment itself is not named though the list says what it was. */
function notSeen(p: ListedPaid, s: string): string | null {
  if (p.seen === "found") return null;
  if (p.seen === "not_read") return `The payment itself could not be looked up: ${p.reason}`;
  if (p.seen === "not_looked_for") return `The payment itself was not looked for: OpenChainTrail does not read that coin there, or knows no fixed wallet ${s} pays it from. An explorer of that network may show it by its exact amount and time.`;
  const where = CHAIN_NAMES[p.chain];
  return p.payments === 0
    ? `${whose(s)} known wallet on ${where} made no payment of exactly that amount in that time: it may have been paid from another one.`
    : `${whose(s)} wallet on ${where} made ${formatInt(p.payments)} payments of exactly that amount in that time, so which one it was cannot be told.`;
}

/** The trace that starts at the payment out, with the traced part of the payment in as the same
 * part of it. */
export function followRoute(m: PayoutMatchView): Route | null {
  const o = paidOut(m.found);
  if (o === null) return null;
  const part = BigInt(m.traced) < BigInt(m.amount) ? o.traced : undefined;
  if (part !== undefined && BigInt(part) <= 0n) return null;
  if (o.chain === "bitcoin") {
    const share = part === undefined ? undefined : Number(part);
    if (share !== undefined && !Number.isSafeInteger(share)) return null;
    return { page: "trace", params: { txid: o.tx, to: o.recipient, direction: "forward", share, matched: true, run: true } };
  }
  const chain = o.chain;
  return {
    page: "atrace",
    chain,
    params: { chain, hash: o.tx, to: o.recipient, token: o.asset.contract ?? undefined, direction: "forward", share: part, matched: true, run: true },
  };
}

export function payoutMatchNotes(t: Trace): PayoutMatchNote[] {
  if (t.direction !== "forward") return [];
  return (t.source.view.payout_matches ?? []).flatMap((found): PayoutMatchNote[] => {
    const leads = found.leads.filter((i) => i < t.leads.length);
    if (leads.length === 0) return [];
    const s = found.service;
    const o = found.found;
    const paidIn = `${formatUnitsShort(found.amount, found.asset.decimals)} ${found.asset.symbol}`;
    // Where only the contract's code says the address is the service's, that is likely too (ADR-0127).
    const byCode = leads.some((i) => {
      const c = t.leads[i]!.claim;
      return c.kind === "inference" && c.heuristic === "account.deposit_code";
    });
    const into = `${paidIn} ${byCode ? "likely " : ""}went into ${s}, which swaps one coin for another`;
    const ask = `Only ${whose(s)} records say where it paid out. Give it the payment into it: ${found.deposit_tx}.`;
    const silent = found.list_silent ? silentText(found.list_silent, s) : null;
    const note = (short: string, cell: string, means: string[]): PayoutMatchNote => ({
      found,
      paid: paidOut(o),
      claim: o.status === "named" || o.status === "listed" ? o.claim : null,
      short,
      cell,
      means,
      follow: followRoute(found),
      leads,
    });
    if (o.status === "too_soon") {
      return [
        note(
          `${into}. It is too soon to tell what it paid out: trace again after ${formatUtc(o.from)} to look for the payment out.`,
          `${s}: too soon to look for its payment out`,
          [ask, UNCHANGED],
        ),
      ];
    }
    if (o.status === "not_read") {
      return [
        note(
          `${into}. Which of its payments out was made for this one could not be told: ${o.reason}`,
          `${s}: its payments out could not all be read`,
          [...(silent ? [silent] : []), ask, UNCHANGED],
        ),
      ];
    }
    if (o.status === "not_listed") {
      return [
        note(`${into}. What it paid out could not be told.`, `${s}: what it paid out could not be told`, [
          ...(silent ? [silent] : []),
          ask,
          UNCHANGED,
        ]),
      ];
    }
    if (o.status === "nothing") {
      return [
        note(
          `${into}. None of its payments out stands out as the one made for it.`,
          `${s}: no payment out stands out`,
          [
            ...(silent ? [silent] : []),
            `What was compared: where the payment in was large enough, ${whose(s)} payments out on Bitcoin, Ethereum and Tron around that time, by their worth and by how soon they followed. Several fit about as well, or none does. It may also have paid on another chain or in another coin.`,
            ask,
            UNCHANGED,
          ],
        ),
      ];
    }
    if (o.status === "listed") return [listedNote(o, note, into, ask, found)];
    const where = CHAIN_NAMES[o.chain];
    const paid = `${formatUnitsShort(o.amount, o.asset.decimals)} ${o.asset.symbol}`;
    const reading = `possibly paid out as ${paid} on ${where}, ${later(o.after)}`;
    const claim = o.claim;
    const evidence = claim.kind === "inference" ? claim.evidence : [];
    return [
      note(
        `${into}. It was ${reading}, to ${shortId(o.recipient)} (inferred, ${o.percent}% likely): the amount, the time and ${whose(s)} fee fit.`,
        `${reading}, to ${shortId(o.recipient)} (inferred, ${o.percent}% likely)`,
        [
          `What the ledgers show: ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} went in on ${formatUtc(found.time)}, and ${s} paid ${formatUnits(o.amount, o.asset.decimals)} ${o.asset.symbol} on ${where} on ${formatUtc(o.time)}. That the second was paid for the first is worked out, not recorded.`,
          ...evidence.map((e) => `${e.charAt(0).toUpperCase()}${e.slice(1)}.`),
          ...(silent ? [`${silent} The payment out was singled out by amount and time instead.`] : []),
          `The ${o.percent}% is the chance that this is the right payment, by how well it fits against how many payments of that size ${s} makes anyway. It can be another customer's.`,
          `${ask} The payment out to ask about is ${o.tx}.`,
          ...(BigInt(found.traced) < BigInt(found.amount)
            ? [`This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in; "Follow it" follows the same part of the payment out.`]
            : []),
          `What was read for this note is not among the facts "Check secondary source" checks. A trace that follows the payment out has its own check.`,
        ],
      ),
    ];
  });
}

type MakeNote = (short: string, cell: string, means: string[]) => PayoutMatchNote;

/** The note where the service's own list has one swap of exactly this amount at that time. */
function listedNote(o: Listed, note: MakeNote, into: string, ask: string, found: PayoutMatchView): PayoutMatchNote {
  const s = found.service;
  const p = o.paid.seen === "found" ? o.paid : null;
  const reading = `possibly paid out as ${listedText(o)}${p ? `, ${later(p.after)}, to ${shortId(p.recipient)}` : ""}`;
  const seen = notSeen(o.paid, s);
  const evidence = o.claim.kind === "inference" ? o.claim.evidence : [];
  const amount = o.over ? `this amount, give or take ${formatUnits(o.over, found.asset.decimals)} ${found.asset.symbol},` : "exactly this amount";
  return note(
    `${into}. It was ${reading} (inferred): ${whose(s)} own list of swaps has one of ${amount} at that time.`,
    `${reading} (inferred from ${whose(s)} own list)`,
    [
      ...(seen ? [seen] : []),
      ...(p
        ? [`What the ledgers show: ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} went in on ${formatUtc(found.time)}, and ${s} paid ${formatUnits(p.amount, p.asset.decimals)} ${p.asset.symbol} on ${CHAIN_NAMES[p.chain]} on ${formatUtc(p.time)}. That the second was paid for the first is worked out, not recorded.`]
        : []),
      ...evidence.map((e) => `${e.charAt(0).toUpperCase()}${e.slice(1)}.`),
      p ? `${ask} The payment out to ask about is ${p.tx}.` : ask,
      ...(BigInt(found.traced) < BigInt(found.amount)
        ? [`This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in: only that part of what came out stands for the traced money.`]
        : []),
      `What was read for this note is not among the facts "Check secondary source" checks.`,
    ],
  );
}

/** The note at a lead's address, if any. */
export function payoutMatchAt(notes: PayoutMatchNote[], leadIndex: number): PayoutMatchNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
