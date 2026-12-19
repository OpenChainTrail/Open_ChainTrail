// What Settings says after "Check for a newer version" (`components/UpdateCheck.tsx`).

import type { UpdateView } from "../api/types";

export function updateText(v: UpdateView): string {
  if (v.latest === null) return "No version has been published on the releases page yet.";
  const when = v.published ? `, published on ${v.published}` : "";
  if (v.newer) return `A newer version is published: ${v.latest}${when}. You have ${v.current}. ChainTrail does not install it for you.`;
  return `You have the latest published version (${v.latest}${when}).`;
}
