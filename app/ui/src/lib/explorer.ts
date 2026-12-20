// Where the built-in labels run out (ADR-0086): a free block explorer's page for an address, for the
// person to open themselves. The app never reads an explorer (ADR-0008: no scraping of label pages);
// a name tag there is the explorer's own, a lead and not proof.

import type { Chain } from "../api/types";

export interface ExplorerLink {
  /** The explorer's name, as the link says it. */
  name: string;
  url: string;
}

/** Explorers that show name tags on an address's page. Bitcoin has none beyond what is built in
 * (every wallet WalletExplorer names is, ADR-0063), so it has no line. */
const EXPLORERS: Partial<Record<Chain, { name: string; page: string }>> = {
  ethereum: { name: "Etherscan", page: "https://etherscan.io/address/" },
  arbitrum: { name: "Arbiscan", page: "https://arbiscan.io/address/" },
  optimism: { name: "Optimistic Etherscan", page: "https://optimistic.etherscan.io/address/" },
  base: { name: "Basescan", page: "https://basescan.org/address/" },
  tron: { name: "Tronscan", page: "https://tronscan.org/#/address/" },
};

const SHAPE: Partial<Record<Chain, RegExp>> = {
  ethereum: /^0x[0-9a-fA-F]{40}$/,
  arbitrum: /^0x[0-9a-fA-F]{40}$/,
  optimism: /^0x[0-9a-fA-F]{40}$/,
  base: /^0x[0-9a-fA-F]{40}$/,
  tron: /^T[1-9A-HJ-NP-Za-km-z]{33}$/,
};

/** The explorer page of `address` on `chain`, or null where no explorer with name tags fits (Bitcoin)
 * or the text is not an address of that chain (a link is built only from an address's own characters). */
export function explorerLink(chain: Chain, address: string): ExplorerLink | null {
  const e = EXPLORERS[chain];
  if (!e || !SHAPE[chain]?.test(address)) return null;
  return { name: e.name, url: e.page + address };
}
