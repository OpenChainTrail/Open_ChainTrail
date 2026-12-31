// What a verification of a trace's facts says (ADR-0015/0016), in the words the screen and
// the PDF report both use: never a pass while anything is wrong, unverified or not checked.

import type { Chain, CheckBand, CheckPlanView, CheckScope, CheckStep, Severity, Tally, TraceProgress, Verification } from "../api/types";
import { isEvm } from "./assets";
import { isDemo } from "./demo";
import { formatInt, formatUtc } from "./format";

/** `answer`: the check of the answer only (ADR-0093) found the facts behind the answer right, `payment` the payment
 * and the address paid; neither is ever `passed`, which says every fact the trace read was checked. `nothing`: a check that confirmed no fact
 * at all (no source answered, or the demo); it is never said as a partial check. */
export type VerdictKind = "passed" | "answer" | "payment" | "wrong" | "differs" | "unverified" | "incomplete" | "nothing";

export interface Verdict {
  kind: VerdictKind;
  title: string;
  text: string;
}

export function count(v: Verification, s: Severity): number {
  return v.findings.filter((f) => f.severity === s).length;
}

/** How many facts an independent source confirmed. */
export function confirmed(v: Verification): number {
  return [v.transactions, v.spends, v.addresses, v.histories].reduce((a, t) => a + (t ? t.proved + t.agreed : 0), 0);
}

/** How the verifier's gap for a check stopped by the person begins (`ct-verify`). */
export const STOPPED_GAP = "stopped by the user";

/** The verdict's words where the demo's check confirmed nothing: it never can. */
export const NOTHING_IN_DEMO =
  "This is the demo: it shows recorded examples and its check reaches no source, so it can confirm nothing here. Treat these facts as not checked. In the installed app the same button checks every fact against the chain.";

export function verdict(v: Verification, demo: boolean = isDemo()): Verdict {
  const wrong = count(v, "mismatch");
  const unverified = count(v, "unverified");
  const quick = !checksAll(v);
  const part = v.scope === "payment" ? "of the payment and the address paid" : "behind the answer";
  const only = v.scope === "payment" ? PAYMENT_ONLY : QUICK_ONLY;
  if (wrong > 0)
    return {
      kind: "wrong",
      title: `${formatInt(wrong)} fact${wrong === 1 ? "" : "s"} ${quick ? part : "the trace used"} ${wrong === 1 ? "is" : "are"} wrong`,
      text: "The data this trace was built on does not match the chain. Do not rely on this trace: run it again, and report the findings below if they persist.",
    };
  // ADR-0088 part B: the result the file shows is not the one its facts give.
  if (v.remade?.outcome === "differs")
    return {
      kind: "differs",
      title: "Its result is not the one its facts give",
      text: `Made again from the facts kept with it by this version of OpenChainTrail, the result differs (first in ${v.remade.at}). The result shown was changed after the trace was made, or made otherwise: do not rely on it. Run the trace again and verify the new one.`,
    };
  if (confirmed(v) === 0 && (unverified > 0 || v.gaps.length > 0))
    return {
      kind: "nothing",
      // The title says why in the demo: under the Story its sentence is a press away.
      title: `Not checked: no fact ${quick ? `${part} ` : ""}could be checked${demo ? " in the demo" : ""}`,
      // In the demo no check can confirm anything: "run it again" would be poor advice there.
      text: demo ? NOTHING_IN_DEMO : "No independent source confirmed any fact of this trace. Treat its facts as not checked, and run the check again.",
    };
  // A check the person stopped is said as stopped first: what it reached is right, the rest is
  // not checked. (The verifier states the stop as a gap, in these words.)
  if (wasStoppedCheck(v))
    return {
      kind: "incomplete",
      title: "The check was stopped before it finished",
      text: `Nothing it had checked by then was wrong${unverified > 0 ? `, and ${formatInt(unverified)} fact${unverified === 1 ? "" : "s"} could not be checked` : ""}. The rest was not checked (how far it got is listed below): run the check again for a full one.`,
    };
  if (unverified > 0)
    return {
      kind: "unverified",
      // What a reader needs first is that nothing was wrong; the few left open come second.
      title: `Nothing checked was wrong; ${formatInt(unverified)} fact${unverified === 1 ? "" : "s"} could not be checked`,
      text: `Every other fact was confirmed. ${unverified === 1 ? "This one" : "These"} could not be checked (a source could not answer, or the sources disagree): treat ${unverified === 1 ? "it" : "them"} as unconfirmed.${quick ? ` ${only}` : ""}`,
    };
  if (v.gaps.length > 0)
    return {
      kind: "incomplete",
      title: "No wrong fact found, but not everything could be checked",
      text: `Every fact that was checked is right. Some kinds of fact cannot be checked yet (listed below), so this is not a full verification.${quick ? ` ${only}` : ""}`,
    };
  // The payment alone: it says nothing about the way the money went.
  if (v.scope === "payment")
    return {
      kind: "payment",
      title: "The payment and the address paid: checked, none wrong",
      text: `They were checked live against independent sources, not the app's cache. ${PAYMENT_ONLY}`,
    };
  // The check of the answer only (ADR-0093): never said as the full check's pass.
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

/** Whether the person stopped this check before it finished (the verifier states it as a gap). */
export function wasStoppedCheck(v: Verification): boolean {
  return v.gaps.some((g) => g.startsWith(STOPPED_GAP));
}

/** Said beside an earlier check that a later, stopped one did not replace. */
export const STOPPED_AFTER = "A later check was started and stopped before it finished: nothing it had checked by then was wrong. The result shown is the earlier check's.";

/** The check to show and print when another ends. The later one, except that a check that was
 * stopped, or was of the answer's facts only, and found nothing wrong never takes the place of a
 * finished check of more: it says less than what is already known (the service keeps the same
 * one, `CheckTally::replaces` in `ct-service/src/evidence.rs`). */
export function laterCheck(now: Verification | null, v: Verification): Verification {
  if (!now || confirmed(now) === 0 || wasStoppedCheck(now)) return v;
  if (count(v, "mismatch") > 0 || v.remade?.outcome === "differs") return v;
  if (wasStoppedCheck(v)) {
    const notes = now.notes ?? [];
    return notes.includes(STOPPED_AFTER) ? now : { ...now, notes: [...notes, STOPPED_AFTER] };
  }
  return SCOPES.indexOf(v.scope ?? "all") < SCOPES.indexOf(now.scope ?? "all") ? now : v;
}

/** How much a check covers, the least first: one of less never takes the place of one of more. */
export const SCOPES: readonly CheckScope[] = ["payment", "answer", "all"];

/** Whether a check was of every fact the trace read (ADR-0093). */
export function checksAll(v: Pick<Verification, "scope">): boolean {
  return (v.scope ?? "all") === "all";
}

/** What a check of less than every fact is of, as a heading. */
export const CHECK_OF = { answer: "Facts behind the answer", payment: "The payment and the address paid" } as const;

/** What the check of the payment alone did not check. */
export const PAYMENT_ONLY =
  "Only the payment and the address paid were checked, not the way the money went from there. \"Verify facts\" checks every fact.";

/** What the check of the answer only checked (ADR-0093), said beside its verdict. */
export const QUICK_CHECKED =
  "The transactions of the routes the answer shows and the facts of the addresses on them were checked live against independent sources, not the app's cache.";

/** What it did not check: said with every such check, so it is never taken for the full one. */
export const QUICK_ONLY =
  "Only the facts behind the answer were checked, not the other facts the trace read (whole address histories among them). \"Verify facts\" checks every fact.";

/** Said beside a pass when the saved result was made again from its facts (ADR-0088 part B). */
export const REMADE_SAME =
  "Its result was also made again from these facts by this version of OpenChainTrail, and is the same.";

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
  // changed.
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
  // A check that confirmed nothing is not said as "checked" (the verdict beside it says "Not checked").
  if (verdict(v).kind === "nothing")
    return `Tried ${formatUtc(v.verified_at)}${v.sources.length ? ` against ${v.sources.join(", ")}` : ""}: no fact could be checked.`;
  return `Checked ${formatUtc(v.verified_at)} against ${v.sources.join(", ")} (read live, not the app's cache)${
    v.trace_tip !== null ? `; the trace's chain tip was block ${formatInt(v.trace_tip)}` : ""
  }.`;
}

/** What each word means, for the reader. */
export const VERIFICATION_GUIDE =
  "Proved: the chain's own data shows it (Bitcoin: the transaction hashes to its id, a Merkle proof places it in a block whose proof of work is valid, and both sources name that block). Confirmed: independent sources say the same and none disagrees. Wrong: the sources contradict the data the trace used. Not verified: no source could check it, or they disagree. Note: not a fault; either true when the trace ran and different now (for example, spent since), or checked another way (for example, two sources that count different things, which says nothing changed).";

/** What "Verify facts" is doing now, in a few words. */
export function checkingText(step: CheckStep | null | undefined): string | null {
  switch (step) {
    case "transactions":
      return "checking transactions";
    case "spends":
      return "checking where coins were spent";
    case "addresses":
      return "checking an address";
    case "balances":
      return "checking balances";
    case "histories":
      return "checking whole address histories";
    case "second_try":
      return "asking again what was not answered the first time";
    default:
      return null;
  }
}

/** Why a check takes as long as it does, by chain, and what can be done meanwhile: behind "Why
 * does it take this long?". No time of its own: the time is worked out for each trace. */
export function whyThisLong(chain: Chain): string {
  const work =
    chain === "bitcoin"
      ? "Each fact is proved from its block, and the address histories are read again page by page: a trace through busy addresses reads hundreds of pages."
      : "Each fact is asked of a second source, and each address history is read again page by page: a busy address has many pages.";
  return `${work} The free sources answer only a few requests a second. A source that does not answer is asked once more at the end. You can leave this page: the check goes on.`;
}

/** Seconds as a short count: "40 s", "3 min". */
function shortTime(s: number): string {
  return s < 60 ? `${Math.floor(s)} s` : `${formatInt(Math.floor(s / 60))} min`;
}

/** "Waiting for TronGrid to answer, 1 min": said in place of a time left while a source does
 * not answer, since nothing can say when it will. */
export function waitingText(p: TraceProgress): string | null {
  return p.waiting ? `waiting for ${p.waiting.source} to answer, ${shortTime(p.waiting.seconds)}` : null;
}

/** "8 facts to check" before the first is done, then "12 of 40 checked"; then what is being
 * checked now, or the source it waits for. */
export function verifyProgressText(p: TraceProgress): string {
  const total = p.txs_examined + p.pending;
  const count =
    p.txs_examined === 0
      ? `${formatInt(total)} fact${total === 1 ? "" : "s"} to check`
      : `${formatInt(p.txs_examined)} of ${formatInt(total)} checked`;
  const now = waitingText(p) ?? checkingText(p.checking);
  return now ? `${count}; ${now}` : count;
}

/** The time left, as an estimate in words. The service's own, from the work done and the work
 * left (ADR-0093); where it gives none, from the facts done in `elapsed` milliseconds. Nothing
 * while the check waits for a source, nor once nothing is left. */
export function verifyLeftText(p: TraceProgress, elapsed: number): string | null {
  if (p.waiting) return null;
  if (p.seconds_left !== undefined && p.seconds_left !== null)
    return p.pending === 0 && p.checking !== "second_try" ? null : `${aboutTime(p.seconds_left)} left`;
  if (p.txs_examined === 0 || p.pending === 0 || elapsed <= 0) return null;
  const s = (elapsed / p.txs_examined) * p.pending / 1000;
  return `${aboutTime(s)} left`;
}

/** How long a check takes, before it starts: "under a minute", "1 to 3 minutes", "20 to 50
 * minutes", "1 to 3 hours". From the work its facts need, a quick to a slow run (`verify_plan`);
 * rounded outwards, so the words never promise more than the numbers. */
export function bandText(b: CheckBand): string {
  if (b.high < 60) return "under a minute";
  const step = (x: number) => (x < 10 ? 1 : x < 30 ? 5 : 10);
  const down = (x: number) => Math.floor(x / step(x)) * step(x);
  const up = (x: number) => Math.ceil(x / step(x)) * step(x);
  const span = (lo: number, hi: number, unit: string) =>
    lo < 1 ? `up to ${formatInt(hi)} ${unit}${hi === 1 ? "" : "s"}` : lo === hi ? `about ${formatInt(lo)} ${unit}${lo === 1 ? "" : "s"}` : `${formatInt(lo)} to ${formatInt(hi)} ${unit}s`;
  if (b.high <= 90 * 60) return span(down(b.low / 60), up(b.high / 60), "minute");
  if (b.low < 60 * 60) return `${formatInt(down(b.low / 60))} minutes to ${formatInt(Math.ceil(b.high / 3600))} hours`;
  return span(Math.floor(b.low / 3600), Math.ceil(b.high / 3600), "hour");
}

/** A check of every fact that may take this long offers the check of the answer's facts first. */
const LONG_CHECK = 120;

/** Said before a Tron check of a few minutes: its time is the usual one, never a promise. One that
 * is said to take that long already needs no warning that it may ("10 to 50 minutes… up to half an
 * hour" contradicted itself). */
export const TRON_CAN_BE_LONG = "A busy Tron wallet can make it much longer, up to about an hour.";
const SAID_LONG = 15 * 60;

/** The check to run first where every fact takes long: of the payment alone where even the
 * answer's facts take minutes, else of the answer's facts; null: every fact at once. */
export function shortCheck(plan: CheckPlanView): { scope: "answer" | "payment"; time: CheckBand } | null {
  if (plan.payment) return { scope: "payment", time: plan.payment };
  return plan.answer ? { scope: "answer", time: plan.answer } : null;
}

/** What is said before a check starts: how long it takes, and whether to offer the check of
 * the facts behind the answer beside it (its own time). */
export function beforeCheck(plan: CheckPlanView, chain?: Chain): { all: string; answer: string | null; payment: string | null; keys: string | null } {
  return {
    // Without TronGrid's and Alchemy's free keys Tron's hosts answer about once a second, and no pacing of
    // ours changes that (measured 2026-12-22): the keys are what shortens a long check.
    keys: plan.with_keys ? `With the free TronGrid and Alchemy keys: ${bandText(plan.with_keys)}.` : null,
    // The time is worked out from the trace's facts; on Tron a busy wallet's history can take far
    // longer than that, and nobody should learn it only while waiting.
    all: `Checking every fact takes ${bandText(plan.all)}.${chain === "tron" && plan.all.high < SAID_LONG ? ` ${TRON_CAN_BE_LONG}` : ""}`,
    payment: plan.payment ? bandText(plan.payment) : null,
    answer: plan.answer && plan.all.high >= LONG_CHECK ? bandText(plan.answer) : null,
  };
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

/** The one sentence a screen reader hears when "Verify facts" ends: the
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

/** What the check of every fact said, where one has ended: a report that printed the quick check
 * was then saved before it. Null while only the answer's facts were checked, or none. */
export function sinceReport(v: Verification | null): "passed" | "other" | null {
  if (!v || !checksAll(v)) return null;
  return verdict(v).kind === "passed" ? "passed" : "other";
}
