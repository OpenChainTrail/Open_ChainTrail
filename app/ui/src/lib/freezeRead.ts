// What the app read at the address a traced payment went to (ADR-0084): one request for each
// address while the app runs, shared by the Story's freeze line (`components/FreezeRoute.tsx`)
// and the reports, which print the same reading with its time (`freezeRouteBlocks`). A report
// never states a balance or a freeze state it did not get from here. Only what the address holds is
// asked for, not its page (ADR-0124).

import { call } from "../api/client";
import type { AccountChain, AccountHoldingsView } from "../api/types";
import { type FreezeReading, freezeReading, freezeTarget } from "./freezeRoute";
import type { Trace } from "./model";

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

/** For tests: forgets every read. */
export function forgetFreezeReads(): void {
  reads.clear();
}
