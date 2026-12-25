// The running-work strip's line for a comparison of wallets, apart from `connect.ts` so that the rest of that page loads with it.

import type { TraceProgress } from "../api/types";
import { plural, formatInt } from "./format";

/** Progress in the strip and on the page. */
export function compareProgressText(p: TraceProgress): string {
  return `${plural(p.txs_examined, "wallet")} read, at most ${formatInt(p.pending)} to go`;
}
