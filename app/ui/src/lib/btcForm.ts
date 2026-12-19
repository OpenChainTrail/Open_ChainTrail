// The Bitcoin trace form as a request (the trace page's, and a trace followed from a board, ADR-0074).

import type { TraceRequest } from "../api/types";
import type { FieldError } from "./formError";
import { extractId, looksLikeAccountAddress, looksLikeAddress, parseBtc } from "./format";
import { DEFAULT_MAX_HOPS, DEFAULT_MAX_TXS, type TraceParams } from "./route";

export interface FormState {
  txid: string;
  vout: string;
  to: string;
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
  /** Limits came with a link (an example, a shared trace): a new transaction id starts
   * from the defaults again instead of quietly keeping them. */
  linkLimits?: boolean;
}

/** Limits that differ from the defaults, in words ("max hops 3"). */
export function customLimits(f: FormState): string[] {
  const out: string[] = [];
  if (f.maxHops.trim() && f.maxHops.trim() !== String(DEFAULT_MAX_HOPS)) out.push(`max hops ${f.maxHops.trim()}`);
  if (f.maxTxs.trim() && f.maxTxs.trim() !== String(DEFAULT_MAX_TXS)) out.push(`max transactions ${f.maxTxs.trim()}`);
  if (f.minBtc.trim()) out.push(`branches under ${f.minBtc.trim()} BTC ignored`);
  if (!f.checkAddresses) out.push("address checks off");
  return out;
}

export const DEFAULT_LIMITS = {
  maxHops: String(DEFAULT_MAX_HOPS),
  maxTxs: String(DEFAULT_MAX_TXS),
  minBtc: "",
  checkAddresses: true,
};

export function fromParams(p: TraceParams | null): FormState {
  return {
    txid: p?.txid ?? "",
    vout: p?.vout !== undefined ? String(p.vout) : "",
    to: p?.to ?? "",
    direction: p?.direction ?? "forward",
    maxHops: String(p?.maxHops ?? DEFAULT_MAX_HOPS),
    maxTxs: String(p?.maxTxs ?? DEFAULT_MAX_TXS),
    minBtc: p?.minBtc ?? "",
    checkAddresses: p?.checkAddresses ?? true,
    share: p?.share,
    mixed: p?.mixed,
    from: p?.from,
    asOf: p?.asOf,
    look: p?.look,
    through: p?.through,
    linkLimits:
      p !== null &&
      ((p.maxHops ?? DEFAULT_MAX_HOPS) !== DEFAULT_MAX_HOPS ||
        (p.maxTxs ?? DEFAULT_MAX_TXS) !== DEFAULT_MAX_TXS ||
        !!p.minBtc ||
        p.checkAddresses === false),
  };
}

export type BitcoinField = "txid" | "vout" | "to" | "minBtc" | "maxHops" | "maxTxs";

/** Checks what was typed; an error names the field it is about (audit A11Y-12). */
export function toRequest(f: FormState): TraceRequest | FieldError<BitcoinField> {
  const bad = (field: BitcoinField, message: string): FieldError<BitcoinField> => ({ field, message });
  // Explorer links are accepted: the transaction id is taken from them.
  const txid = extractId(f.txid);
  if (/^0[xX][0-9a-fA-F]{64}$/.test(txid)) return bad("txid", "That is an Ethereum transaction hash: choose Ethereum above.");
  if (looksLikeAccountAddress(txid) || looksLikeAccountAddress(f.to))
    return bad(looksLikeAccountAddress(txid) ? "txid" : "to", "That is an Ethereum or Tron address: choose the chain above, then trace one of its transactions.");
  if (!/^[0-9a-fA-F]{64}$/.test(txid))
    return bad(
      "txid",
      looksLikeAddress(txid)
        ? "That is an address, not a transaction id. Look it up with the search at the top to see its transactions, then trace one of them (or put the address in “or paid to address”)."
        : "Enter a transaction id: 64 characters, 0–9 and a–f.",
    );
  if (f.vout.trim() && f.to.trim()) return bad("vout", "Fill in either the output number or the recipient address, not both.");
  if (f.vout.trim() && !/^\d+$/.test(f.vout.trim())) return bad("vout", "The output number must be a whole number (0, 1, 2…).");
  if (f.vout.trim() && Number(f.vout.trim()) > 4_294_967_295) return bad("vout", "That output number is too large.");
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
  const hops = limit(f.maxHops, "Max hops", 100, DEFAULT_MAX_HOPS);
  if (typeof hops === "string") return bad("maxHops", hops);
  const txs = limit(f.maxTxs, "Max transactions", 5000, DEFAULT_MAX_TXS);
  if (typeof txs === "string") return bad("maxTxs", txs);
  return {
    txid,
    vout: f.vout.trim() ? Number(f.vout.trim()) : null,
    to: f.to.trim() || null,
    direction: f.direction,
    max_hops: hops,
    max_txs: txs,
    min_sats: min !== null ? Number(min) : null,
    check_addresses: f.checkAddresses,
    share_sats: f.share ?? null,
    mixed_in: f.mixed ?? null,
    continued_from: f.from ?? null,
    as_of_height: f.asOf ?? null,
  };
}
