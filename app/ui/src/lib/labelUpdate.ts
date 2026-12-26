// New address labels between versions (ADR-0130), in words: what the start page, Settings and the
// Labels page say in each state, and how a trace's record names the label file its packs came from.
// The service looks for them (`ct-service/src/label_update.rs`); `components/LabelUpdate.tsx` shows it.

import type { LabelData, LabelUpdateView, NewerVersionView, PackRef } from "../api/types";
import { formatInt, formatUtcDate } from "./format";
import { formatAgo } from "./recent";

/** The panel in Settings: `#/settings/address-labels`. */
export const ADDRESS_LABELS = "address-labels";

const HOUR = 3_600;
const DAY = 24 * HOUR;

/** Whether the app looks for new labels without being asked. */
export function looksByItself(v: LabelUpdateView | null): boolean {
  return v !== null && v.available && v.by_itself && v.automatic;
}

/** Whether newer labels reach this copy without a newer version. */
export function labelsComeApart(v: LabelUpdateView | null): boolean {
  return looksByItself(v) || (v?.in_use ?? null) !== null;
}

/** From `now` until `at` (Unix seconds) in the words of a sentence. The app asks itself every ten
 * minutes whether a look is due: a time already here is a matter of minutes. */
function inAbout(at: number, now: number): string {
  const minutes = Math.round((at - now) / 600) * 10;
  if (minutes <= 0) return "in a few minutes";
  if (minutes < 60) return `in about ${minutes} minutes`;
  const hours = Math.round((at - now) / HOUR);
  return hours <= 1 ? "in about an hour" : `in about ${hours} hours`;
}

// ---- the start page ----------------------------------------------------------------------

/** Before the first look: what the app is going to do by itself. */
export function beforeFirstLook(v: LabelUpdateView, now: number): string {
  const first = v.next_look === null ? "" : `, the first time ${inAbout(v.next_look, now)}`;
  return `Once a week OpenChainTrail fetches new address labels (the names of exchanges and other services) from the project's page on GitHub${first}. It sends nothing about you or your lookups.`;
}

/** The same for a screen reader, once: without the time, which changes while the page is open. */
export const BEFORE_FIRST_LOOK_SPOKEN =
  "Once a week OpenChainTrail fetches new address labels by itself. Below the search box you can get them now or turn this off.";

/** In its place once one of its two buttons was pressed. Why a look failed is said in Settings. */
export function afterAnswer(v: LabelUpdateView): string {
  if (!v.automatic) return "Switched off: OpenChainTrail fetches no labels by itself.";
  switch (v.last_look?.outcome) {
    case "new":
      return `New address labels${v.in_use ? ` of ${formatUtcDate(v.in_use.labels_of)}` : ""} are in use now. OpenChainTrail looks again once a week.`;
    case "no_newer":
      return "There are no newer address labels than the ones in use. OpenChainTrail looks again once a week.";
    case "needs_newer_version":
      return "There are newer address labels, but only a newer version of OpenChainTrail can read them. The ones in use stay.";
    default:
      return "No new address labels this time: the ones in use stay, and OpenChainTrail tries again later. Settings says why.";
  }
}

// ---- Settings and the Labels page --------------------------------------------------------

/** Which labels are in use, and when they are of. */
export function inUseText(v: LabelUpdateView): string {
  if (v.in_use) return `The labels in use are of ${formatUtcDate(v.in_use.labels_of)}, fetched after this version was built.`;
  if (v.labels_of !== null) return `The labels in use are the ones built into this version, of ${formatUtcDate(v.labels_of)}.`;
  return "The labels in use are the ones built into this version. Their date is not known.";
}

/** Packs of the fetched file that this version cannot read. */
export function notReadText(v: LabelUpdateView): string | null {
  const n = v.in_use?.kept_built_in ?? 0;
  if (n === 0) return null;
  return `${n === 1 ? "One" : formatInt(n)} of the fetched label packs can be read only by a newer version of OpenChainTrail. The ${n === 1 ? "one" : "ones"} built into this version ${n === 1 ? "stays" : "stay"} in use for ${n === 1 ? "it" : "them"}.`;
}

/** What the last look came to, and when. */
export function lastLookText(v: LabelUpdateView, now: number): string {
  const look = v.last_look;
  if (!look) return "OpenChainTrail has not looked for newer ones yet.";
  const ago = formatAgo(look.at * 1000, now * 1000);
  const cameTo = {
    new: "newer labels were fetched.",
    no_newer: "there was nothing newer.",
    failed: `it did not work this time. The labels in use stay.${look.detail ? ` Reason: ${look.detail.replace(/\.$/, "")}.` : ""}`,
    needs_newer_version: "there are newer labels, but only a newer version of OpenChainTrail can read them. The labels in use stay.",
  }[look.outcome];
  return `Last looked ${/^\d{4}-/.test(ago) ? `on ${ago}` : ago}: ${cameTo}`;
}

/** When it looks next, or that it looks only when asked. */
export function nextLookText(v: LabelUpdateView, now: number): string {
  if (!v.by_itself) return "This copy runs in your browser and looks only when you ask.";
  if (v.next_look === null) return "Switched off: it looks only when you ask.";
  const left = v.next_look - now;
  const when = left > DAY ? `on ${formatUtcDate(v.next_look)}` : inAbout(v.next_look, now);
  // Nothing runs while the app is closed.
  const later = left >= HOUR / 2 ? ", or when you next open OpenChainTrail after that" : "";
  return `It looks ${v.last_look ? "again" : "for the first time"} ${when}${later}.`;
}

/** A build without the key that checks a label file: there is nothing to set and nothing to press. */
export const NOT_AVAILABLE =
  "This copy of OpenChainTrail fetches no new labels: it was made without the key that checks them. A newer version brings newer labels.";

/** Under "What this sends". */
export const WHAT_IT_SENDS: readonly string[] = [
  "One or two downloads from github.com: a short description of the newest labels, then the labels themselves (about 5 MB) where they are newer than the ones in use.",
  "GitHub sees your internet address (or your proxy's) and the app's name and version, as with any download. Nothing about your lookups, your cases or your own labels is sent.",
  "The labels carry a signature, a mark only this project can make. OpenChainTrail checks it before it uses them and at every start; labels that do not pass are not used.",
  "GitHub shows everyone how often each file was downloaded, never by whom.",
];

/** Settings' "Version": who says whether a newer one is out, and when that is asked. */
export function versionLookText(v: LabelUpdateView | null): string {
  if (!v) return "";
  if (looksByItself(v)) return "Its weekly look for new address labels also says whether a newer version is out. It never installs one by itself.";
  const onPress = "It asks whether a newer version is out only when you press the button.";
  if (!v.available) return onPress;
  if (!v.by_itself) return `${onPress} “Look for new labels now”, above, says so too.`;
  return `${onPress} The weekly look for new address labels, which also says so, is switched off.`;
}

/** The newest published version, where the label file names one newer than this. It stands in the
 * place of the line on this version's age (`ageText`) and gives the same advice. */
export function newerVersionText(n: NewerVersionView): string {
  return `OpenChainTrail ${n.version} is out${n.published ? `, published on ${n.published}` : ""}. It may have fixes: get it before you rely on a result. OpenChainTrail does not install it for you.`;
}

// ---- the record of a trace: which text of each label pack it used ------------------------

/** Where the text of every pack is kept, in a file of the pack's name. */
export const PACK_FILES = "data/labels of github.com/OpenChainTrail/Open_ChainTrail";

/** Characters of a commit where its whole number would not fit: enough to find it by. */
const SHORT_COMMIT = 12;

/** The packs of a trace that came with a fetched label file. */
export interface FetchedPacks {
  /** The day the label file is of. */
  labels_of: string;
  packs: number;
  /** The commit of the project whose `data/labels` holds their texts. */
  commit: string;
  /** Packs corrected since: their texts are at a later commit. */
  corrected: { commit: string; packs: string[] } | null;
}

/** Null for a trace made with the packs built into its version alone. */
export function fetchedPacks(d: LabelData): FetchedPacks | null {
  const file = d.label_file;
  const ids = d.packs.filter((p) => p.origin === "label file").map((p) => p.id);
  if (!file || ids.length === 0) return null;
  const later = file.corrected ? { commit: file.corrected.commit, packs: ids.filter((id) => file.corrected?.packs.includes(id)) } : null;
  const all = later !== null && later.packs.length === ids.length;
  return {
    labels_of: formatUtcDate(file.labels_of),
    packs: ids.length,
    commit: all ? later.commit : file.commit,
    corrected: later && later.packs.length > 0 && !all ? later : null,
  };
}

/** In a report's record and the Advanced one: how many packs came with a label file, of when, and
 * where their exact texts are. */
export function fetchedPacksText(d: LabelData): string | null {
  const f = fetchedPacks(d);
  if (!f) return null;
  return `${formatInt(f.packs)} of the ${formatInt(d.packs.length)} packs came with the label file of ${f.labels_of}, fetched after this version of OpenChainTrail was built. The text of each is in ${PACK_FILES} at commit ${f.commit}${f.corrected ? `; corrected since, at commit ${f.corrected.commit}: ${f.corrected.packs.join(", ")}` : ""}.`;
}

/** The same in a few words, for a cell or a line of an export. `short`: the commit cut. */
export function fetchedPacksNote(f: FetchedPacks, short = false): string {
  const commit = (c: string) => (short ? c.slice(0, SHORT_COMMIT) : c);
  return `${formatInt(f.packs)} of the packs from the label file of ${f.labels_of}, commit ${commit(f.commit)}${f.corrected ? `; ${f.corrected.packs.join(", ")} of commit ${commit(f.corrected.commit)}` : ""}`;
}

/** Where one pack of a trace came from, for a table with a row a pack. */
export function packFrom(p: PackRef, d: LabelData): string {
  switch (p.origin) {
    case "label file": {
      const file = d.label_file;
      if (!file) return "a fetched label file";
      const commit = file.corrected?.packs.includes(p.id) ? file.corrected.commit : file.commit;
      return `label file of ${formatUtcDate(file.labels_of)}, commit ${commit.slice(0, SHORT_COMMIT)}`;
    }
    case "built-in":
      return "built in";
    case "user":
      return "this computer's labels folder";
    case "extra":
      return "a labels folder named at the start";
  }
}
