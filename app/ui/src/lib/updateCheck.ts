// What Settings says after "Check for a newer version" (`components/UpdateCheck.tsx`). The
// newest published release counts whether or not the releases page marks it a pre-release
// (every release so far is one, ADR-0034), and the words say when it is.

import type { UpdateView } from "../api/types";

export function updateText(v: UpdateView): string {
  if (v.latest === null) return "No version has been published on the releases page yet.";
  const when = v.published ? `, published on ${v.published}` : "";
  const pre = v.prerelease ? " The releases page marks it a pre-release (an early version)." : "";
  if (v.newer) return `A newer version is published: ${v.latest}${when}. You have ${v.current}. ChainTrail does not install it for you.${pre}`;
  return `You have the latest published version (${v.latest}${when}).${pre}`;
}
