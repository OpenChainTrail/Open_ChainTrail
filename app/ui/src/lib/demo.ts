// Whether ChainTrail shows its recorded demo data (`?mock=1`), and how a file made there says so:
// a report of recorded example data must never be taken for a trace made on the live chain.

/** The page is the demo: every answer is a recorded fixture. */
export const isDemo = (): boolean => typeof window !== "undefined" && new URLSearchParams(window.location.search).has("mock");

/** In front of a demo report's title, so on its cover, on every page and in its file's title. */
export const DEMO_TITLE = "DEMO, not a real trace: ";

/** Said right under a demo report's cover. */
export const DEMO_TEXT =
  "This report was made in ChainTrail's demo, from recorded example data. Nothing in it was looked up or checked when it was made. Do not hand it over: trace the payment in ChainTrail itself and make the report there.";
