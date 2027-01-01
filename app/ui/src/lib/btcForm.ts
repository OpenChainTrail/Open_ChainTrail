// The Bitcoin trace form as a request (the trace page's, and a trace followed from a board, ADR-0074).

import { pasteHint } from "./pasteHint";
import type { TraceRequest } from "../api/types";
import type { FieldError } from "./formError";
import { extractId, looksLikeAccountAddress, looksLikeAddress, parseBtc } from "./format";
import { DEFAULT_MAX_HOPS, FORWARD_MAX_HOPS, MAX_STARTS, type TraceParams, usualHops, usualReads, usualTxs } from "./route";

/** One more payment of a trace from several (ADR-0095), as typed: a transaction with the output
 * number or the address paid. */
export interface MoreRow {
  txid: string;
  vout: string;
  to: string;
}

export const EMPTY_ROW: MoreRow = { txid: "", vout: "", to: "" };

export interface FormState {
  txid: string;
  vout: string;
  to: string;
  /** More payments traced together with the first ("Add another payment"). */
  more?: MoreRow[];
  direction: "forward" | "backward";
  maxHops: string;
  maxTxs: string;
  minBtc: string;
  checkAddresses: boolean;
  /** Continuing an earlier trace: its share of the seed (sats) and earlier mixing. */
  share?: number;
  mixed?: string;
  /** The earlier traces' seeds, first to latest (" > " between), for the record. */
  from?: string;
  /** Trace as the chain stood at this block (a saved trace re-run at its recorded tip). */
  asOf?: number;
  /** One step past a sweep (route `look`). */
  look?: boolean;
  /** Traced on through a service (route `through`, ADR-0077). */
  through?: boolean;
  /** Past an end at the start itself (route `pastStart`, ADR-0162). */
  pastStart?: boolean;
  /** Past a possible payout chain (route `chained`). */
  chained?: boolean;
  /** Starts at a payment out possibly made for the money traced before (route `matched`, ADR-0134). */
  matched?: boolean;
  /** Limits came with a link (an example, a shared trace): a new transaction id starts
   * from the defaults again instead of quietly keeping them. */
  linkLimits?: boolean;
  /** This is the person's own payment (display only). */
  own?: boolean;
}

/** The transactions a trace of this form's payments reads at most, unless set. */
const usual = (f: FormState): string => String(usualTxs(1 + filledRows(f).length, f.direction));
/** And the steps it follows. */
const steps = (f: FormState): string => String(f.direction === "forward" ? FORWARD_MAX_HOPS : DEFAULT_MAX_HOPS);

/** The form with these limits back at the defaults. */
export const withDefaults = (f: FormState): FormState => ({ ...f, ...DEFAULT_LIMITS, maxHops: steps(f), maxTxs: usual(f), linkLimits: false });

/** The form with these further payments, or the other way round. The limits go with both, unless they were set (ADR-0178). */
export function withPayments(f: FormState, change: Partial<Pick<FormState, "more" | "direction">>): FormState {
  const next = { ...f, ...change };
  return {
    ...next,
    ...(f.maxTxs.trim() === usual(f) ? { maxTxs: usual(next) } : {}),
    ...(f.maxHops.trim() === steps(f) ? { maxHops: steps(next) } : {}),
  };
}

/** Limits that differ from the defaults, in words ("at most 3 steps"). */
export function customLimits(f: FormState): string[] {
  const out: string[] = [];
  if (f.maxHops.trim() && f.maxHops.trim() !== steps(f)) out.push(`at most ${f.maxHops.trim()} step${f.maxHops.trim() === "1" ? "" : "s"}`);
  if (f.maxTxs.trim() && f.maxTxs.trim() !== usual(f)) out.push(`max transactions ${f.maxTxs.trim()}`);
  if (f.minBtc.trim()) out.push(`branches under ${f.minBtc.trim()} BTC ignored`);
  if (!f.checkAddresses) out.push("address checks off");
  return out;
}

const DEFAULT_LIMITS = {
  minBtc: "",
  checkAddresses: true,
};

export function fromParams(p: TraceParams | null): FormState {
  return {
    txid: p?.txid ?? "",
    vout: p?.vout !== undefined ? String(p.vout) : "",
    to: p?.to ?? "",
    ...(p?.more && p.more.length > 0
      ? { more: p.more.map((m) => ({ txid: m.txid, vout: m.vout !== undefined ? String(m.vout) : "", to: m.to ?? "" })) }
      : {}),
    direction: p?.direction ?? "forward",
    maxHops: String(p?.maxHops ?? (p ? usualHops(p) : FORWARD_MAX_HOPS)),
    maxTxs: String(p?.maxTxs ?? (p ? usualReads(p) : usualTxs(1, "forward"))),
    minBtc: p?.minBtc ?? "",
    checkAddresses: p?.checkAddresses ?? true,
    share: p?.share,
    mixed: p?.mixed,
    from: p?.from,
    asOf: p?.asOf,
    look: p?.look,
    through: p?.through,
    pastStart: p?.pastStart,
    chained: p?.chained,
    matched: p?.matched,
    own: p?.own,
    linkLimits:
      p !== null &&
      ((p.maxHops !== undefined && p.maxHops !== usualHops(p)) ||
        (p.maxTxs !== undefined && p.maxTxs !== usualReads(p)) ||
        !!p.minBtc ||
        p.checkAddresses === false),
  };
}

/** `more-N`: the N-th more payment's row (from 0). */
export type BitcoinField = "txid" | "vout" | "to" | "minBtc" | "maxHops" | "maxTxs" | "direction" | `more-${number}`;

/** The rows of more payments that hold anything (an empty row is no payment). */
export function filledRows(f: FormState): { row: MoreRow; index: number }[] {
  return (f.more ?? []).map((row, index) => ({ row, index })).filter(({ row }) => row.txid.trim() || row.vout.trim() || row.to.trim());
}

/** What an account chain's address is, and what to choose for it (the rollups write theirs as Ethereum does). */
function chainOf(address: string): string {
  return address.trim().startsWith("T") ? "a Tron address: choose Tron above" : "an Ethereum address (or one on Arbitrum, OP Mainnet or Base): choose the chain above";
}

/** Checks what was typed; an error names the field it is about. */
export function toRequest(f: FormState): TraceRequest | FieldError<BitcoinField> {
  const bad = (field: BitcoinField, message: string): FieldError<BitcoinField> => ({ field, message });
  // Explorer links are accepted: the transaction id is taken from them.
  const txid = extractId(f.txid);
  if (/^0[xX][0-9a-fA-F]{64}$/.test(txid)) return bad("txid", "That is an Ethereum transaction hash: choose Ethereum above.");
  if (looksLikeAccountAddress(txid) || looksLikeAccountAddress(f.to))
    return bad(looksLikeAccountAddress(txid) ? "txid" : "to", `That is ${chainOf(looksLikeAccountAddress(txid) ? txid : f.to)}, then trace one of its transactions.`);
  if (!/^[0-9a-fA-F]{64}$/.test(txid))
    return bad(
      "txid",
      looksLikeAddress(txid)
        ? "That is an address, not a transaction id. Look it up with the search at the top to see its transactions, then trace one of them (or put the address in “or the address paid”)."
        : (pasteHint(txid) ?? "Enter a transaction id: 64 characters, 0–9 and a–f."),
    );
  if (f.vout.trim() && f.to.trim()) return bad("vout", "Fill in either the payment number or the recipient address, not both.");
  if (f.vout.trim() && !/^\d+$/.test(f.vout.trim())) return bad("vout", "The payment number must be a whole number (0, 1, 2…, in the order the transaction lists its outputs).");
  if (f.vout.trim() && Number(f.vout.trim()) > 4_294_967_295) return bad("vout", "That payment number is too large.");
  // More payments (ADR-0095): each checked like the first, and each names one output or one
  // recipient. With any, so does the first, and the trace goes forward.
  const rows = filledRows(f);
  const more: { txid: string; vout: number | null; to: string | null }[] = [];
  if (rows.length > 0) {
    if (f.direction === "backward")
      return bad("direction", "Several payments can be traced together forward only. Trace back from each payment on its own.");
    if (!f.vout.trim() && !f.to.trim())
      return bad("to", "With more payments added, say which payment of the first transaction is meant: its payment number, or the address it paid.");
    if (f.share !== undefined || f.mixed !== undefined)
      return bad(`more-${rows[0]!.index}`, "A trace continued from an earlier one starts from one output: remove the added payments, or start a new trace.");
    if (rows.length + 1 > MAX_STARTS) return bad(`more-${rows[MAX_STARTS - 1]!.index}`, `A trace takes at most ${MAX_STARTS} payments: remove ${rows.length + 1 - MAX_STARTS}.`);
    const seen = new Set([`${txid.toLowerCase()}|${f.vout.trim() ? String(Number(f.vout.trim())) : ""}|${f.to.trim()}`]);
    for (const { row, index } of rows) {
      const n = `Payment ${index + 2}`;
      const at = `more-${index}` as const;
      const id = extractId(row.txid);
      if (!/^[0-9a-fA-F]{64}$/.test(id)) return bad(at, `${n}: enter a transaction id (64 characters, 0–9 and a–f).`);
      const [vout, to] = [row.vout.trim(), row.to.trim()];
      if (vout && to) return bad(at, `${n}: fill in either the payment number or the recipient address, not both.`);
      if (!vout && !to) return bad(at, `${n}: say which payment of the transaction is meant, its payment number or the address it paid.`);
      if (vout && (!/^\d+$/.test(vout) || Number(vout) > 4_294_967_295)) return bad(at, `${n}: the payment number must be a whole number (0, 1, 2…).`);
      if (to && looksLikeAccountAddress(to)) return bad(at, `${n}: that is ${chainOf(to).split(":")[0]}, not a Bitcoin one.`);
      const key = `${id.toLowerCase()}|${vout ? String(Number(vout)) : ""}|${to}`;
      if (seen.has(key)) return bad(at, `${n} is in the list twice: each payment can start the trace once.`);
      seen.add(key);
      more.push({ txid: id, vout: vout ? Number(vout) : null, to: to || null });
    }
  }
  const min = f.minBtc.trim() ? parseBtc(f.minBtc) : null;
  if (f.minBtc.trim() && min === null) return bad("minBtc", "The minimum must be an amount in BTC, e.g. 0.01 (or 0,01).");
  if (min !== null && min > 21_000_000n * 100_000_000n) return bad("minBtc", "The minimum is larger than all bitcoin in existence.");
  // Limits are checked, never changed silently.
  const limit = (s: string, name: string, max: number, d: number): number | string => {
    if (!s.trim()) return d;
    if (!/^\d+$/.test(s.trim())) return `${name} must be a whole number.`;
    const n = Number(s.trim());
    return n < 1 || n > max ? `${name} must be between 1 and ${max}.` : n;
  };
  const hops = limit(f.maxHops, "Most steps", 100, Number(steps(f)));
  if (typeof hops === "string") return bad("maxHops", hops);
  const txs = limit(f.maxTxs, "Max transactions", 5000, usualTxs(1 + rows.length, f.direction));
  if (typeof txs === "string") return bad("maxTxs", txs);
  return {
    txid,
    vout: f.vout.trim() ? Number(f.vout.trim()) : null,
    to: f.to.trim() || null,
    ...(more.length > 0 ? { more } : {}),
    direction: f.direction,
    max_hops: hops,
    max_txs: txs,
    min_sats: min !== null ? Number(min) : null,
    check_addresses: f.checkAddresses,
    share_sats: f.share ?? null,
    mixed_in: f.mixed ?? null,
    continued_from: f.from ?? null,
    as_of_height: f.asOf ?? null,
    ...(f.pastStart ? { past_start: true } : {}),
  };
}
