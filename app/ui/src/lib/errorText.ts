// The most of an error message a page prints. The service already cuts a parser's own words
// (`short_reason` in ct-service's error.rs: they hold the value it could not read, whole), so
// this is the page's own guard: a message of 20 MiB once froze the page for minutes. The
// limit is far above the longest message the app writes, so no message of its own is cut.

export const MESSAGE_MAX = 1_000;
/** What is kept of a cut message's end (where a parser names the line and column). */
const TAIL = 120;

/** `message` as printed: whole up to `MESSAGE_MAX`, else its start and its end. */
export function shortMessage(message: string): string {
  if (message.length <= MESSAGE_MAX) return message;
  let start = message.slice(0, MESSAGE_MAX - TAIL - 3);
  let end = message.slice(-TAIL);
  // Never half a character at a cut.
  if (/[\uD800-\uDBFF]$/.test(start)) start = start.slice(0, -1);
  if (/^[\uDC00-\uDFFF]/.test(end)) end = end.slice(1);
  return `${start} … ${end}`;
}

/** A message in two: the sentence to read, and the technical part the service puts last in "(Detail: …)". */
export function messageParts(message: string): { said: string; detail: string | null } {
  const at = message.indexOf(" (Detail: ");
  if (at < 0) return { said: message, detail: null };
  return { said: message.slice(0, at), detail: message.slice(at + " (Detail: ".length).replace(/\.?\)\.?$/, "") };
}
