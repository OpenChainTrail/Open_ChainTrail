// The freeze route (ADR-0084): where a token its issuer can freeze sits at an address now and the
// issuer has not frozen it, one line says so and what to do. Facts read now (the balance and the
// issuer's freeze list, ADR-0051) and the issuer's power to freeze; never who holds the address.

import { busyStartNote } from "./busyStart";
import type { AccountChain, FreezeView, TokenBalanceView } from "../api/types";
import { knownToken } from "./assets";
import { formatUnitsShort, formatUtc } from "./format";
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
  return `${who} holds ${amount} now${state}. ${h.issuer} can freeze ${h.symbol} at an address on an official request: report it quickly, with this address. It may be a service's wallet that holds other people's funds too.`;
}

/** The address a forward trace's freeze route is about: where the traced payment went, when the
 * traced token is one its issuer can freeze. Null otherwise (Bitcoin, backward, another token,
 * several starts: the report's table of the starts names each address). */
export function freezeTarget(t: Trace): { chain: AccountChain; address: string; symbol: string; issuer: string } | null {
  if (t.chain === "bitcoin" || t.direction !== "forward" || severalStarts(t)) return null;
  const token = knownToken(t.chain, t.seedAsset.contract);
  const address = t.graph.nodes.find((n) => n.seed)?.address;
  return token?.issuer && address ? { chain: t.chain, address, symbol: token.symbol, issuer: token.issuer } : null;
}

/** What was read at the address the traced payment went to, for a report: the traced token's
 * balance there and the issuer's freeze list, with when they were read. Facts at that time
 * (ADR-0051, ADR-0084), never who holds the address. */
export interface FreezeReading {
  address: string;
  symbol: string;
  decimals: number;
  issuer: string;
  /** Base units; null: the balances could not be listed. */
  amount: bigint | null;
  state: FrozenState;
  /** Unix time of the reading. */
  readAt: number;
  /** Who answered (the chain's reader); null where the freeze list was not read. */
  source: string | null;
}

/** The reading for a report from an address page's answer; `arrived`: when the answer came (Unix
 * time), used where the freeze list's own time of reading is absent. */
export function freezeReading(
  chain: AccountChain,
  address: string,
  contract: string | null,
  view: { tokens?: TokenBalanceView[] | null; freezes?: FreezeView[] | null },
  arrived: number,
): FreezeReading | null {
  const known = knownToken(chain, contract);
  if (!known?.issuer) return null;
  const f = (view.freezes ?? []).find((x) => knownToken(chain, x.asset.contract) === known);
  const balance = (view.tokens ?? []).find((x) => knownToken(chain, x.asset.contract) === known);
  return {
    address,
    symbol: known.symbol,
    decimals: known.decimals,
    issuer: known.issuer,
    amount: view.tokens ? BigInt(balance?.amount ?? "0") : null,
    state: !f ? "unread" : f.check === "disagrees" ? "unsure" : f.listed ? "frozen" : "not_frozen",
    readAt: f?.read_at ?? arrived,
    source: f?.source ?? null,
  };
}

/** A reading in a report's words: what was read, when, and that it is a reading at that time. */
export function freezeReadingText(r: FreezeReading): string {
  const { read, basis, act, whose } = freezeReadingParts(r);
  return `${read} ${basis} ${act}${whose ? ` ${whose}` : ""}`;
}

/** The same in its parts: what was read, what such a reading is worth, and what to do. */
export function freezeReadingParts(r: FreezeReading, who = `the address the traced payment went to (${r.address})`): { read: string; basis: string; act: string; whose: string } {
  const held =
    r.amount === null
      ? `its ${r.symbol} balance could not be read`
      : r.amount === 0n
        ? `it held no ${r.symbol}`
        : `it held ${formatUnitsShort(r.amount, r.decimals)} ${r.symbol}`;
  const listed =
    r.state === "frozen"
      ? `it was on ${r.issuer}'s freeze list (it could not send ${r.symbol} in the official contract)`
      : r.state === "not_frozen"
        ? `it was not on ${r.issuer}'s freeze list`
        : r.state === "unsure"
          ? `whether it was on ${r.issuer}'s freeze list is not known (the sources disagreed)`
          : `${r.issuer}'s freeze list was not read`;
  const read = `OpenChainTrail read ${who} on ${formatUtc(r.readAt)}: ${held}, and ${listed}.`;
  const basis = `Read then from the token's contract${r.source ? ` as ${r.source} answered` : ""}: both can change at any time, and neither says who holds the address.`;
  const act =
    r.state === "frozen" || r.amount === 0n
      ? `${r.issuer} can freeze ${r.symbol} at an address on an official request; any address still holding traced funds may hold ${r.symbol} now.`
      : `${r.issuer} can freeze ${r.symbol} at an address on an official request: report it quickly, with this address.`;
  const whose = r.state === "frozen" || r.amount === 0n ? "" : "It may be a service's wallet that holds other people's funds too.";
  return { read, basis, act, whose };
}

/** The same for a text the person copies and sends, to whoever it goes: who can freeze the token, and what was
 * read at the address paid, or that nothing was. Nothing where no issuer can freeze it. */
export function freezeLines(t: Trace, reading: FreezeReading | null): string[] {
  const token = t.chain === "bitcoin" || t.direction !== "forward" ? undefined : knownToken(t.chain, t.seedAsset.contract);
  if (!token?.issuer) return [];
  const can = `${token.issuer}, which issues ${token.symbol}, can freeze it at an address on an official request.`;
  // A read that brought neither says nothing about the address: said as none.
  if (!reading || (reading.amount === null && reading.state === "unread")) return [`${can} The balance and ${token.issuer}'s freeze list at ${severalStarts(t) ? "the addresses" : "the address"} paid were not read for this text.`];
  const { read, basis } = freezeReadingParts(reading);
  return [`${can} ${read}`, basis];
}

/** In a report of a forward trace of a token its issuer can freeze: the freeze route. With the
 * reading the screen made (`lib/freezeRead.ts`), the balance and freeze state as read, with the
 * time; `"not_read"`: said plainly that they were not read for this report; absent (a report
 * that reads nothing, as a case report of saved traces): what can be done. */
export function freezeRouteBlocks(t: Trace, reading?: FreezeReading | "not_read" | null): Block[] {
  if (t.chain === "bitcoin" || t.direction !== "forward") return [];
  const token = knownToken(t.chain, t.seedAsset.contract);
  if (!token?.issuer) return [];
  // What was read and what to do in the box, near the top of page one; what a reading is worth, under it.
  // A read that brought neither says nothing about the address: said as not read, as in the copied text.
  const empty = reading && reading !== "not_read" && reading.amount === null && reading.state === "unread";
  if (reading && reading !== "not_read" && !empty) {
    const { read, basis, act, whose } = freezeReadingParts(reading, "the address paid");
    return [
      { kind: "callout", tone: "caution", text: `${act} ${read}` },
      { kind: "text", style: "small", text: `${whose && !busyStartNote(t) ? `${whose} ` : ""}${basis}` },
    ];
  }
  // Several starts (ADR-0095): several addresses were paid; the report's table of the starts names each.
  const paid = severalStarts(t) ? null : t.graph.nodes.find((n) => n.seed)?.address;
  const went = severalStarts(t) ? "The addresses the traced payments went to" : "The address the traced payment went to";
  const unread = reading === "not_read" || empty ? `The balance and ${token.issuer}'s freeze list at ${paid ?? "these addresses"} were not read for this report (the read did not finish): it states neither. ` : "";
  return [
    {
      kind: "callout",
      tone: "caution",
      text: `${unread}${token.issuer} can freeze ${token.symbol} at an address on an official request. ${paid ? `${went} (${paid})` : went} and any address still holding traced funds may hold ${token.symbol} now. OpenChainTrail reads an address's balance and ${token.issuer}'s freeze list when the address is looked up there. Ask quickly: funds can move at any time.`,
    },
  ];
}
