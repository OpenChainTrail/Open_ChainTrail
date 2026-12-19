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

/** Not for a trace outside a case: the details typed for it, kept until ChainTrail closes. */
let session: CaseAbout = EMPTY_ABOUT;
export function sessionAbout(): CaseAbout {
  return session;
}
export function setSessionAbout(a: CaseAbout): void {
  session = aboutTrimmed(a);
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
