// What every report opens with: the payment the trace is about, as the chain has it (its date
// and time, amount, who paid, who was paid, the transaction). And the on-chain amount of a
// transfer beside the traced part of it, said only where the two differ, so that a reader who
// looks the transaction up finds the number printed here.
//
// Facts read from the trace's view (`MStart`, `RouteRow.whole`); nothing here works one out.

import { exactAmount } from "./export";
import type { BusyStartNote } from "./busyStart";
import { formatInt, formatUtc } from "./format";
import { labelWords, senderText } from "./labelNotes";
import { type MAsset, type MStart, type Trace, severalStarts } from "./model";
import type { Block } from "./report";
import { WORTH_IS, worthField, worthOf, worthSource } from "./worth";
import { STARTS_SHOWN, startsNote, startsTableBlocks } from "./starts";

/** Payer addresses printed; the rest are counted. */
export const PAYERS_SHOWN = 3;

export const PAYMENT_HEADING = "The payment traced";
export const PAYMENTS_HEADING = "The payments traced";
const BACK = " back to its sources";
const BACK_ALL = " back to their sources";

/** Whether a heading is the payment's own (the Excel report sheet keeps what is under it). */
export function isPaymentHeading(text: string): boolean {
  return text === PAYMENT_HEADING || text === PAYMENTS_HEADING || text === PAYMENT_HEADING + BACK || text === PAYMENTS_HEADING + BACK_ALL;
}

type Field = { label: string; value: string; mono?: boolean };

/** Who paid a start: the addresses, and the line that says how to read them where there is more
 * than one or none. A Bitcoin transaction spends from many addresses at once and does not say
 * which of them paid which output: never one sender picked from them. */
export function payerField(t: Trace, s: MStart): { field: Field; note: string | null } {
  const bitcoin = t.chain === "bitcoin";
  const p = s.payers;
  if (p?.newly_mined) return { field: { label: "From", value: "no address: a block reward, newly mined coins" }, note: null };
  const addresses = p ? p.addresses : s.from ? [s.from] : [];
  const count = p ? p.count : addresses.length;
  const unnamed = p?.unnamed_inputs ?? 0;
  if (count === 0)
    return unnamed > 0
      ? { field: { label: "From", value: "an early form of output that has no address" }, note: null }
      : { field: { label: "From", value: "not recorded in this trace; the transaction itself shows it" }, note: null };
  if (count === 1 && unnamed === 0) return { field: { label: "From", value: addresses[0]!, mono: true }, note: null };
  const shown = addresses.slice(0, PAYERS_SHOWN);
  const more = count - shown.length;
  const note = bitcoin
    ? `This transaction spent from ${formatInt(count)} address${count === 1 ? "" : "es"}${unnamed > 0 ? ` and ${formatInt(unnamed)} output${unnamed === 1 ? "" : "s"} without one` : ""} together${more > 0 ? `; the first ${formatInt(shown.length)} are printed` : ""}. Bitcoin does not record which of them paid which output.`
    : `${formatInt(count)} addresses paid this address in the one transaction${more > 0 ? `; the first ${formatInt(shown.length)} are printed` : ""}.`;
  return {
    field: { label: count === 1 ? "From" : `From (${formatInt(count)} addresses)`, value: [...shown, ...(more > 0 ? [`and ${formatInt(more)} more`] : [])].join("\n"), mono: true },
    note,
  };
}

/** The payment as lines to copy, first in what a person sends an exchange: they are asked for
 * the transaction before anything else. Several starts: each one's transaction and address. */
export function paymentLines(t: Trace): string[] {
  const back = t.direction === "backward";
  if (severalStarts(t))
    return [
      `The payments traced${back ? BACK_ALL : ""}:`,
      ...t.starts.map((s) => `${s.time !== null ? formatUtc(s.time) : "time not known"}: ${exactAmount(t, s.amount)}${s.address ? ` to ${s.address}` : ""}, transaction ${s.txid}`),
    ];
  if (!t.starts[0]) return [];
  return [`The payment traced${back ? BACK : ""}:`, ...oneRows(t, t.starts[0]).rows.map((r) => `${r.label}: ${r.value.replace(/\n/g, ", ")}`)];
}

/** What to report where the address paid is itself a busy wallet (ADR-0066), ready to paste: the
 * payment, that address, and why it comes before any end the trace reached past it. `freeze`: who can
 * freeze the token there, and what was read (`freezeLines`). */
export function busyReportLines(t: Trace, n: BusyStartNote, freeze: readonly string[] = []): string[] {
  const several = severalStarts(t);
  const label = t.startLabels.find((l) => l.address === n.found.address);
  const who = label
    ? `A label names it: ${labelWords(label)}.`
    : "No label names it: an explorer's page for the address, or the place the address was given, may say who runs it.";
  return [
    ...paymentLines(t),
    "",
    `Report first: the address paid, ${n.found.address}`,
    n.short,
    `${who} Whoever runs it can say whose account ${several ? "these payments" : "this payment"} went to.`,
    ...freeze,
  ];
}

function oneRows(t: Trace, s: MStart): { rows: Field[]; note: string | null } {
  const bitcoin = t.chain === "bitcoin";
  const back = t.direction === "backward";
  const part = s.traced < s.amount ? `, of which ${exactAmount(t, s.traced)} is traced${back ? " back" : ""}` : "";
  const { field, note } = payerField(t, s);
  const worth = worthField(t, s.amount);
  return {
    rows: [
      { label: "Date and time", value: s.time !== null ? formatUtc(s.time) : "not known: the transaction was not confirmed, or its time was not recorded" },
      { label: "Amount", value: `${exactAmount(t, s.amount)}${part}` },
      ...(worth ? [worth] : []),
      field,
      s.address
        ? { label: bitcoin && s.vout !== null ? `To (output ${s.vout})` : "To", value: s.address, mono: true }
        : { label: "To", value: s.vout !== null ? `output ${s.vout}, which has no address` : "all outputs of the transaction" },
      { label: "Transaction id", value: s.txid, mono: true },
    ],
    // Who a label says the sender is stands beside the address, in every report.
    note: [note, senderText(t)].filter(Boolean).join(" ") || null,
  };
}

/** The one payment printed above says the traced amount itself: no figure has to say it again. */
export function amountAbove(t: Trace): boolean {
  return t.starts.length === 1 && t.starts[0]!.traced === t.starts[0]!.amount && t.starts[0]!.amount === t.seedAmount;
}

/** The payment (or payments) the trace is about. `heading`: false where a heading above already
 * names the trace (a case report's answers). `short`: at most a few starts are listed. */
export function paymentBlocks(t: Trace, { heading = true, short = false }: { heading?: boolean; short?: boolean } = {}): Block[] {
  if (t.starts.length === 0) return [];
  const back = t.direction === "backward";
  if (severalStarts(t)) {
    const left = t.starts.length - STARTS_SHOWN;
    const sender = senderText(t);
    return [
      ...(heading ? [{ kind: "heading", level: 2, text: `${PAYMENTS_HEADING}${back ? BACK_ALL : ""}` } as Block] : []),
      { kind: "text", text: startsNote(t)! },
      ...(sender ? [{ kind: "text", style: "small", text: sender } as Block] : []),
      ...startsTableBlocks(t, short ? STARTS_SHOWN : undefined),
      ...(short && left > 0 ? [{ kind: "text", style: "small", text: `The first ${formatInt(STARTS_SHOWN)} of ${formatInt(t.starts.length)} payments: the full report lists every one.` } as Block] : []),
    ];
  }
  const { rows, note } = oneRows(t, t.starts[0]!);
  return [
    ...(heading ? [{ kind: "heading", level: 2, text: `${PAYMENT_HEADING}${back ? BACK : ""}` } as Block] : []),
    { kind: "fields", rows },
    ...(note ? [{ kind: "text", style: "small", text: note } as Block] : []),
    ...(short || !worthOf(t) ? [] : [{ kind: "text", style: "small", text: `Worth in dollars: ${worthSource(t)} ${WORTH_IS}` } as Block]),
  ];
}

/** "23,605.985034 USDT": the whole transfer as an explorer shows it, where the traced part of it
 * is less; null where they are the same or the trace did not record it. */
export function wholeAmount(t: Trace, amount: bigint, whole: bigint | null | undefined, asset: MAsset): string | null {
  return whole !== null && whole !== undefined && whole > amount ? exactAmount(t, whole, asset) : null;
}

/** Said before that amount. A Bitcoin output is paid by every address its transaction spends from
 * together, so the whole of it is never put down to the one sender a route or a row names. */
export function wholeWords(t: Pick<Trace, "chain">): string {
  return t.chain === "bitcoin" ? WHOLE_OUTPUT_WORDS : WHOLE_WORDS;
}

/** The same as a cell's second line, a short mark (`wholeGuide` says what it is), or nothing. `first`: the cell's amount is of several
 * transfers and this is the first one's. */
export function wholeLine(t: Trace, amount: bigint, whole: bigint | null | undefined, asset: MAsset, first = false): string {
  const x = wholeAmount(t, amount, whole, asset);
  return x ? `\n${first ? "the first one: " : ""}of a ${x} ${t.chain === "bitcoin" ? "output" : "transfer"}` : "";
}

/** Before a transfer's own amount, wherever it stands beside the traced part of it. */
export const WHOLE_WORDS = "whole transfer on chain:";
const WHOLE_OUTPUT_WORDS = "whole output on chain, from all senders together:";

/** Whether a table's rows print such a line (its key is then said over the table). */
export function printsWhole(rows: readonly (readonly string[])[]): boolean {
  return rows.some((r) => r.some((c) => /^(the first one: )?of a \S.* (output|transfer)$/m.test(c)));
}

/** Said once over a table that prints both amounts: the cells hold a short mark only. */
export function wholeGuide(t: Pick<Trace, "chain">): string {
  const [what, more] =
    t.chain === "bitcoin"
      ? ["output", " and was paid by all of its senders together: Bitcoin does not record which of them paid which output"]
      : ["transfer", ""];
  return `“Of a … ${what}”, under an amount: the whole ${what} on chain, where only part of it is counted as the funds traced here. It is the amount an explorer shows for the transaction, the one to quote when asking about it${more}.`;
}
