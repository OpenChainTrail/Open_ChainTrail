// What a look-up says while it runs: which blockchains are asked, in the order the service asks
// them (`AppService::resolve`), and after a while that a source is slow. Before, "Look it up"
// changed nothing on the screen until the answer came, and a second press asked again.

import { lookupId } from "./search";

/** Seconds after which the wait is said to be longer than usual. */
export const SLOW_AFTER = 8;

/** The one line under the box while `query` is looked up, `seconds` in. */
export function lookingUpText(query: string, seconds = 0): string {
  const id = lookupId(query) ?? query.trim();
  const what = /^0x[0-9a-f]{64}$/i.test(id)
    ? "Looking for this payment on Ethereum, then on Arbitrum One, Base and OP Mainnet"
    : /^[0-9a-f]{64}$/i.test(id)
      ? "Looking for this payment on Bitcoin, then on Tron"
      : "Looking this up";
  if (seconds < SLOW_AFTER) return `${what}…`;
  return `${what}. A source is slow to answer right now: this can take up to a minute.`;
}
