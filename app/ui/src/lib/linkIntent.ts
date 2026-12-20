// Whether the trace link now in the address bar was asked for by the person in this window a
// moment ago (a click on a link to it, a button that goes there), or came from elsewhere: a
// link opened in a new window, a reload, the history, a pasted address. A trace starts unasked
// only for the first kind (`asksBeforeRetrace` in `lib/formFold.ts`): the second sends its
// lookups only once "Trace" is pressed.

/** How long after the click the link counts as just asked for. */
export const INTENT_MS = 10_000;

let last: { hash: string; at: number } | null = null;

/** Two spellings of one link (an escaped character) are the same link. */
function plain(hash: string): string {
  try {
    return decodeURIComponent(hash);
  } catch {
    return hash;
  }
}

/** The person asked for this link here, now. */
export function noteIntent(hash: string, now = Date.now()): void {
  last = { hash: plain(hash), at: now };
}

/** Whether `hash` was asked for in this window within the last moments. */
export function askedHere(hash: string, now = Date.now()): boolean {
  return last !== null && last.hash === plain(hash) && now - last.at >= 0 && now - last.at <= INTENT_MS;
}

/** Notes every plain click on a link of this page that leads to a place in this window. A link
 * opened in a new tab or window (a modifier key, the middle button, `target`) is not one: the
 * new window has no note of it and asks. */
export function watchLinks(doc: Document = document): () => void {
  const on = (e: MouseEvent) => {
    if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const a = e.target instanceof Element ? e.target.closest("a[href]") : null;
    if (!(a instanceof HTMLAnchorElement) || (a.target && a.target !== "_self")) return;
    const href = a.getAttribute("href") ?? "";
    if (href.startsWith("#")) noteIntent(href);
  };
  doc.addEventListener("click", on, true);
  return () => doc.removeEventListener("click", on, true);
}

/** For tests. */
export function forgetIntent(): void {
  last = null;
}
