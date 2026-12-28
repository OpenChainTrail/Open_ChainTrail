// The finding form's two ways (before: "New finding" asked a victim for an observation, an
// assessment, a confidence, limitations and open questions, boxes an analyst thinks in). At the
// Standard level a finding is written as what happened, in the writer's words, with the case's
// saved traces to attach; "All fields" opens the analyst's form with what was typed kept. The
// fields saved are the same either way: the account is the finding's observation.

import type { CaseFinding, RecordRef } from "../api/types";

type Fields = Pick<CaseFinding, "assessment" | "confidence" | "limitations" | "questions">;

/**
 * Whether the editor opens in its simple way: at the Standard level, and only where none of the
 * analyst's fields holds anything, so that nothing written is ever out of sight.
 */
export function startsSimple(advanced: boolean, f: Fields): boolean {
  return (
    !advanced &&
    !f.assessment.trim() &&
    f.confidence === null &&
    !f.limitations.trim() &&
    !f.questions.trim()
  );
}

/**
 * A finding with nothing in the analyst's fields reads as the writer's account, on the case page
 * and in reports: "Observation: the investigator's summary of the records" would say of a
 * victim's account what it is not.
 */
export function writtenSimply(f: Fields): boolean {
  return startsSimple(false, f);
}

/** Its title in a case report. */
export const SIMPLE_REPORT_TITLE =
  "What happened: the account of the person who wrote this finding, in their words; not checked by OpenChainTrail";

/** The simple way's text box, and its hint. */
export const SIMPLE_WHAT = "What happened, in your words";
export const SIMPLE_WHAT_HINT =
  "What you saw or were told, and when: how the money was sent or taken, to whom, and what you were promised. It is kept as your own account; OpenChainTrail does not check it or add to it.";
export const SIMPLE_ATTACH = "Attach a saved trace";
export const SIMPLE_MORE = "All fields (assessment, confidence, limitations, other records)";

/** Said when "Add finding" is pressed with nothing written. */
export const FINDING_EMPTY = "Write a title or what happened first.";
const TITLE_MAX = 60;

/** The finding's title: as typed, else the first words of what was written, cut at a word. */
export function findingTitle(f: Pick<CaseFinding, "title" | "observation">): string {
  if (f.title.trim()) return f.title;
  const text = f.observation.trim().replace(/\s+/g, " ");
  const first = text.split(/(?<=[.!?]) /)[0]!;
  if (first.length <= TITLE_MAX) return first;
  const cut = first.slice(0, TITLE_MAX);
  return `${cut.slice(0, cut.lastIndexOf(" ") > 20 ? cut.lastIndexOf(" ") : TITLE_MAX)}…`;
}

/** Whether the saved trace `id` is among the records. */
export function hasTrace(records: RecordRef[], id: string): boolean {
  return records.some((r) => r.kind === "trace" && r.trace === id);
}

/** The records with the saved trace `id` attached or taken off. */
export function toggleTrace(records: RecordRef[], id: string, on: boolean): RecordRef[] {
  const rest = records.filter((r) => !(r.kind === "trace" && r.trace === id));
  return on ? [...rest, { kind: "trace", trace: id }] : rest;
}
