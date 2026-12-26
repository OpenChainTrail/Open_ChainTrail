// The short help behind the "?" in the top bar (before: a first-time reader pressed "?" and
// got only keyboard shortcuts). Plain words, no numbers: the glossary and the Accuracy page
// have those. The sheet (`components/Shortcuts.tsx`) prints these above the shortcuts.

import type { Route } from "./route";

export interface HelpStep {
  title: string;
  text: string;
}

export const HELP_STEPS: HelpStep[] = [
  {
    title: "Paste what you have",
    text: "Paste a transaction id or an address into the search box at the top. OpenChainTrail reads Bitcoin, Ethereum (with Arbitrum, OP Mainnet and Base) and Tron. Ethereum needs a free key; the app asks for it when it is needed and shows how to get one.",
  },
  {
    title: "Choose your payment and press Follow (or Trace)",
    text: "OpenChainTrail follows the money step by step until it reaches a service a label names, such as an exchange, or a point where it cannot honestly say more. A long trace goes on while you look at other pages. Paid in several payments? Add them under the Trace button, or tick them on an address page, to trace them together.",
  },
  {
    title: "Read the Story first",
    text: "The Story tab says in plain words where the money went. Words such as “labelled”, “possibly”, “likely” and “share” tell you how sure OpenChainTrail is: a label is what a source says about an address, not proof of who owns it.",
  },
  {
    title: "Shape the picture",
    text: "Right-click a point (or hold it) to light its route, hide what follows it, mark it (a note, never a label) or follow the trace on; Shift and a drag choose several. On a large trace, Find and filter lists every place the money ended: tick some to draw their routes. Ctrl+Z (⌘Z) undoes a change. In depth, Fly and Ride take you in.",
  },
  {
    title: "Keep it and report it",
    text: "Export, above the trace, saves a report you can hand to an exchange or anyone else who needs it; Snip adds a picture of the view to it. Save to case keeps the trace with your notes. Only the exchange knows who owns an account there, and it usually answers only an official request.",
  },
];

export const HELP_LINKS: { route: Route; name: string; what: string }[] = [
  { route: { page: "glossary" }, name: "Glossary", what: "what a word means" },
  { route: { page: "accuracy" }, name: "Accuracy", what: "how often each rule was right when measured" },
  { route: { page: "settings" }, name: "Settings", what: "keys, and who sees your lookups" },
];
