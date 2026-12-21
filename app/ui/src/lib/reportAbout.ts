// The details the person making a report gives for its first page (review 5, m7; ADR-0068): a
// name, a police or case reference, their own address the funds left from, and what happened.
// Kept in the case file (`CaseFile.about`) for a trace saved in a case, otherwise only in this
// window's memory until ChainTrail closes; never sent anywhere. Every report prints them as the
// person's own words, which ChainTrail did not check.

import type { CaseAbout } from "../api/types";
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
  { key: "reference", label: "Reference", hint: "A police crime number or another case reference" },
  { key: "own_address", label: "Own address the funds left from", hint: "The victim's own wallet address the funds were sent from" },
  { key: "what_happened", label: "What happened", hint: "A few sentences: what was sent, when, and to whom it was meant to go" },
];

/** Said under the details in every report. */
/** The heading of the details on a report's first page (kept on the Excel report sheet too). */
export const ABOUT_HEADING = "About this report";

export const ABOUT_GUIDE =
  "Given by the person who made this report, in their own words. ChainTrail did not check any of it; the trace below does not rest on it.";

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
  if (!aboutEmpty(t)) person = { name: t.name, reference: t.reference };
}

/** What the form opens with for a trace outside a case: its own details, or the name and the
 * reference last given (the same person's next trace) with the rest empty. Nothing of it is in
 * a report until the person keeps it. */
export function aboutStart(key: string): CaseAbout {
  const own = session.get(key);
  return own && !aboutEmpty(own) ? own : { ...EMPTY_ABOUT, ...person };
}

/** The traces whose "Report for the police" already asked for the details (given or skipped):
 * asked once for a trace while the app runs, never again. */
const asked = new Set<string>();

/** Whether the police report of the trace `key` asks for the details first: only the first
 * time, and only while none are given (those of its case, or this window's). */
export function asksAboutFirst(key: string, about: CaseAbout | null | undefined): boolean {
  return !asked.has(key) && aboutEmpty(about);
}

/** The details were asked for on the trace `key` (kept or skipped). */
export function aboutAsked(key: string): void {
  asked.add(key);
}

/** The cases that took a trace from this window, by the trace: details typed for that trace
 * afterwards, outside the case, belong in them too. */
const savedTo = new Map<string, Set<string>>();

export function noteSavedTo(caseId: string, key: string): void {
  savedTo.set(key, (savedTo.get(key) ?? new Set()).add(caseId));
}

/** The cases this window saved the trace `key` to. */
export function savedCases(key: string): string[] {
  return [...(savedTo.get(key) ?? [])];
}

/** Carries details typed outside a case into every case this window saved that trace to that has
 * none of its own; a case's own details are never replaced. Gives the files it changed. A case
 * that cannot be read (deleted since) is left alone. */
export async function carryAbout<F extends { about?: CaseAbout | null }>(
  a: CaseAbout,
  io: { get: (id: string) => Promise<F>; update: (id: string, about: CaseAbout) => Promise<F> },
  ids: Iterable<string>,
): Promise<F[]> {
  const out: F[] = [];
  if (aboutEmpty(a)) return out;
  for (const id of [...ids]) {
    try {
      const file = await io.get(id);
      if (aboutEmpty(file.about)) out.push(await io.update(id, aboutTrimmed(a)));
    } catch {
      // Not there any more, or not writable: the details stay with this window.
    }
  }
  return out;
}

/** For tests: nothing asked, nothing saved. */
export function forgetAboutState(): void {
  asked.clear();
  savedTo.clear();
  session.clear();
  person = { name: "", reference: "" };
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
