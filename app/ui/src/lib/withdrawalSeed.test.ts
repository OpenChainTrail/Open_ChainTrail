import { describe, expect, it } from "vitest";
import type { LabelView, SeedWalletView, WithdrawalSeedView } from "../api/types";
import { seedSummary, seedWalletLine } from "./withdrawalSeed";

const wallet = (status: SeedWalletView["status"], entities: string[] = []): SeedWalletView => ({
  address: "TTd9qHyjqiUkfTxe3gotbuTMpjU8LEbpkN",
  status,
  labels: entities.map((entity) => ({ entity }) as LabelView),
  note: "",
});
const view = (patch: Partial<WithdrawalSeedView>): WithdrawalSeedView => ({
  chain: "tron",
  hash: "ab",
  day: "2024-10-29",
  exchange: "Kraken",
  to: "T…",
  wallets: [wallet("new")],
  saved: 0,
  ...patch,
});

describe("withdrawal seed wording", () => {
  it("names who an existing label says owns a wallet that is not written", () => {
    const line = seedWalletLine(wallet("conflict", ["Gemini", "Gemini"]), "Kraken");
    expect(line).toContain("Not labelled");
    expect(line).toContain("names Gemini.");
  });

  it("says nothing is added for a wallet already under the exchange", () => {
    expect(seedWalletLine(wallet("known", ["Kraken"]), "Kraken")).toBe("Already labelled Kraken. Nothing to add.");
  });

  it("says a new wallet was saved once it was", () => {
    expect(seedWalletLine(wallet("new"), "Kraken")).toBe("No label yet.");
    expect(seedWalletLine(wallet("new"), "Kraken", true)).toBe("Saved as your own label: Kraken.");
  });

  it("calls the shared ownership of Bitcoin inputs an inference", () => {
    const text = seedSummary(view({ chain: "bitcoin", wallets: [wallet("new"), wallet("new")] }));
    expect(text).toContain("2 addresses");
    expect(text).toContain("an inference, not a fact");
  });

  it("says a saved label is the user's own", () => {
    const text = seedSummary(view({ saved: 1 }));
    expect(text).toContain("Saved 1 label as Kraken");
    expect(text).toContain("your own label");
  });
});
