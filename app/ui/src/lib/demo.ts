// Whether ChainTrail shows its recorded demo data (`?mock=1`), and how a file made there says so:
// a report of recorded example data must never be taken for a trace made on the live chain.

/** The page is the demo: every answer is a recorded fixture. */
export const isDemo = (): boolean => typeof window !== "undefined" && new URLSearchParams(window.location.search).has("mock");

/** Whether a form that posts in public may be opened from here. Not from the demo, whose addresses are
 * recorded or made up: it names the form and has no link to it (ADR-0129). `&suggest=1` shows the link in the
 * demo as the app does, for the browser checks. */
export const opensPublicForm = (): boolean => !isDemo() || new URLSearchParams(window.location.search).has("suggest");

/** In front of a demo report's title, so on its cover, on every page and in its file's title. */
export const DEMO_TITLE = "DEMO, not a real trace: ";

/** First in a text copied in the demo, and in a picture saved there. */
export const DEMO_COPY = "DEMO, not a real trace: made in OpenChainTrail's demo from recorded example data. Do not send it.";

/** A text the person copies to send: one made in the demo says so first. */
export const copyable = (text: string, demo = isDemo()): string => (demo ? `${DEMO_COPY}\n\n${text}` : text);

/** Said right under a demo report's cover. */
export const DEMO_TEXT =
  "This report was made in OpenChainTrail's demo, from recorded example data: nothing in it was looked up or checked. Do not hand it over: trace the payment in OpenChainTrail itself.";
