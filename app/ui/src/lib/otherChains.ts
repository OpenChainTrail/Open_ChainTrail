// "Not found" on one chain, offered on the others (ADR-0089). An outside review saw a victim paste
// a Tron transaction id under the Trace page's default chain, Bitcoin, read "Not found on the
// blockchain (check for a typo)" and think the id was wrong. Bitcoin and Tron ids look alike
// (64 hex digits), and so do Ethereum's and its rollups' (0x and 64).
//
// The page offers one button that asks the chains the id's shape fits and opens the one that has
// it. It is a button, never automatic: each lookup tells another host about the id, and the
// button names those hosts (from `lib/privacy.ts`, the one list of who sees what).

import type { Chain } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { type PrivacyArea, PRIVACY_ROWS } from "./privacy";

/** The chains, other than `chain`, whose transaction ids have this id's shape, in the order they
 * are asked (as the top search asks: Bitcoin before Tron, Ethereum before its rollups). */
export function otherChains(id: string, chain: Chain): Chain[] {
  const t = id.trim();
  const fits: Chain[] = /^[0-9a-fA-F]{64}$/.test(t)
    ? ["bitcoin", "tron"]
    : /^0[xX][0-9a-fA-F]{64}$/.test(t)
      ? ["ethereum", "arbitrum", "base", "optimism"]
      : [];
  return fits.filter((c) => c !== chain);
}

/** The part of "Who sees your lookups" a chain is in. */
export function areaOf(c: Chain): PrivacyArea {
  return c === "bitcoin" ? "bitcoin" : c === "tron" ? "tron" : c === "ethereum" ? "ethereum" : "rollups";
}

/** The hosts that see a lookup on these chains, once each, as "Who sees your lookups" lists them. */
export function lookupHosts(chains: Chain[]): string[] {
  const areas = new Set(chains.map(areaOf));
  return [
    ...new Set(PRIVACY_ROWS.filter((r) => areas.has(r.area) && r.action === "Lookups and traces").flatMap((r) => r.hosts.map((h) => h.host))),
  ];
}

/** "Tron", "Bitcoin", "Arbitrum One, Base and OP Mainnet". */
export function chainList(chains: Chain[]): string {
  const names = chains.map((c) => CHAIN_NAMES[c]);
  return names.length <= 1 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}
