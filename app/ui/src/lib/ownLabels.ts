// "Remove my label" on the Labels page (review 5, security m6): only the user's own labels can
// be removed, never a built-in or downloaded one (a wrong one of those is reported instead).

import type { LabelView } from "../api/types";

/** The pack the user's own labels are kept in (`ct_labels::USER_PACK_ID`, `labels/user.toml`). */
export const USER_PACK = "user";

/** The names the user's own labels give an address, each once: what "Remove my label" offers.
 * Removing one takes away every label of the user's that gives the address that name. */
export function ownLabelNames(labels: LabelView[]): string[] {
  return [...new Set(labels.filter((l) => l.pack === USER_PACK).map((l) => l.entity))];
}

/** What the page says once a label is removed. */
export function removedText(entity: string, address: string, chain: string, left: number): string {
  const rest = left === 0 ? "it has no labels now" : `it still has ${left} label${left === 1 ? "" : "s"} from other sources`;
  return `Removed your label “${entity}” from ${address} on ${chain}: ${rest}.`;
}
