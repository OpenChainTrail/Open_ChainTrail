import type { Chain, SeedWalletView, WithdrawalSeedView } from "../api/types";

/** Chains a withdrawal can be read on, with the names shown in the form. */
export const WITHDRAWAL_CHAINS: [Chain, string][] = [
  ["ethereum", "Ethereum"],
  ["tron", "Tron"],
  ["bitcoin", "Bitcoin"],
  ["arbitrum", "Arbitrum"],
  ["optimism", "OP Mainnet"],
  ["base", "Base"],
];

/** What one paying wallet's state means, in words. A wallet another label names is never written. */
export function seedWalletLine(w: SeedWalletView, exchange: string, saved = false): string {
  if (w.status === "known") return `Already labelled ${exchange}. Nothing to add.`;
  if (w.status === "conflict") {
    const names = [...new Set(w.labels.map((l) => l.entity))].join(", ");
    return `Not labelled: an existing label names ${names}. Look the address up before deciding; you can still add one under "Add your own label".`;
  }
  return saved ? `Saved as your own label: ${exchange}.` : "No label yet.";
}

/** The sentence above the list of paying wallets. */
export function seedSummary(v: WithdrawalSeedView): string {
  const n = v.wallets.length;
  const when = v.day ? ` on ${v.day}` : "";
  const read =
    v.chain === "bitcoin"
      ? `The transaction${when} spent coins of ${n} address${n === 1 ? "" : "es"}. Addresses spent together in one ordinary payment are taken to share an owner (an inference, not a fact).`
      : `The transaction${when} paid your address from ${n} wallet${n === 1 ? "" : "s"}.`;
  if (v.saved > 0) {
    return `${read} Saved ${v.saved} label${v.saved === 1 ? "" : "s"} as ${v.exchange}, at Medium: later traces stop there and name it, marked as your own label.`;
  }
  return read;
}
