// The details the person making a report gives for its first page (ADR-0068): a
// name, a case reference, their own address the funds left from, and what happened.
// For a trace saved in a case the name and the reference are the case's (`CaseFile.about`), the
// address and the account of what happened the trace's own (`CaseTraceEntry.about`): they are
// about one payment, and another trace's report never prints them. Outside a case they are only in
// this window's memory until ChainTrail closes; never sent anywhere. Every report prints them as the
// person's own words, which ChainTrail did not check.

import type { CaseAbout, CaseFile, Chain, TraceAbout } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { formatInt, looksLikeAccountAddress, looksLikeAddress } from "./format";
import type { Trace } from "./model";
import type { Block } from "./report";

export const EMPTY_ABOUT: CaseAbout = { name: "", reference: "", own_address: "", what_happened: "" };

/** Longest one-line field and longest account, as the case file takes them (`cases.rs`). */
export const ABOUT_LINE_MAX = 300;
export const ABOUT_TEXT_MAX = 5_000;

export function aboutEmpty(a: CaseAbout | null | undefined): boolean {
  return !a || ![a.name, a.reference, a.own_address, a.what_happened].some((x) => x.trim());
}

/** The same details, each without spaces at its ends. */
export function aboutTrimmed(a: CaseAbout): CaseAbout {
  return { name: a.name.trim(), reference: a.reference.trim(), own_address: a.own_address.trim(), what_happened: a.what_happened.trim() };
}

export function sameAbout(a: CaseAbout | null | undefined, b: CaseAbout | null | undefined): boolean {
  const x = aboutTrimmed(a ?? EMPTY_ABOUT);
  const y = aboutTrimmed(b ?? EMPTY_ABOUT);
  return x.name === y.name && x.reference === y.reference && x.own_address === y.own_address && x.what_happened === y.what_happened;
}

/** The fields' names, on the form and in the reports. */
export const ABOUT_FIELDS: { key: keyof CaseAbout; label: string; hint: string }[] = [
  { key: "name", label: "Victim or complainant", hint: "The name of the person this report is for, for example your own" },
  { key: "reference", label: "Reference", hint: "A report number or another case reference" },
  { key: "own_address", label: "Own address (paid from)", hint: "The victim's own wallet address the funds were sent from" },
  { key: "what_happened", label: "What happened", hint: "A few sentences: what was sent, when, what it was worth in your money, and to whom it was meant to go" },
];

/** Said under the details in every report. */
/** The heading of the details on a report's first page (kept on the Excel report sheet too). */
export const ABOUT_HEADING = "About this report";

export const ABOUT_GUIDE =
  "Given by the person who made this report, in their own words. OpenChainTrail did not check any of it; the trace below does not rest on it.";

type AboutFile = Pick<CaseFile, "about"> & { traces: Pick<CaseFile["traces"][number], "id" | "about">[] };

/** What the reports of a saved trace print: the case's name and reference, the trace's own
 * address and account. Details a case held for all its traces (typed before each had its own) are
 * printed by no single trace's report. */
export function savedAbout(file: AboutFile, trace: string): CaseAbout {
  const own = file.traces.find((t) => t.id === trace)?.about;
  return { name: file.about?.name ?? "", reference: file.about?.reference ?? "", own_address: own?.own_address ?? "", what_happened: own?.what_happened ?? "" };
}

/** What the form for them opens with: the same, and in a case of one trace what the case itself
 * holds (it can only be about that trace); the person keeps or changes it. */
export function savedAboutStart(file: AboutFile, trace: string): CaseAbout {
  const held = savedAbout(file, trace);
  // A case that says neither: the name and reference last given in this window, to keep or change.
  const a = held.name || held.reference ? held : { ...held, ...person };
  if (a.own_address || a.what_happened || file.traces.length !== 1) return a;
  return { ...a, own_address: file.about?.own_address ?? "", what_happened: file.about?.what_happened ?? "" };
}

/** Whether the details say anything about the payment itself. */
export function aboutPayment(a: CaseAbout | null | undefined): boolean {
  return !!a && !!(a.own_address.trim() || a.what_happened.trim());
}

/** A warning beside "Own address" that is not an address of the trace's chain; null when it reads
 * as one. By its shape alone. */
export function ownAddressNote(address: string, chain: Chain): string | null {
  const a = address.trim();
  if (!a) return null;
  const is = looksLikeAccountAddress(a) ? (a.startsWith("T") ? "tron" : "evm") : looksLikeAddress(a) ? "bitcoin" : null;
  const wanted = chain === "bitcoin" || chain === "tron" ? chain : "evm";
  if (is === wanted) return null;
  const name = CHAIN_NAMES[chain];
  if (is === null) return `This does not read as a ${name} address. The payment traced here was made on ${name}.`;
  return `This reads as ${is === "evm" ? "an Ethereum" : `a ${CHAIN_NAMES[is]}`} address, but the payment traced here was made on ${name}. Is it from another payment?`;
}

/** The address the traced payment came from, to ask "Is this your wallet?" beside the empty field:
 * a question, never filled in by itself, because a payment out of an exchange account comes from the
 * exchange's own wallet. Null where there is no one sender, or a label already names it. */
export function senderOffer(t: Trace): string | null {
  const s = t.starts.length === 1 ? t.starts[0]! : null;
  if (!s || t.direction !== "forward") return null;
  const p = s.payers;
  if (p && (p.newly_mined || p.count !== 1 || p.unnamed_inputs > 0)) return null;
  const from = p ? p.addresses[0] : s.from;
  // The start's label or the sender's own: a wallet a label names is not asked about.
  const named = [...t.startLabels.map((l) => l.address), ...(t.source.view.label_notes?.senders ?? []).map((l) => l.address.value)];
  return !from || named.includes(from) ? null : from;
}

/** The choice to print the person's own notes, saying how many there are: a note is written to be
 * read, and a report that left it out said so only once it was made. */
export function addNotesText(count: number): string {
  return `You wrote ${formatInt(count)} note${count === 1 ? "" : "s"}: print ${count === 1 ? "it" : "them"} in the report`;
}

/** Not for a trace in a case: the details typed for a trace, by the trace (`traceKey`), kept
 * until ChainTrail closes. They are that trace's: another trace's report never prints them (the
 * address the funds left from and the account of what happened are about one payment). */
const session = new Map<string, CaseAbout>();
/** Who the last details were for: the next trace's form opens with these two, to keep or change. */
let person: Pick<CaseAbout, "name" | "reference"> = { name: "", reference: "" };

export function sessionAbout(key: string): CaseAbout {
  return session.get(key) ?? EMPTY_ABOUT;
}
export function setSessionAbout(key: string, a: CaseAbout): void {
  const t = aboutTrimmed(a);
  session.set(key, t);
  rememberPerson(t);
}

/** Details were kept (in a case or in this window): the next trace's form opens with their name
 * and reference, and only these. The own address and what happened are one payment's. */
export function rememberPerson(a: CaseAbout): void {
  if (a.name.trim() || a.reference.trim()) person = { name: a.name.trim(), reference: a.reference.trim() };
}

/** What the form opens with for a trace outside a case: its own details, or the name and the
 * reference last given (the same person's next trace) with the rest empty. Nothing of it is in
 * a report until the person keeps it. */
export function aboutStart(key: string): CaseAbout {
  const own = session.get(key);
  return own && !aboutEmpty(own) ? own : { ...EMPTY_ABOUT, ...person };
}

/** Whether the form opens with a name or reference the trace's own details do not have: those of the
 * last report, which may have been for someone else, so the form says so and offers to clear them. */
export function carriedOver(start: CaseAbout, own: CaseAbout | null | undefined): boolean {
  return (start.name !== "" && start.name !== (own?.name ?? "")) || (start.reference !== "" && start.reference !== (own?.reference ?? ""));
}

/** The handover reports (by their check's key) that already asked for the details (given or skipped):
 * asked once for a trace while the app runs, never again. */
const asked = new Set<string>();

/** Whether the handover report of the trace `key` asks for the details first: only the first
 * time, and only while none are given (those of its case, or this window's). */
export function asksAboutFirst(key: string, about: CaseAbout | null | undefined): boolean {
  return !asked.has(key) && aboutEmpty(about);
}

/** The details were asked for by the report `key` (kept or skipped). */
export function aboutAsked(key: string): void {
  asked.add(key);
}

/** Traces (`traceKey`) whose handover report was asked for without them ("Skip"). */
const skipped = new Set<string>();

/** "Skip: make the report without them": the handover report of the trace `key` leaves them all out, the case's
 * own name and reference too, until details are given. */
export function aboutSkipped(key: string): void {
  skipped.add(key);
}

/** Details were given for the trace `key`: a report made without them is no longer what is wanted. */
export function aboutGiven(key: string): void {
  skipped.delete(key);
}

/** The details the handover report of the trace `key` prints. */
export function handoverAbout(key: string, about: CaseAbout | null): CaseAbout | null {
  return skipped.has(key) && !aboutPayment(about) ? null : about;
}

/** The saved copies of a trace made from this window, by the trace: case id, then the trace's id
 * there. Details typed for that trace afterwards, outside the case, belong in them too. */
const savedTo = new Map<string, { id: string; trace: string }[]>();
const watchers = new Set<() => void>();
const NONE: { id: string; trace: string }[] = [];

export function noteSavedTo(caseId: string, key: string, trace: string): void {
  savedTo.set(key, [...savedCopies(key).filter((c) => c.id !== caseId), { id: caseId, trace }]);
  watchers.forEach((w) => w());
}

/** Calls `on` whenever a trace is saved to a case. */
export function watchSavedCopies(on: () => void): () => void {
  watchers.add(on);
  return () => watchers.delete(on);
}

/** The saved copies this window made of the trace `key`, the newest last. */
export function savedCopies(key: string): { id: string; trace: string }[] {
  return savedTo.get(key) ?? NONE;
}

/** Carries details typed outside a case into every saved copy of that trace that has none of its
 * own; what a case or a saved trace already says is never replaced. Gives the files it changed. A
 * case that cannot be read (deleted since) is left alone. */
export async function carryAbout<F extends AboutFile>(
  a: CaseAbout,
  io: { get: (id: string) => Promise<F>; update: (id: string, trace: string, about: CaseAbout) => Promise<F> },
  copies: Iterable<{ id: string; trace: string }>,
): Promise<F[]> {
  const out: F[] = [];
  if (aboutEmpty(a)) return out;
  const t = aboutTrimmed(a);
  for (const { id, trace } of [...copies]) {
    try {
      const file = await io.get(id);
      const has = savedAbout(file, trace);
      const own = aboutPayment(has) ? has : t;
      const next = { name: has.name || t.name, reference: has.reference || t.reference, own_address: own.own_address, what_happened: own.what_happened };
      if (!sameAbout(has, next)) out.push(await io.update(id, trace, next));
    } catch {
      // Not there any more, or not writable: the details stay with this window.
    }
  }
  return out;
}

/** For tests: nothing asked, nothing saved. */
export function forgetAboutState(): void {
  asked.clear();
  skipped.clear();
  savedTo.clear();
  session.clear();
  person = { name: "", reference: "" };
}

/** What was said about one saved trace's payment, under its answer in a case report. */
export function traceAboutBlocks(a: CaseAbout | TraceAbout | null | undefined): Block[] {
  if (!a) return [];
  const own = a.own_address.trim();
  const what = a.what_happened.trim();
  return [
    ...(own ? [{ kind: "fields", rows: [{ label: "Own address (paid from)", value: own, mono: true }] } as Block] : []),
    ...(what ? [{ kind: "note", title: "What happened with this payment, in the words of the person who made this report", text: what } as Block] : []),
  ];
}

/** The details as the first blocks after a report's cover; nothing when none was given. */
export function aboutBlocks(a: CaseAbout | null | undefined): Block[] {
  if (!a || aboutEmpty(a)) return [];
  const t = aboutTrimmed(a);
  const rows = ABOUT_FIELDS.filter((f) => f.key !== "what_happened" && t[f.key]).map((f) => ({
    label: f.label,
    value: t[f.key],
    ...(f.key === "own_address" ? { mono: true } : {}),
  }));
  const out: Block[] = [{ kind: "heading", level: 2, text: ABOUT_HEADING }];
  if (rows.length > 0) out.push({ kind: "fields", rows });
  if (t.what_happened) out.push({ kind: "note", title: "What happened, in the words of the person who made this report", text: t.what_happened });
  out.push({ kind: "text", style: "small", text: ABOUT_GUIDE });
  return out;
}
