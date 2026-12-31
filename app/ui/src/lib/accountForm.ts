// The Ethereum/Tron trace form: what was typed, checked and turned into a request (pure,
// unit-tested; the page is views/AccountTraceView.tsx).

import { pasteHint } from "./pasteHint";
import type { AccountChain, AccountTraceRequest, AllocationRule } from "../api/types";
import { aChain, isEvm, NATIVE } from "./assets";
import { extractId, formatInt, isAccountTxHash, looksLikeAccountAddress, looksLikeAddress, parseUnits } from "./format";
import { type AccountTraceParams, DEFAULT_MAX_HISTORY, DEFAULT_MAX_HOPS, MAX_STARTS, usualAddresses, usualReads } from "./route";
import type { FieldError } from "./formError";

/** One more payment of a trace from several (ADR-0095), as typed: a transaction and the address
 * it paid. A follow-up of a whole lead carries each transfer's share and mixing point too. */
export interface MoreRow {
  hash: string;
  to: string;
  share?: string;
  mixed?: string;
}

export const EMPTY_ROW: MoreRow = { hash: "", to: "" };

export interface FormState {
  hash: string;
  to: string;
  /** More payments traced together with the first, in the same asset ("Add another payment"). */
  more?: MoreRow[];
  /** Token contract; empty for the native coin. */
  token: string;
  direction: "forward" | "backward";
  rule: AllocationRule;
  maxHops: string;
  maxAddresses: string;
  maxHistory: string;
  /** Minimum branch, as typed in the traced asset. */
  min: string;
  checkAddresses: boolean;
  /** Continuing an earlier trace: its share (base units) and earlier mixing. */
  share?: string;
  mixed?: string;
  from?: string;
  /** Trace as the chain stood at this block (a saved trace re-run at its recorded tip). */
  asOf?: number;
  /** One step past a sweep (route `look`). */
  look?: boolean;
  /** Traced on through a service (route `through`, ADR-0077). */
  through?: boolean;
  /** Past a possible payout chain (route `chained`). */
  chained?: boolean;
  /** Starts at a payment out possibly made for the money traced before (route `matched`, ADR-0134). */
  matched?: boolean;
  /** Limits came with a link: a new transaction starts from the defaults again. */
  linkLimits?: boolean;
  /** This is the person's own payment (display only). */
  own?: boolean;
}

/** Changing what is traced ends a continuation: its share, its mixing point and how it came about belong to that
 * payment only. The other payments lose theirs with it: every start is whole again. */
export function otherSeed(f: FormState, change: Partial<Pick<FormState, "hash" | "to" | "token" | "direction">>): FormState {
  return {
    ...f,
    ...change,
    ...{ share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined, chained: undefined, matched: undefined },
    ...(f.more ? { more: f.more.map((m) => ({ hash: m.hash, to: m.to })) } : {}),
  };
}

const DEFAULT_LIMITS = {
  maxHops: String(DEFAULT_MAX_HOPS),
  maxHistory: String(DEFAULT_MAX_HISTORY),
  min: "",
  checkAddresses: true,
};

export function fromParams(p: AccountTraceParams | null): FormState {
  return {
    hash: p?.hash ?? "",
    to: p?.to ?? "",
    ...(p?.more && p.more.length > 0 ? { more: p.more.map((m) => ({ ...m })) } : {}),
    token: p?.token ?? "",
    direction: p?.direction ?? "forward",
    rule: p?.rule ?? "pro_rata",
    maxHops: String(p?.maxHops ?? DEFAULT_MAX_HOPS),
    maxAddresses: String(p?.maxAddresses ?? (p ? usualReads(p) : usualAddresses([]))),
    maxHistory: String(p?.maxHistory ?? DEFAULT_MAX_HISTORY),
    min: p?.min ?? "",
    checkAddresses: p?.checkAddresses ?? true,
    share: p?.share,
    mixed: p?.mixed,
    from: p?.from,
    asOf: p?.asOf,
    look: p?.look,
    through: p?.through,
    chained: p?.chained,
    matched: p?.matched,
    own: p?.own,
    linkLimits:
      p !== null &&
      ((p.maxHops ?? DEFAULT_MAX_HOPS) !== DEFAULT_MAX_HOPS ||
        (p.maxAddresses !== undefined && p.maxAddresses !== usualReads(p)) ||
        (p.maxHistory ?? DEFAULT_MAX_HISTORY) !== DEFAULT_MAX_HISTORY ||
        !!p.min ||
        p.checkAddresses === false),
  };
}

/** The address histories a trace of this form's payments reads at most, unless set. */
const usual = (f: FormState): string => String(usualAddresses([f.to, ...filledRows(f).map(({ row }) => row.to)]));

/** The form with these limits back at the defaults. */
export const withDefaults = (f: FormState): FormState => ({ ...f, ...DEFAULT_LIMITS, maxAddresses: usual(f), linkLimits: false });

/** The form after a change of the addresses its payments went to. What the trace may read goes with their number, unless it
 * was set (ADR-0178). */
export function withPayments(f: FormState, change: Partial<Pick<FormState, "to" | "more">>): FormState {
  const next = { ...f, ...change };
  return f.maxAddresses.trim() === usual(f) ? { ...next, maxAddresses: usual(next) } : next;
}

/** Limits that differ from the defaults, in words. */
export function customLimits(f: FormState, symbol: string): string[] {
  const out: string[] = [];
  if (f.maxHops.trim() && f.maxHops.trim() !== String(DEFAULT_MAX_HOPS)) out.push(`at most ${f.maxHops.trim()} step${f.maxHops.trim() === "1" ? "" : "s"}`);
  if (f.maxAddresses.trim() && f.maxAddresses.trim() !== usual(f))
    out.push(`max addresses ${f.maxAddresses.trim()}`);
  if (f.maxHistory.trim() && f.maxHistory.trim() !== String(DEFAULT_MAX_HISTORY))
    out.push(`history limit ${f.maxHistory.trim()}`);
  if (f.min.trim()) out.push(`branches under ${f.min.trim()} ${symbol} ignored`);
  if (!f.checkAddresses) out.push("address checks off");
  return out;
}

/** The address forms of each chain. */
function validAddress(chain: AccountChain, a: string): boolean {
  return isEvm(chain) ? /^0[xX][0-9a-fA-F]{40}$/.test(a) : /^T[1-9A-HJ-NP-Za-km-z]{33}$/.test(a);
}

/** `more-N`: the N-th more payment's row (from 0). */
export type AccountField = "hash" | "to" | "token" | "maxHops" | "maxAddresses" | "maxHistory" | "min" | `more-${number}`;

/** The rows of more payments that hold anything (an empty row is no payment). */
export function filledRows(f: FormState): { row: MoreRow; index: number }[] {
  return (f.more ?? []).map((row, index) => ({ row, index })).filter(({ row }) => row.hash.trim() || row.to.trim());
}

/** Checks what was typed; `decimals` of the traced asset are needed only for a minimum. An error
 * names the field it is about. */
export function toAccountRequest(chain: AccountChain, f: FormState, decimals: number | null): AccountTraceRequest | FieldError<AccountField> {
  const bad = (field: AccountField, message: string): FieldError<AccountField> => ({ field, message });
  const hash = extractId(f.hash);
  if (!isAccountTxHash(hash)) {
    if (looksLikeAccountAddress(hash) || looksLikeAddress(hash))
      return bad("hash", "That is an address, not a transaction hash. Look it up with the search at the top to see its activity, then trace one of its transfers.");
    return bad("hash", pasteHint(hash) ?? `Enter ${aChain(chain)} transaction hash: ${isEvm(chain) ? "0x and " : ""}64 characters, 0–9 and a–f.`);
  }
  if (chain === "tron" && /^0[xX]/.test(hash)) return bad("hash", "Tron transaction hashes have no 0x: that looks like an Ethereum hash. Choose Ethereum above.");
  const to = f.to.trim();
  if (!to) return bad("to", "Enter the address the transaction paid (the recipient whose funds are traced).");
  if (!validAddress(chain, to)) return bad("to", `The recipient must be ${aChain(chain)} address (${isEvm(chain) ? "0x and 40 hex characters" : "T and 33 characters"}).`);
  const token = f.token.trim();
  if (token && !validAddress(chain, token)) return bad("token", `The token must be ${aChain(chain)} contract address, or empty for ${NATIVE[chain].symbol}.`);
  // More payments (ADR-0095): each checked like the first, none named twice.
  const rows = filledRows(f);
  const more: { hash: string; to: string; share_units?: string; mixed_in?: string }[] = [];
  if (rows.length + 1 > MAX_STARTS) return bad(`more-${rows[MAX_STARTS - 1]!.index}`, `A trace takes at most ${MAX_STARTS} payments: remove ${rows.length + 1 - MAX_STARTS}.`);
  const norm = (h: string, a: string) => `${h.toLowerCase().replace(/^0x/, "")}|${isEvm(chain) ? a.toLowerCase() : a}`;
  const seen = new Set([norm(hash, to)]);
  for (const { row, index } of rows) {
    const n = `Payment ${index + 2}`;
    const at = `more-${index}` as const;
    const h = extractId(row.hash);
    if (!isAccountTxHash(h) || (chain === "tron" && /^0[xX]/.test(h)))
      return bad(at, `${n}: enter ${aChain(chain)} transaction hash (${isEvm(chain) ? "0x and " : ""}64 characters, 0–9 and a–f).`);
    const a = row.to.trim();
    if (!a) return bad(at, `${n}: enter the address the transaction paid.`);
    if (!validAddress(chain, a)) return bad(at, `${n}: the recipient must be ${aChain(chain)} address.`);
    if (seen.has(norm(h, a))) return bad(at, `${n} is in the list twice: each payment can start the trace once.`);
    seen.add(norm(h, a));
    more.push({ hash: h, to: a, ...(row.share ? { share_units: row.share } : {}), ...(row.mixed ? { mixed_in: row.mixed } : {}) });
  }
  const limit = (s: string, name: string, lo: number, hi: number, d: number): number | string => {
    if (!s.trim()) return d;
    if (!/^\d+$/.test(s.trim())) return `${name} must be a whole number.`;
    const n = Number(s.trim());
    return n < lo || n > hi ? `${name} must be between ${formatInt(lo)} and ${formatInt(hi)}.` : n;
  };
  // Limits are checked, never changed silently (the same ranges as the service).
  const hops = limit(f.maxHops, "Most steps", 1, 100, DEFAULT_MAX_HOPS);
  if (typeof hops === "string") return bad("maxHops", hops);
  const addresses = limit(f.maxAddresses, "Max addresses", 1, 2_000, usualAddresses([to, ...more.map((m) => m.to)]));
  if (typeof addresses === "string") return bad("maxAddresses", addresses);
  const historyLimit = limit(f.maxHistory, "History limit", 10, 100_000, DEFAULT_MAX_HISTORY);
  if (typeof historyLimit === "string") return bad("maxHistory", historyLimit);
  let min: bigint | null = null;
  if (f.min.trim()) {
    if (decimals === null)
      return bad("min", "The traced token's decimals are not known yet (its transaction could not be loaded): leave the minimum empty, or try again.");
    min = parseUnits(f.min, decimals);
    if (min === null) return bad("min", `The minimum must be an amount with at most ${decimals} decimals, e.g. 0.5 (or 0,5).`);
  }
  return {
    chain,
    hash,
    to,
    token: token || null,
    ...(more.length > 0 ? { more } : {}),
    direction: f.direction,
    max_hops: hops,
    max_addresses: addresses,
    max_history: historyLimit,
    min_units: min !== null ? min.toString() : null,
    rule: f.rule,
    check_addresses: f.checkAddresses,
    share_units: f.share ?? null,
    mixed_in: f.mixed ?? null,
    continued_from: f.from ?? null,
    as_of_height: f.asOf ?? null,
  };
}

