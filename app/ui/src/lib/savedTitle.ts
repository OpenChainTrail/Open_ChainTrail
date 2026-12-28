// The name a trace is saved under in a case until the person gives it another: what was paid, when,
// and where it went, in place of "Forward from c6ce0f37…830622:0", which nobody recognises.

import { formatShare, formatUnitsShort } from "./format";
import { type MLead, type Trace, severalStarts } from "./model";
import { listedFirst } from "./labelNotes";
import { labelName, nameInTitle } from "./names";
import { storyAnswer } from "./story";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function day(time: number): string {
  const d = new Date(time * 1000);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

/** The name an end has, as sure as it is: a label said as one, an inference as likely. Null at an end that
 * has no name: a busy wallet, a place the trace stopped. */
function namedEnd(l: MLead): { name: string; said: string } | null {
  if (l.stopLabel) {
    const name = labelName(l.stopLabel.entity);
    return { name, said: `an address labelled ${name}${l.stopLabel.claim.kind !== "fact" && l.stopLabel.claim.confidence === "low" ? " (Low)" : ""}` };
  }
  if (l.kind.kind !== "endpoint") return null;
  const name = nameInTitle(l.title);
  return name === null ? null : { name, said: l.claim.kind === "attribution" ? `an address labelled ${name}` : `likely ${name}` };
}

/** Where the money went, with how much of it: "99.95% reached likely ProBit", "all came from an address
 * labelled Coinbase". The payment itself went to another address, and other parts elsewhere. */
function whereTo(t: Trace): string {
  const forward = t.direction === "forward";
  const { outcomes, way } = storyAnswer(t);
  const lead = t.leads[outcomes[0]?.leads[0] ?? -1];
  const end = lead ? namedEnd(lead) : null;
  // Every end of that name counts, as in the Story's answer: said as likely where one of them is.
  const same = way || !end ? [] : outcomes[0]!.leads.map((i) => t.leads[i]!).filter((l) => namedEnd(l)?.name === end.name);
  const name = way ? `an address labelled ${labelName(way.entity)}` : end && (same.every((l) => namedEnd(l)!.said === end.said) ? end.said : `likely ${end.name}`);
  if (name === null) return "";
  const equiv = way ? way.equiv : same.reduce((s, l) => s + l.equiv, 0n);
  const bound = t.chain !== "bitcoin" && t.rule === "poison" ? "up to " : "";
  return `, ${bound}${equiv >= t.shareBase ? "all" : formatShare(equiv, t.shareBase)} ${forward ? "reached" : "came from"} ${name}`;
}

/** "0.0502 BTC paid 10 Dec 2026, all reached likely Shakepay". */
export function savedTitle(t: Trace): string {
  const forward = t.direction === "forward";
  const times = t.starts.flatMap((s) => (s.time === null ? [] : [s.time]));
  const paid = `${formatUnitsShort(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol} ${forward ? "paid" : "traced back"}`;
  const many = severalStarts(t) ? ` in ${t.starts.length} payments` : "";
  return `${listedFirst(t)}${paid}${many}${times.length > 0 ? ` ${day(Math.min(...times))}` : ""}${whereTo(t)}`.slice(0, 200);
}
