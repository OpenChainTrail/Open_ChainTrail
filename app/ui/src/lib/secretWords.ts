// A wallet's recovery phrase or private key typed or pasted where an address belongs. Whoever has
// it can take everything in the wallet, and a person who was just robbed is the one most likely to
// be told to type it somewhere. It is taken out of the box at once and nothing is asked with it.

/** How many words a recovery phrase has: 12 to 24, and one more that some wallets add. */
const FEWEST = 12;
const MOST = 25;

/** Words a sentence of this length has and no recovery phrase does (none is on the wallets' list). */
const SENTENCE = /^(?:the|and|from|into|was|were|for|with|his|her|has|had|have|are|been|but|not|they|their|our|which|sent|paid|said)$/;

/** Whether `text` is a recovery phrase or a private key as wallets print them. A key written as
 * 64 hex digits looks exactly like a transaction id and cannot be told from one. */
export function isWalletSecret(text: string): boolean {
  const s = text.trim();
  // A Bitcoin key in the wallets' own form, and the root key of a whole wallet.
  if (/^(?:[KL][1-9A-HJ-NP-Za-km-z]{51}|5[HJK][1-9A-HJ-NP-Za-km-z]{49}|[xyz]prv[1-9A-HJ-NP-Za-km-z]{100,110})$/.test(s)) return true;
  // The words, perhaps numbered or with commas, as a wallet shows them.
  const words = s.toLowerCase().split(/[\s,;]+/).filter((w) => !/^\d{1,2}[.):]?$/.test(w));
  const plain = words.map((w) => w.replace(/^\d{1,2}[.):]/, ""));
  return plain.length >= FEWEST && plain.length <= MOST && plain.every((w) => /^[a-z]{3,8}$/.test(w) && !SENTENCE.test(w));
}

export const SECRET_TITLE = "That looks like a wallet's recovery phrase or private key";
export const SECRET_TEXT =
  "It was taken out of the box and sent nowhere. Never type it anywhere, here included: whoever has it can take everything in the wallet. OpenChainTrail needs only an address or a transaction id. If you have given it to anyone, or typed it on a website, move what is left to a new wallet now.";
