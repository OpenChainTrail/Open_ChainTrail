// What a transaction page says of the contract it called and the method, where the source of
// the contract names neither (Tron has no Sourcify; before: "a contract call, not named" for
// a plain USDT payment).

import type { AccountChain, AccountTxView } from "../api/types";
import { knownToken } from "./assets";
import { tokenSymbol } from "./format";

/** The token standard's methods by their id (ERC-20, which TRC-20 copies): the id is the first
 * bytes of the hash of the method's signature, so it names the method; that the contract does
 * what the standard says is not read, hence "probably". */
const STANDARD_METHODS: Record<string, string> = {
  "0xa9059cbb": "probably a token transfer",
  "0x23b872dd": "probably a token transfer on another's behalf",
  "0x095ea7b3": "probably a permission to spend tokens",
};

export function standardMethod(selector: string): string | null {
  return STANDARD_METHODS[selector.toLowerCase()] ?? null;
}

/** The same at the Standard level, without the trade's words. */
const PLAIN_METHODS: Record<string, string> = {
  "0xa9059cbb": "it probably sent tokens",
  "0x23b872dd": "it probably sent tokens for someone else",
  "0x095ea7b3": "it probably let another address spend tokens",
};

/** Whether the token contract the transaction called recorded a transfer in it: then the chain itself
 * shows what the call did, and "probably" would doubt it. */
export function movedByCall(tx: Pick<AccountTxView, "to" | "transfers">): boolean {
  return tx.to !== null && tx.transfers.some((t) => t.asset.contract?.toLowerCase() === tx.to!.toLowerCase());
}

/** The "The contract it used" card's line: which contract this is where that is known, and the method. A
 * token's symbol is only what its contract calls itself; an issuer's own deployment is known by
 * its address (`KNOWN_TOKENS`). */
export function calledText(chain: AccountChain, tx: Pick<AccountTxView, "to" | "method" | "transfers">, named: string | null, advanced: boolean): string {
  const known = knownToken(chain, tx.to);
  const own = tx.transfers.find((t) => t.asset.contract !== null && tx.to !== null && t.asset.contract.toLowerCase() === tx.to.toLowerCase());
  const what = known
    ? `This is ${known.issuer}'s own ${known.symbol} contract (known by its address). `
    : own
      ? `This is the contract of the token that calls itself ${tokenSymbol(own.asset.symbol)} (a name any token can take). `
      : "";
  // The transfers below are the chain's own record: where the token called moved in one, "probably" would doubt it.
  const guess = advanced ? standardMethod(tx.method ?? "") : (PLAIN_METHODS[(tx.method ?? "").toLowerCase()] ?? null);
  const standard = guess && own && /token transfer|sent tokens/.test(guess) ? guess.replace("probably ", "") : guess;
  const how = named ?? (standard && advanced ? `${standard} (read from the call's first bytes, ${tx.method})` : standard) ?? (advanced ? (tx.method ?? "a function") : "a function");
  return `${what}What it did: ${how}; the value moved is in the transfers below.`;
}

