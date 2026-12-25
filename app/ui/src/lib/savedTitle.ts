// The name a trace is saved under in a case until the person gives it another: what was paid, when,
// and where it went, in place of "Forward from c6ce0f37…830622:0", which nobody recognises.

import { formatUnitsShort } from "./format";
import { type Trace, severalStarts } from "./model";
import { nameInTitle } from "./names";
import { answerLead } from "./story";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function day(time: number): string {
  const d = new Date(time * 1000);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

/** "0.0502 BTC paid 10 Dec 2026, likely Shakepay": the end's name as sure as it is, a label said as one. */
export function savedTitle(t: Trace): string {
  const forward = t.direction === "forward";
  const times = t.starts.flatMap((s) => (s.time === null ? [] : [s.time]));
  const i = answerLead(t);
  const l = i === null ? undefined : t.leads[i];
  const name = l ? nameInTitle(l.title) : null;
  const end = !l || name === null ? "" : l.claim.kind === "attribution" ? `, ${forward ? "to" : "from"} an address labelled ${name}` : `, ${forward ? "" : "from "}likely ${name}`;
  const paid = `${formatUnitsShort(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol} ${forward ? "paid" : "traced back"}`;
  const many = severalStarts(t) ? ` in ${t.starts.length} payments` : "";
  return `${paid}${many}${times.length > 0 ? ` ${day(Math.min(...times))}` : ""}${end}`.slice(0, 200);
}
