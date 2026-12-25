// An address named by the keys its own payments show: some services put a key of theirs into every
// shared-signature address they give out, so one more address with that key is one more of theirs
// (ADR-0132, TRACING.md §3.6); and one private key runs an address on every chain, so a label on one
// of them names the others (ADR-0133, §3.7). An inference: "likely", at the level the engine gives it, and
// "possibly" where that is Low. The words of what it rests on are the engine's.

import type { Claim, KeyNameView } from "../api/types";

export const COMPANY_KEY_RULE = "label.company_key";
export const SAME_KEY_RULE = "label.same_key";

/** Whether an end was named by the address's key: one in its script, or the one that runs it. */
export function byItsKey(claim: Claim): boolean {
  return claim.kind === "inference" && (claim.heuristic === COMPANY_KEY_RULE || claim.heuristic === SAME_KEY_RULE);
}

/** What ties such an address to its service, in words. */
export function keyTie(claim: Claim): string {
  return claim.kind === "inference" && claim.heuristic === SAME_KEY_RULE ? "the private key that runs it" : "a key in its script";
}

/** The packs an end's name rests on: the list its key is in, and the one that names the service. */
export function keyPacks(claim: Claim): string[] {
  if (claim.kind !== "inference" || !byItsKey(claim)) return [];
  const said = claim.evidence.map((e) => (/ \(list ([a-z0-9._-]+)[,)]/.exec(e) ?? /\blabelled .+ by ([a-z0-9._-]+)(?: \(as of |: |$)/.exec(e))?.[1]);
  return said.filter((p) => p !== undefined);
}

export interface KeyNameWords {
  /** "Likely an address of Example Exchange". */
  title: string;
  /** One sentence for the screen, beside the marks that say it is inferred and how sure. */
  short: string;
  /** What it rests on, and what it does not show. */
  more: string[];
}

/** What the address page says of such an address. */
export function keyNameWords(k: KeyNameView): KeyNameWords {
  const low = k.confidence === "low";
  const same = k.rule === SAME_KEY_RULE;
  return {
    title: `${low ? "Possibly" : "Likely"} an address of ${k.entity}`,
    short: same ? `The private key that runs it also runs an address labelled ${k.entity}.` : `Its script holds a key that ${k.entity} puts into the shared-signature addresses it gives out${low ? ", but others could have put it there" : ""}.`,
    more: [
      ...k.evidence.map((e) => `${e.charAt(0).toUpperCase()}${e.slice(1)}.`),
      `Whose account it is only ${k.entity} can say: give them this address and the payment into it. This is a lead, not proof.`,
    ],
  };
}
