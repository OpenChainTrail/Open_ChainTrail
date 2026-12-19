// The short help behind the "?" in the top bar (review 4: a first-time reader pressed "?" and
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
    text: "Paste a transaction id or an address into the search box at the top. ChainTrail reads Bitcoin, Ethereum (with Arbitrum, OP Mainnet and Base) and Tron. Ethereum needs a free key; the app asks for it when it is needed and shows how to get one.",
  },
  {
    title: "Choose the payment and press Trace",
    text: "ChainTrail follows the money step by step until it reaches a service a label names, such as an exchange, or a point where it cannot honestly say more. A long trace goes on while you look at other pages.",
  },
  {
    title: "Read the Story first",
    text: "The Story tab says in plain words where the money went. Words such as “labelled”, “possibly”, “likely” and “share” tell you how sure ChainTrail is: a label is what a source says about an address, not proof of who owns it.",
  },
  {
    title: "Shape the picture",
    text: "On the graph, flat or in depth, right-click a point (or hold it on a touch screen) to light its route, hide what follows it, mark it in a colour of your own (your note, never a label), or follow the trace on from where it stopped. Ctrl+Z (⌘Z on a Mac) undoes a change.",
  },
  {
    title: "Keep it and report it",
    text: "Export, above the trace, saves a report you can hand to the police or to an exchange; Snip adds a picture of the view to it. Save to case keeps the trace with your notes. Only the exchange knows who owns an account there, and it usually tells only the police.",
  },
];

export const HELP_LINKS: { route: Route; name: string; what: string }[] = [
  { route: { page: "glossary" }, name: "Glossary", what: "what a word means" },
  { route: { page: "accuracy" }, name: "Accuracy", what: "how often each rule was right when measured" },
  { route: { page: "settings" }, name: "Settings", what: "keys, and who sees your lookups" },
];
