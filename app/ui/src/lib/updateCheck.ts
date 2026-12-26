// What Settings says after "Check for a newer version" (`components/UpdateCheck.tsx`). The
// newest published release counts whether or not the releases page marks it a pre-release
// (every release so far is one, ADR-0034), and the words say when it is.

import type { UpdateView } from "../api/types";

declare const __CODE_DATE__: string;

/** The day of the code this build is made from (`vite.config.ts`), or "" where it is not known. */
export const CODE_DATE: string = typeof __CODE_DATE__ === "string" ? __CODE_DATE__ : "";

/** From how many days on Settings says how old this version is. */
export const OLD_AFTER_DAYS = 60;

/** How old this version is, said without a request once it is old enough that a newer one, with
 * fixes a trace may need, is likely; null before that or where the day is not known.
 * `labelsApart`: newer labels reach this copy without a newer version (ADR-0130). */
export function ageText(codeDate: string, now: Date, labelsApart = false): string | null {
  const from = /^\d{4}-\d{2}-\d{2}$/.test(codeDate) ? Date.parse(`${codeDate}T00:00:00Z`) : NaN;
  const days = Math.floor((now.getTime() - from) / 86_400_000);
  if (!(days >= OLD_AFTER_DAYS)) return null;
  return `This version is from ${codeDate}, ${days} days ago. A newer one may have fixes${labelsApart ? "" : " and newer address labels"}: check before you rely on a result.`;
}

export function updateText(v: UpdateView): string {
  if (v.latest === null) return "No version has been published on the releases page yet.";
  const when = v.published ? `, published on ${v.published}` : "";
  const pre = v.prerelease ? " The releases page marks it a pre-release (an early version)." : "";
  if (v.newer) return `A newer version is published: ${v.latest}${when}. You have ${v.current}. OpenChainTrail does not install it for you.${pre}`;
  return `You have the latest published version (${v.latest}${when}).${pre}`;
}
