import { describe, expect, it } from "vitest";
import { holdsWalletSecret, isWalletSecret, withoutSecret } from "./secretWords";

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

describe("a recovery phrase or key inside a longer text", () => {
  // The published test phrase and key, never anyone's own.
  const PHRASE = "legal winner thank year wave sausage worth useful legal winner thank yellow";
  const KEY = `L1${"w".repeat(50)}`;
  it("is found wherever it stands", () => {
    for (const s of [
      `They made me type ${PHRASE} on the site`,
      `Phrase: ${PHRASE}.`,
      `They asked:\n${PHRASE.replace(/ /g, "\n")}\nand I did`,
      `They asked: ${PHRASE.split(" ").map((w, i) => `${i + 1}) ${w}`).join("\n")}`,
      `it was "${PHRASE.replace(/ /g, "-")}"`,
      // "have", "into" and "they" are on the wallets' list.
      `have into they ${PHRASE.split(" ").slice(3).join(" ")}`,
      `I typed my key ${KEY} there`,
      `key=${KEY}.`,
    ])
      expect(holdsWalletSecret(s), s).toBe(true);
  });

  it("is taken out of a box with the words in front of it, and the addresses on other lines stay", () => {
    const id = "THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUE";
    expect(withoutSecret(`my recovery phrase is ${PHRASE}`)).toBe("");
    expect(withoutSecret(`key: ${KEY}`)).toBe("");
    expect(withoutSecret(`${id}\nmy phrase: ${PHRASE}\n${id}`)).toBe(`${id}\n${id}`);
    expect(withoutSecret(`${id}\nmy phrase:\n${PHRASE.replace(/ /g, "\n")}`)).toBe(id);
    // Uneven lines: the shorter one is no phrase by itself, but it is the rest of one.
    const words = [...PHRASE.split(" "), ...PHRASE.split(" ")];
    for (const cut of [4, 8, 12, 16, 20]) {
      const two = `${words.slice(0, cut).join(" ")}\n${words.slice(cut).join(" ")}`;
      expect(withoutSecret(two), String(cut)).toBe("");
      expect(withoutSecret(`${id}\n${two}\n\n${id}`), String(cut)).toBe(`${id}\n${id}`);
    }
    for (const s of ["", id, `${id}\n${id}`, "Payment to the trading site, second of three"]) expect(withoutSecret(s)).toBe(s);
  });

  it("is not seen in what people write about a loss", () => {
    for (const s of [
      "On 8 May 2021 a ransom of 75 bitcoin was paid from this address after our systems were locked. We were told the files would be unlocked once the payment arrived. We want to know where the money went.",
      "A woman I met online told me about a trading platform. I sent three payments, each larger than the last, and when I tried to withdraw they asked for a tax first.",
      "My phone number was moved to another card, then someone opened my exchange account and sent everything out within ten minutes. Support never answered.",
      "Investment site showed large profit every day. Paid deposit fee, then unlock fee, then tax. Website closed next week, phone number dead, no reply.",
      "Transaction 0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca to THQKidZhdjyaemxCM4XEGmuAyiTEAmpaUq",
    ])
      expect(holdsWalletSecret(s), s).toBe(false);
  });
});
