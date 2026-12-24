// A contract known by its code (ADR-0127, TRACING.md §4.1a). Many services give each customer a
// small contract as their deposit address and make all of them with one code, so one more
// contract with that code is one of theirs. An inference: "likely", at the level the engine gives
// it, and "possibly" where that is Low. The list of codes names nobody; the name is the label of
// the wallet such contracts pay.

import type { Claim, DepositCodeView } from "../api/types";
import { formatInt, formatUtcDate, shortId } from "./format";
import { CONFIDENCE_NAMES } from "./meaning";

export const DEPOSIT_CODE_RULE = "account.deposit_code";

/** Whether an end was named, or found to be a service's, by the contract's code. */
export function byItsCode(claim: Claim): boolean {
  return claim.kind === "inference" && claim.heuristic === DEPOSIT_CODE_RULE;
}

/** The list of codes an end's evidence rests on (its pack's id), or null. */
export function depositCodeList(claim: Claim): string | null {
  if (claim.kind !== "inference") return null;
  for (const e of claim.evidence) {
    const list = /^its code is the same, .* \(list ([a-z0-9._-]+)[,)]/.exec(e)?.[1];
    if (list) return list;
  }
  return null;
}

export interface DepositCodeWords {
  /** "Likely a customer's deposit address at Bitso". */
  title: string;
  /** One sentence for the screen. */
  short: string;
  /** What was counted, what it means and what to do. */
  more: string[];
}

/** What the address page says of such a contract. */
export function depositCodeWords(d: DepositCodeView): DepositCodeWords {
  const who = d.label?.entity ?? null;
  const how = d.confidence === "low" ? "Possibly" : "Likely";
  const level = CONFIDENCE_NAMES[d.confidence].toLowerCase();
  const when = d.as_of ? ` when they were counted (${dayOf(d.as_of)})` : "";
  return {
    title: who ? `${how} a customer's deposit address at ${who}` : `${how} a customer's deposit address at a service no label names`,
    short: who
      ? `Its contract code is the same as that of ${who}'s other deposit contracts. Inferred, ${level} confidence.`
      : `Its contract code is the same as that of many contracts that all pay one wallet, ${shortId(d.pays)}. Inferred, ${level} confidence.`,
    more: [
      `${formatInt(d.contracts)} contracts on Ethereum had exactly this code${when}. ${formatInt(d.paying)} of them were seen paying out, and nearly all of those paid ${who ? `${who}'s wallets` : "one wallet"}.`,
      "A service makes such a contract for each customer, so what this one receives is one customer's, not many people's funds put together.",
      who
        ? `Whose account it is only ${who} can say: give them this address and the payment into it. Anyone can make a contract with the same code, so this is a lead, not proof.`
        : "Whoever runs that wallet can say whose account it is. Anyone can make a contract with the same code, so this is a lead, not proof.",
    ],
  };
}

function dayOf(date: string): string {
  const t = Date.parse(`${date}T00:00:00Z`);
  return Number.isNaN(t) ? date : formatUtcDate(t / 1000);
}
