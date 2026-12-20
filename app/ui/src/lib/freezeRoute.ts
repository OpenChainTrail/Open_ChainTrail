// The freeze route (ADR-0084): where a token its issuer can freeze sits at an address now and the
// issuer has not frozen it, one line says so and what to do. Facts read now (the balance and the
// issuer's freeze list, ADR-0051) and the issuer's power to freeze; never who holds the address.

import type { AccountChain, FreezeView, TokenBalanceView } from "../api/types";
import { knownToken } from "./assets";
import { formatUnitsShort } from "./format";
import { type Trace, severalStarts } from "./model";
import type { Block } from "./report";

/** What the issuer's freeze list said, read now: on it, not on it, the two sources disagreeing,
 * or not read. */
export type FrozenState = "frozen" | "not_frozen" | "unsure" | "unread";

/** An official token an issuer can freeze, held at an address now. */
export interface HeldNow {
  symbol: string;
  decimals: number;
  issuer: string;
  /** Base units. */
  amount: bigint;
  state: FrozenState;
}

/** The freezable official tokens an address holds now, largest first, each with what its
 * issuer's freeze list said. A look-alike token (another contract with the same symbol) is
 * never one: only the issuer's own contract can be frozen by the issuer. */
export function heldNow(chain: AccountChain, tokens: TokenBalanceView[] | null | undefined, freezes: FreezeView[] | null | undefined): HeldNow[] {
  const out: HeldNow[] = [];
  for (const t of tokens ?? []) {
    const known = knownToken(chain, t.asset.contract);
    if (!known?.issuer) continue;
    const amount = BigInt(t.amount);
    if (amount <= 0n) continue;
    const f = (freezes ?? []).find((x) => knownToken(chain, x.asset.contract) === known);
    const state: FrozenState = !f ? "unread" : f.check === "disagrees" ? "unsure" : f.listed ? "frozen" : "not_frozen";
    out.push({ symbol: known.symbol, decimals: known.decimals, issuer: known.issuer, amount, state });
  }
  return out.sort((a, b) => (b.amount > a.amount ? 1 : b.amount < a.amount ? -1 : 0));
}

/** Whether the line asks for quick action: the tokens are there and not frozen (or not known to be). */
export function freezable(h: HeldNow): boolean {
  return h.state !== "frozen";
}

/** The line, with `who` the address as the page names it ("This address", "The address the
 * traced payment went to"). */
export function freezeRouteLine(h: HeldNow, who: string): string {
  const amount = `${formatUnitsShort(h.amount, h.decimals)} ${h.symbol}`;
  if (h.state === "frozen") return `${who} holds ${amount} now, and it is on ${h.issuer}'s freeze list: it cannot send ${h.symbol} in the official contract.`;
  const state =
    h.state === "not_frozen"
      ? `, and it is not on ${h.issuer}'s freeze list`
      : h.state === "unsure"
        ? `; whether it is on ${h.issuer}'s freeze list is not known (the sources disagree)`
        : `; ${h.issuer}'s freeze list was not read`;
  return `${who} holds ${amount} now${state}. ${h.issuer} can freeze ${h.symbol} at an address when the police ask: tell them quickly, with this address. It may be a service's wallet that holds other people's funds too.`;
}

/** In a report of a forward trace of a token its issuer can freeze: the freeze route, said as
 * what can be done, since a report reads no balance (the address page reads it when opened). */
export function freezeRouteBlocks(t: Trace): Block[] {
  if (t.chain === "bitcoin" || t.direction !== "forward") return [];
  const token = knownToken(t.chain, t.seedAsset.contract);
  if (!token?.issuer) return [];
  // Several starts (ADR-0095): several addresses were paid; the report's table of the starts names each.
  const paid = severalStarts(t) ? null : t.graph.nodes.find((n) => n.seed)?.address;
  const went = severalStarts(t) ? "The addresses the traced payments went to" : "The address the traced payment went to";
  return [
    {
      kind: "callout",
      tone: "caution",
      text: `${token.issuer} can freeze ${token.symbol} at an address when the police ask. ${paid ? `${went} (${paid})` : went} and any address still holding traced funds may hold ${token.symbol} now: ChainTrail's address page reads the balance and ${token.issuer}'s freeze list when it is opened. Ask quickly: funds can move at any time.`,
    },
  ];
}
