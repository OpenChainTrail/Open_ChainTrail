// The chain a label on the Labels page is for (audit LA-11). Labels are kept per chain: a `0x`
// address is used on Ethereum and on each rollup, often by different parties, so the page asks
// which; a Bitcoin or Tron address names its chain by its form.

import type { Chain } from "../api/types";

export const EVM_LABEL_CHAINS: readonly Chain[] = ["ethereum", "arbitrum", "optimism", "base"];
export const LABEL_CHAINS: readonly Chain[] = ["bitcoin", ...EVM_LABEL_CHAINS, "tron"];

/** The chains an address of this form can be on (all of them while nothing is typed). */
export function chainsForAddress(address: string): readonly Chain[] {
  const a = address.trim();
  if (a === "") return LABEL_CHAINS;
  if (/^0x/i.test(a)) return EVM_LABEL_CHAINS;
  if (a.startsWith("T")) return ["tron"];
  return ["bitcoin"];
}

/** The chain chosen for an address: the one chosen before while the address can be on it,
 * else the first its form allows (Ethereum for a `0x` address). */
export function chainFor(address: string, chosen?: Chain | null): Chain {
  const allowed = chainsForAddress(address);
  return chosen && allowed.includes(chosen) ? chosen : (allowed[0] ?? "ethereum");
}

/** Whether the page should ask for the chain: only a `0x` address can be on more than one. */
export function needsChainChoice(address: string): boolean {
  return chainsForAddress(address).length > 1 && address.trim() !== "";
}
