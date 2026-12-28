// A wallet's recovery phrase or private key typed or pasted where an address belongs. Whoever has
// it can take everything in the wallet, and a person who was just robbed is the one most likely to
// be told to type it somewhere. It is taken out of the box at once and nothing is asked with it.

/** How many words a recovery phrase has: 12 to 24, and one more that some wallets add. */
const FEWEST = 12;
const MOST = 25;

/** Common words, and endings, that are not on the wallets' English list of 2,048 words: no recovery phrase has them. */
const ORDINARY = new Set(
  "after against and anyone app are asked back bank been being binance bitcoin both btc but called came could crypto customer days did does dollars down each email eth euros even every five for four from gave get got had has having her here him his how its knew last let lost made many may messages might money months most new not our out paid said saw see seen sent she should site some stolen support take than the their them these those through told took usdt wallet was website week weeks well went were whether which while who whole why with without would wrote years yes your".split(" "),
);
const ENDING = /(?:ed|ing|ly)$/;
const LISTED = /^(?:amused|armed|feed|hundred|mixed|need|seed|shed|speed|tired|used|amazing|boring|bring|ceiling|daring|during|morning|nothing|pudding|ring|sibling|sing|spring|sting|swing|thing|wedding|wing|barely|early|easily|family|fly|jelly|lonely|multiply|only|rally|rely|silly|supply|truly|ugly)$/;

/** Whether a phrase can have this word (lower case). */
const phraseWord = (w: string) => /^[a-z]{3,8}$/.test(w) && !ORDINARY.has(w) && (!ENDING.test(w) || LISTED.test(w));

/** A Bitcoin key in the wallets' own form, and the root key of a whole wallet. */
const KEY = /^(?:[KL][1-9A-HJ-NP-Za-km-z]{51}|5[HJK][1-9A-HJ-NP-Za-km-z]{49}|[xyz]prv[1-9A-HJ-NP-Za-km-z]{100,110})$/;

/** Whether `text` is a recovery phrase or a private key as wallets print them. A key written as
 * 64 hex digits looks exactly like a transaction id and cannot be told from one. */
export function isWalletSecret(text: string): boolean {
  const s = text.trim();
  if (KEY.test(s)) return true;
  // The words, perhaps numbered or with commas, as a wallet shows them.
  const words = s.toLowerCase().split(/[\s,;]+/).filter((w) => !/^\d{1,2}[.):]?$/.test(w));
  const plain = words.map((w) => w.replace(/^\d{1,2}[.):]/, ""));
  return plain.length >= FEWEST && plain.length <= MOST && plain.every(phraseWord);
}

/** Whether a longer text has one in it: a key as one word, or as many words in a row as the shortest phrase has,
 * however they are set out (one a line, numbered, after a sentence). A sentence that only looks like one is taken for it. */
export function holdsWalletSecret(text: string): boolean {
  if (text.split(/[^0-9A-Za-z]+/).some((w) => KEY.test(w))) return true;
  let run = 0;
  for (const w of text.toLowerCase().split(/[^\p{L}\p{N}'’]+/u)) {
    if (w === "" || /^\d{1,2}$/.test(w)) continue;
    run = phraseWord(w) ? run + 1 : 0;
    if (run >= FEWEST) return true;
  }
  return false;
}

/** What is left of a box's text once a phrase or key is taken out: whole lines go, words in front of the phrase
 * with them, and the addresses on the other lines stay. The text itself where there is none. */
export function withoutSecret(text: string): string {
  if (!holdsWalletSecret(text)) return text;
  const kept = text.split("\n").filter((line) => !holdsWalletSecret(line));
  // A phrase set out over several lines: only lines with an address or an id stay.
  return (holdsWalletSecret(kept.join("\n")) ? kept.filter((line) => /[0-9A-Za-z]{26,}/.test(line)) : kept).join("\n");
}

export const SECRET_TITLE = "That looks like a wallet's recovery phrase or private key";
export const SECRET_TEXT =
  "It was taken out of the box and sent nowhere. Never type it anywhere, here included: whoever has it can take everything in the wallet. OpenChainTrail needs only an address or a transaction id. If you have given it to anyone, or typed it on a website, move what is left to a new wallet now.";
