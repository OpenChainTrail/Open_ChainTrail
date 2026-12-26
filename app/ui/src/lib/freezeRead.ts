// What the app read at the address a traced payment went to (ADR-0084): one request for each
// address while the app runs, shared by the Story's freeze line (`components/FreezeRoute.tsx`)
// and the reports, which print the same reading with its time (`freezeRouteBlocks`). A report
// never states a balance or a freeze state it did not get from here. Only what the address holds is
// asked for, not its page (ADR-0124).

import { call } from "../api/client";
import type { AccountChain, AccountHoldingsView, CaseTraceView } from "../api/types";
import { knownToken } from "./assets";
import { type FreezeReading, freezeReading, freezeTarget } from "./freezeRoute";
import { importedMark } from "./imported";
import { type Trace, toTrace } from "./model";

interface Read {
  promise: Promise<AccountHoldingsView | null>;
  /** The answer and when it came (Unix time); null: the read failed; absent: not in yet. */
  got?: { view: AccountHoldingsView; at: number } | null;
}

/** Holdings read, by chain and address. */
const reads = new Map<string, Read>();

/** How long a report waits for a read not in yet. */
export const FREEZE_WAIT_MS = 8000;

/** Asks what an address holds (the app's own call; a test gives its own). */
export type AskAddress = (chain: AccountChain, address: string) => Promise<AccountHoldingsView>;
const askApp: AskAddress = (chain, address) => call("account_holdings", { chain, address });

function read(chain: AccountChain, address: string, ask: AskAddress = askApp): Read {
  const key = `${chain} ${address}`;
  let r = reads.get(key);
  if (!r) {
    const made: Read = {
      promise: ask(chain, address).then(
        (view) => {
          made.got = { view, at: Math.floor(Date.now() / 1000) };
          return view;
        },
        () => {
          made.got = null;
          // A failed read is tried again the next time it is asked for.
          reads.delete(key);
          return null;
        },
      ),
    };
    r = made;
    reads.set(key, r);
  }
  return r;
}

/** Whether `address` was read, or is being read, since the app started. */
export function alreadyRead(chain: AccountChain, address: string): boolean {
  return reads.has(`${chain} ${address}`);
}

/** What `address` holds, read once while the app runs (null: it could not be read). */
export function readAddress(chain: AccountChain, address: string): Promise<AccountHoldingsView | null> {
  return read(chain, address).promise;
}

/** For a report made on the trace's board: the reading at the address the traced payment went
 * to. It waits for the read the screen started (or starts it: one request to the chain's
 * reader, as the Story makes), `wait` milliseconds at most. `"not_read"`: it did not come;
 * null: the trace has no freeze route to read. */
export async function freezeReadingFor(t: Trace, wait = FREEZE_WAIT_MS, ask: AskAddress = askApp): Promise<FreezeReading | "not_read" | null> {
  const target = freezeTarget(t);
  if (!target || t.chain === "bitcoin") return null;
  const r = read(target.chain, target.address, ask);
  if (r.got === undefined) await Promise.race([r.promise, new Promise((done) => setTimeout(done, wait))]);
  if (!r.got) return "not_read";
  return freezeReading(target.chain, target.address, t.seedAsset.contract, r.got.view, r.got.at) ?? "not_read";
}

/** The reading already made at the address the traced payment went to, without asking again: kept with a
 * saved trace, for a report made where the address cannot be read. */
export function freezeAtHand(t: Trace): FreezeReading | null {
  const target = freezeTarget(t);
  const got = target ? reads.get(`${target.chain} ${target.address}`)?.got : null;
  return target && got ? freezeReading(target.chain, target.address, t.seedAsset.contract, got.view, got.at) : null;
}

/** For a report of a trace from an imported case file: only a reading the person asked for. Nothing in a
 * file somebody else made has this computer ask about an address by itself. */
export function freezeHeld(t: Trace): FreezeReading | "not_read" | null {
  return freezeTarget(t) ? (freezeAtHand(t) ?? "not_read") : null;
}

/** A reading as a saved trace keeps it (JSON has no big integers). */
export const keptReading = (r: FreezeReading) => ({ ...r, amount: r.amount === null ? null : r.amount.toString() });

/** The reading a saved trace kept, if it is one, of the address this trace's payment went to. */
export function readingKept(t: Trace, kept: unknown): FreezeReading | null {
  const target = freezeTarget(t);
  const k = kept as Partial<Record<keyof FreezeReading, unknown>> | null | undefined;
  const token = t.chain === "bitcoin" ? undefined : knownToken(t.chain, t.seedAsset.contract);
  if (!target || !token || !k || k.address !== target.address || k.symbol !== target.symbol) return null;
  if (typeof k.readAt !== "number" || !Number.isSafeInteger(k.readAt) || k.readAt <= 0 || !(k.amount === null || (typeof k.amount === "string" && /^\d{1,40}$/.test(k.amount)))) return null;
  if (k.state !== "frozen" && k.state !== "not_frozen" && k.state !== "unsure" && k.state !== "unread") return null;
  return {
    address: target.address,
    symbol: target.symbol,
    decimals: token.decimals,
    issuer: target.issuer,
    amount: k.amount === null ? null : BigInt(k.amount as string),
    state: k.state,
    readAt: k.readAt,
    source: typeof k.source === "string" ? k.source : null,
  };
}

/** For a case report: the reading for each saved trace that has a freeze route, by trace id. Read when the
 * report is made; where that fails, the one kept when the trace was saved (never an imported file's), with
 * its own time. */
export async function caseFreezes(traces: readonly CaseTraceView[], wait = FREEZE_WAIT_MS, ask: AskAddress = askApp): Promise<Map<string, FreezeReading | "not_read">> {
  const all = await Promise.all(
    traces.map(async (x) => {
      const t = toTrace(x.view);
      const now = importedMark(x.entry) === "not_checked" ? freezeHeld(t) : await freezeReadingFor(t, wait, ask);
      const kept = now === "not_read" && importedMark(x.entry) === undefined ? readingKept(t, (x.view_state as { freeze?: unknown } | null)?.freeze) : null;
      return [x.entry.id, kept ?? now] as const;
    }),
  );
  return new Map(all.flatMap(([id, r]) => (r === null ? [] : [[id, r] as const])));
}

/** For tests: forgets every read. */
export function forgetFreezeReads(): void {
  reads.clear();
}
