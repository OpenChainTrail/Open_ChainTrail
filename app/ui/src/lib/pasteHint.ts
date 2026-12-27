// What is wrong with a pasted id, where it can be told from the text alone: nothing is asked for it.

/** The hex digits of a transaction id, and of an Ethereum address after its 0x. */
const ID = 64;
const ADDRESS = 40;

const missing = (has: number, wants: number) =>
  has < wants ? `${wants - has === 1 ? "one is" : `${wants - has} are`} missing` : `${has - wants === 1 ? "one is" : `${has - wants} are`} too many`;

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
  if (body.length === ID && /^[0-9a-z]+$/i.test(body)) {
    const odd = [...new Set(body.replace(/[0-9a-f]/gi, ""))];
    if (odd.length <= 3) return `A transaction id has only the digits 0–9 and the letters a–f, and this also has ${odd.map((c) => `“${c}”`).join(" and ")}. Copy it instead of typing it.`;
  }
  return null;
}
