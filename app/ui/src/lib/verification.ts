// What a verification of a trace's facts says (ADR-0015/0016), in the words the screen and
// the PDF report both use: never a pass while anything is wrong, unverified or not checked.

import type { Chain, CheckStep, Severity, Tally, TraceProgress, Verification } from "../api/types";
import { isEvm } from "./assets";
import { formatInt, formatUtc } from "./format";

/** `answer`: the quick check (ADR-0093) found the facts behind the answer right; it is never
 * `passed`, which says every fact the trace read was checked. */
export type VerdictKind = "passed" | "answer" | "wrong" | "differs" | "unverified" | "incomplete";

export interface Verdict {
  kind: VerdictKind;
  title: string;
  text: string;
}

export function count(v: Verification, s: Severity): number {
  return v.findings.filter((f) => f.severity === s).length;
}

export function verdict(v: Verification): Verdict {
  const wrong = count(v, "mismatch");
  const unverified = count(v, "unverified");
  const quick = v.scope === "answer";
  if (wrong > 0)
    return {
      kind: "wrong",
      title: `${formatInt(wrong)} fact${wrong === 1 ? "" : "s"} ${quick ? "behind the answer" : "the trace used"} ${wrong === 1 ? "is" : "are"} wrong`,
      text: "The data this trace was built on does not match the chain. Do not rely on this trace: run it again, and report the findings below if they persist.",
    };
  // ADR-0088 part B: the result the file shows is not the one its facts give.
  if (v.remade?.outcome === "differs")
    return {
      kind: "differs",
      title: "Its result is not the one its facts give",
      text: `Made again from the facts kept with it by this version of ChainTrail, the result differs (first in ${v.remade.at}). The result shown was changed after the trace was made, or made otherwise: do not rely on it. Run the trace again and verify the new one.`,
    };
  if (unverified > 0)
    return {
      kind: "unverified",
      // What a reader needs first is that nothing was wrong; the few left open come second.
      title: `Nothing checked was wrong; ${formatInt(unverified)} fact${unverified === 1 ? "" : "s"} could not be checked`,
      text: `Every other fact was confirmed. ${unverified === 1 ? "This one" : "These"} could not be checked (a source could not answer, or the sources disagree): treat ${unverified === 1 ? "it" : "them"} as unconfirmed.${quick ? ` ${QUICK_ONLY}` : ""}`,
    };
  if (v.gaps.length > 0)
    return {
      kind: "incomplete",
      title: "No wrong fact found, but not everything could be checked",
      text: `Every fact that was checked is right. Some kinds of fact cannot be checked yet (listed below), so this is not a full verification.${quick ? ` ${QUICK_ONLY}` : ""}`,
    };
  // The quick check (ADR-0093): never said as the full check's pass.
  if (quick)
    return {
      kind: "answer",
      title: "The facts behind the answer: checked, none wrong",
      text: `${QUICK_CHECKED} ${QUICK_ONLY}`,
    };
  return {
    kind: "passed",
    title: "Every fact this trace read was checked: none is wrong",
    text: `Checked live against independent sources, not the app's cache.${
      v.remade?.outcome === "same" ? ` ${REMADE_SAME}` : ""
    }${arrivedAfter(v) ? ` ${ARRIVED_AFTER}` : ""}`,
  };
}

/** What the quick check checked (ADR-0093), said beside its verdict. */
export const QUICK_CHECKED =
  "A quick check: the transactions of the routes the answer shows and the facts of the addresses on them were checked live against independent sources, not the app's cache.";

/** What the quick check did not check: said with every quick check, so it is never taken for
 * the full one. */
export const QUICK_ONLY =
  "Only the facts behind the answer were checked: not the whole address histories its shares were worked out from, nor the other facts the trace read. \"Verify facts\" checks every fact.";

/** Said beside a pass when the saved result was made again from its facts (ADR-0088 part B). */
export const REMADE_SAME =
  "Its result was also made again from these facts by this version of ChainTrail, and is the same.";

/** Why a saved result was not made again from its facts, in a sentence; null where it was, or
 * where it was not tried (a trace of this app run). */
export function notRemadeText(v: Verification): string | null {
  return v.remade?.outcome === "not_remade"
    ? `Its result was not made again from these facts: ${v.remade.why}. The result shown is the saved one.`
    : null;
}

/** Said beside a pass when a movement arrived after the trace read an address (ADR-0088): the
 * chain moved on while or since the trace ran; that is not a wrong fact. */
export const ARRIVED_AFTER =
  "Some movements arrived after the trace read their address (listed below as notes): they are not in this trace's answer and do not make it wrong. A new trace would include them.";

/** Whether a note says a movement came after the trace read it (the verifier's own words). */
export function arrivedAfter(v: Verification): boolean {
  return v.findings.some(
    (f) => f.severity === "note" && /arrived after the trace read|after the trace began/.test(f.detail),
  );
}

export const SEVERITY_NAMES: Record<Severity, string> = {
  mismatch: "Wrong",
  unverified: "Not verified",
  // Not "Changed since": a note is also a fact two sources count differently, which never
  // changed (review 5, investigator finding 7).
  note: "Note",
};

/** "27 checked: 27 proved" style summary of one kind of fact. */
function tallyText(t: Tally): string {
  const parts = [
    t.proved > 0 ? `${formatInt(t.proved)} proved from the chain's own data` : "",
    t.agreed > 0 ? `${formatInt(t.agreed)} confirmed by independent sources` : "",
    t.mismatched > 0 ? `${formatInt(t.mismatched)} wrong` : "",
    t.unverified > 0 ? `${formatInt(t.unverified)} not verified` : "",
  ].filter(Boolean);
  return `${formatInt(t.checked)} checked${parts.length ? `: ${parts.join(", ")}` : ""}`;
}

/** The kinds of fact checked, with their tallies (kinds not in this trace left out). */
export function tallies(v: Verification): { label: string; text: string }[] {
  return [
    { label: "Transactions", t: v.transactions },
    { label: "Spends (where outputs went)", t: v.spends },
    { label: "Addresses (activity, contract or not)", t: v.addresses },
    { label: "Address histories (none missing)", t: v.histories ?? { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 } },
  ]
    .filter((x) => x.t.checked > 0)
    .map((x) => ({ label: x.label, text: tallyText(x.t) }));
}

/** The keys Settings takes that a verification's gaps say would check more, in the order the screen offers
 * them: Infura, Ethereum's and the rollups' second source (ADR-0023, ADR-0026), then Alchemy, which checks
 * traces read before ADR-0023. Only the gaps' own words count: nothing is offered that no gap asks for. */
export function keysAskedFor(v: Verification): ("Infura" | "Alchemy")[] {
  if (!isEvm(v.chain)) return [];
  return (["Infura", "Alchemy"] as const).filter((k) => v.gaps.some((g) => g.includes(`${k} key`)));
}

export function whenAndWhere(v: Verification): string {
  return `Checked ${formatUtc(v.verified_at)} against ${v.sources.join(", ")} (read live, not the app's cache)${
    v.trace_tip !== null ? `; the trace's chain tip was block ${formatInt(v.trace_tip)}` : ""
  }.`;
}

/** What each word means, for the reader. */
export const VERIFICATION_GUIDE =
  "Proved: the chain's own data shows it (Bitcoin: the transaction hashes to its id, a Merkle proof places it in a block whose proof of work is valid, and both sources name that block). Confirmed: independent sources say the same and none disagrees. Wrong: the sources contradict the data the trace used. Not verified: no source could check it, or they disagree. Note: not a fault; either true when the trace ran and different now (for example, spent since), or checked another way (for example, two sources that count different things, which says nothing changed).";

/** What "Verify facts" is doing now, in words: the count of facts and the kind being checked
 * (one busy address's activity count can take minutes, so the page says so while it waits). */
export function checkingText(step: CheckStep | null | undefined): string | null {
  switch (step) {
    case "transactions":
      return "checking transactions";
    case "spends":
      return "checking where coins were spent";
    case "addresses":
      return "checking an address: counting a busy address's activity can take a few minutes";
    case "balances":
      return "checking balances";
    case "histories":
      return "checking whole address histories";
    default:
      return null;
  }
}

/** How long a check takes, said while it runs: by chain, since Bitcoin facts are proved from
 * blocks and headers while Ethereum and Tron facts are asked of a second source one by one
 * (review 5: the account chains' hint stood on a Bitcoin trace that took 85 seconds). */
export function verifyPace(chain: Chain): string {
  return chain === "bitcoin"
    ? "a Bitcoin check often takes a minute or two, since each fact is proved from its block and the block headers; you can leave this page"
    : chain === "tron"
      ? "each address history is read once for all the transactions it holds; the busiest addresses are checked last and are slow, so a Tron check through busy wallets can take half an hour; you can leave this page, and a report can be saved unchecked meanwhile"
      : "each address history is read once for all the transactions it holds; a busy address's activity count can take a minute or more; you can leave this page";
}

/** "8 facts to check" before the first is done, then "12 of 40 checked", then what is being
 * checked now. */
export function verifyProgressText(p: TraceProgress): string {
  const total = p.txs_examined + p.pending;
  const count =
    p.txs_examined === 0
      ? `${formatInt(total)} fact${total === 1 ? "" : "s"} to check`
      : `${formatInt(p.txs_examined)} of ${formatInt(total)} checked`;
  const now = checkingText(p.checking);
  return now ? `${count}; ${now}` : count;
}

/** The time left, from this check's own pace so far (review 5, m2: "Verify facts gives no idea
 * of duration"): the time the facts done took, for each fact left. Nothing before the first
 * fact is done, nor once none is left; it is an estimate, and says so. `elapsed` is the
 * milliseconds from the check's start to the report `p`. */
export function verifyLeftText(p: TraceProgress, elapsed: number): string | null {
  // The service's own reckoning, from the work done and the work left (ADR-0093): a busy
  // address's count weighs as the requests it takes, not as one fact.
  if (p.seconds_left !== undefined && p.seconds_left !== null)
    return p.pending === 0 ? null : `${aboutTime(p.seconds_left)} left at the recent pace`;
  if (p.txs_examined === 0 || p.pending === 0 || elapsed <= 0) return null;
  const s = (elapsed / p.txs_examined) * p.pending / 1000;
  return `${aboutTime(s)} left at the pace so far`;
}

/** Seconds as a rough time in words: "a few seconds", "about 40 seconds", "about 2 minutes". */
function aboutTime(s: number): string {
  if (s < 15) return "a few seconds";
  if (s < 55) return `about ${Math.round(s / 10) * 10} seconds`;
  if (s < 90) return "about a minute";
  if (s < 5 * 60) return `about ${Math.round(s / 60)} minutes`;
  // Past a few minutes the pace of a check swings (its last facts are its slowest), and a clock
  // that jumps from 12 minutes to 3 hours tells nobody anything: a band holds still.
  if (s < 15 * 60) return "5 to 15 minutes";
  if (s < 45 * 60) return "15 to 45 minutes";
  return "more than 45 minutes";
}

/** The one sentence a screen reader hears when "Verify facts" ends (audit A11Y-7): the
 * verdict's title, and for wrong facts its warning; the panel itself is read on request. */
export function verifySpoken(v: Verification): string {
  const d = verdict(v);
  return `Verify facts finished: ${d.title}.${d.kind === "wrong" || d.kind === "differs" ? " Do not rely on this trace." : ""}`;
}

/** Findings of one severity that say the same thing about different transactions or addresses. */
export interface FindingGroup {
  severity: Severity;
  /** What they say, without the ids and amounts that differ from one to the next. */
  reason: string;
  count: number;
}

/** A finding's words without what differs from one to the next: what stands in brackets, ids
 * (hashes, addresses, shortened or whole) and numbers. */
function reasonOf(detail: string): string {
  return detail
    .replace(/\s*\([^()]*\)/g, "")
    .replace(/\b(?:0x[0-9a-fA-F]{6,}|[0-9a-fA-F]{16,}|T[1-9A-HJ-NP-Za-km-z]{7,}|(?:bc1|[13])[0-9A-Za-z]{7,})…?/g, "…")
    .replace(/\b\d[\d,.]*\b/g, "…")
    .replace(/(?:…\s*)+/g, "… ")
    .replace(/\s+([;:,.])/g, "$1")
    .trim();
}

/** The findings that are not wrong facts, by what they say: a check that could not verify 24
 * facts for one reason says the reason once, with the count (the list of each stays under it).
 * Largest group first. Wrong facts are never grouped: each is shown by itself. */
export function findingGroups(v: Verification): FindingGroup[] {
  const groups = new Map<string, FindingGroup>();
  for (const f of v.findings) {
    if (f.severity === "mismatch") continue;
    const reason = reasonOf(f.detail);
    const key = `${f.severity} ${reason}`;
    const g = groups.get(key);
    if (g) g.count += 1;
    else groups.set(key, { severity: f.severity, reason, count: 1 });
  }
  return [...groups.values()].sort((a, b) => b.count - a.count);
}
