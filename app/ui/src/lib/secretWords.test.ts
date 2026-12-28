import { describe, expect, it } from "vitest";
import { isWalletSecret } from "./secretWords";

// The phrase every wallet's own documentation prints as its example.
const TWELVE = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

describe("a wallet's secret in a box for addresses", () => {
  it("is known by its words, however they were copied", () => {
    const words = TWELVE.split(" ");
    expect(isWalletSecret(TWELVE)).toBe(true);
    expect(isWalletSecret(`  ${TWELVE.toUpperCase()}\n`)).toBe(true);
    expect(isWalletSecret([...words, ...words].join("\n"))).toBe(true);
    expect(isWalletSecret(words.map((w, i) => `${i + 1}. ${w}`).join("\n"))).toBe(true);
    expect(isWalletSecret(words.map((w, i) => `${i + 1}.${w}`).join(", "))).toBe(true);
  });

  it("is known by the form of a key", () => {
    expect(isWalletSecret(`K${"w".repeat(51)}`)).toBe(true);
    expect(isWalletSecret(`L${"w".repeat(51)}`)).toBe(true);
    expect(isWalletSecret(`5J${"w".repeat(49)}`)).toBe(true);
    expect(isWalletSecret(`xprv${"9".repeat(107)}`)).toBe(true);
  });

  it("is no address, id, link or sentence", () => {
    for (const s of [
      "0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca",
      "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
      "THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUq",
      "https://mempool.space/tx/0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca",
      TWELVE.split(" ").slice(1).join(" "),
      "money sent from Binance into wallet that thief then moved again today through several",
      "I sent the money to this address on Monday and they asked for more of it",
    ])
      expect(isWalletSecret(s), s).toBe(false);
  });
});
