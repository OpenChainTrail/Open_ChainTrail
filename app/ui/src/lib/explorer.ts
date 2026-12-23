// Where the built-in labels run out (ADR-0086): a free block explorer's page for an address, for the
// person to open themselves. The app never reads an explorer (ADR-0008: no scraping of label pages);
// a name tag there is the explorer's own, a lead and not proof.

import type { Chain } from "../api/types";

export interface ExplorerLink {
  /** The explorer's name, as the link says it. */
  name: string;
  url: string;
}

/** Explorers that show name tags on an address's page (Bitcoin's was looked at on 2026-12-23: its page of a
 * known exchange wallet is headed with the exchange's name). */
const EXPLORERS: Partial<Record<Chain, { name: string; page: string }>> = {
  bitcoin: { name: "Blockchain.com", page: "https://www.blockchain.com/explorer/addresses/btc/" },
  ethereum: { name: "Etherscan", page: "https://etherscan.io/address/" },
  arbitrum: { name: "Arbiscan", page: "https://arbiscan.io/address/" },
  optimism: { name: "Optimistic Etherscan", page: "https://optimistic.etherscan.io/address/" },
  base: { name: "Basescan", page: "https://basescan.org/address/" },
  tron: { name: "Tronscan", page: "https://tronscan.org/#/address/" },
};

const SHAPE: Partial<Record<Chain, RegExp>> = {
  bitcoin: /^(?:[13][1-9A-HJ-NP-Za-km-z]{25,34}|bc1[02-9ac-hj-np-z]{11,71})$/,
  ethereum: /^0x[0-9a-fA-F]{40}$/,
  arbitrum: /^0x[0-9a-fA-F]{40}$/,
  optimism: /^0x[0-9a-fA-F]{40}$/,
  base: /^0x[0-9a-fA-F]{40}$/,
  tron: /^T[1-9A-HJ-NP-Za-km-z]{33}$/,
};

/** The explorer page of `address` on `chain`, or null where no explorer with name tags fits
 * or the text is not an address of that chain (a link is built only from an address's own characters). */
export function explorerLink(chain: Chain, address: string): ExplorerLink | null {
  const e = EXPLORERS[chain];
  if (!e || !SHAPE[chain]?.test(address)) return null;
  return { name: e.name, url: e.page + address };
}
