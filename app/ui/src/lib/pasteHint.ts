// What is wrong with a pasted id, where it can be told from the text alone: nothing is asked for it.

/** The hex digits of a transaction id, and of an Ethereum address after its 0x. */
const ID = 64;
const ADDRESS = 40;

const missing = (has: number, wants: number) =>
  has < wants ? `${wants - has === 1 ? "one is" : `${wants - has} are`} missing` : `${has - wants === 1 ? "one is" : `${has - wants} are`} too many`;

/** How far from an address's own length a paste still reads as one cut short or run on. */
const NEAR = 4;

/** What address a paste starts like, and how long that is, where its length is near it: Tron's, and Bitcoin's that
 * start with bc1 (the older ones have no one length). */
function addressLength(s: string): { what: string; wants: number } | null {
  const near = (wants: number) => Math.abs(s.length - wants) <= NEAR;
  if (/^T[1-9A-HJ-NP-Za-km-z]+$/.test(s) && near(34)) return { what: "a Tron address", wants: 34 };
  if (!/^bc1[qp][02-9ac-hj-np-z]+$/i.test(s)) return null;
  const wants = /^bc1p/i.test(s) ? 62 : near(42) ? 42 : 62;
  return near(wants) ? { what: "a Bitcoin address that starts like this", wants } : null;
}

/** One sentence or two that say what is wrong with it, or null where the text does not tell. */
export function pasteHint(input: string): string | null {
  const s = input.trim();
  if (/^[0-9A-Za-z]{2,}(?:…|\.{2,})[0-9A-Za-z]*$/.test(s))
    return "This is the shortened form: the middle is left out. Copy the whole of it, with the copy button beside it in your wallet or your exchange's history.";
  const prefixed = /^0x/i.test(s);
  const body = prefixed ? s.slice(2) : s;
  if (/^[0-9a-f]+$/i.test(body)) {
    const n = body.length;
    const after = prefixed ? " after 0x" : "";
    if (prefixed && n !== ADDRESS && n >= ADDRESS - 8 && n <= ADDRESS + 8)
      return `This has ${n} characters${after}; an address there has ${ADDRESS}: ${missing(n, ADDRESS)}. Copy it again, all of it.`;
    if (n !== ID && n !== ADDRESS && n >= ID - 15 && n <= ID + 15) return `This has ${n} characters${after}; a transaction id has ${ID}: ${missing(n, ID)}. Copy it again, all of it.`;
    return null;
  }
  const address = addressLength(s);
  if (address && s.length !== address.wants)
    return `This has ${s.length} characters; ${address.what} has ${address.wants}: ${missing(s.length, address.wants)}. Copy it again, all of it.`;
  if (body.length === ID && /^[0-9a-z]+$/i.test(body)) {
    const odd = [...new Set(body.replace(/[0-9a-f]/gi, ""))];
    if (odd.length <= 3) return `A transaction id has only the digits 0–9 and the letters a–f, and this also has ${odd.map((c) => `“${c}”`).join(" and ")}. Copy it instead of typing it.`;
  }
  return null;
}
