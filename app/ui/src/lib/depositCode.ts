// A contract known by its code (ADR-0127, TRACING.md §4.1a). Many services give each customer a
// small contract as their deposit address and make all of them with one code, so one more
// contract with that code is one of theirs. An inference: "likely", at the level the engine gives
// it, and "possibly" where that is Low. The list of codes names nobody; the name is the label of
// the wallet such contracts pay.

import type { Claim, DepositCodeView } from "../api/types";
import { formatInt, formatUtcDate, shortId, whose } from "./format";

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
  /** One sentence for the screen, beside the marks that say it is inferred and how sure. */
  short: string;
  /** What was counted, what it means and what to do. */
  more: string[];
}

/** What the address page says of such a contract. */
export function depositCodeWords(d: DepositCodeView): DepositCodeWords {
  const who = d.label?.entity ?? null;
  const how = d.confidence === "low" ? "Possibly" : "Likely";
  const when = d.as_of ? ` when they were counted (${dayOf(d.as_of)})` : "";
  // A possibility says what it lacks: contracts seen paying, or a sure label on the wallet they pay.
  const but = d.label?.confidence === "low" ? "the label of the wallet they pay is a low-confidence one itself" : `only ${formatInt(d.paying)} of those were seen paying out`;
  return {
    title: who ? `${how} a customer's deposit address at ${who}` : `${how} a customer's deposit address at a service no label names`,
    short: who
      ? d.confidence === "low"
        ? `Its contract code is the same as that of contracts that pay ${who}, but ${but}.`
        : `Its contract code is the same as that of ${whose(who)} other deposit contracts.`
      : `Its contract code is the same as that of many contracts that all pay one wallet, ${shortId(d.pays)}.`,
    more: [
      `${formatInt(d.contracts)} contracts on Ethereum had exactly this code${when}. ${formatInt(d.paying)} of them were seen paying out, and nearly all of those paid ${who ? `${whose(who)} wallets` : "one wallet"}.`,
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
