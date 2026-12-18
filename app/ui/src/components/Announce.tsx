// A status line for screen readers only, always in the page so that a change of its text is
// spoken (a live region inserted together with its text often is not: audit A11Y-7). The
// visible note beside it keeps its look; it is out of the layout (`.sr-only.sr-fixed` is fixed
// in place), so it adds no gap to a row or a grid and never lengthens the page.

export function Announce({ text }: { text: string | null | undefined }) {
  return (
    <span className="sr-only sr-fixed" role="status">
      {text ?? ""}
    </span>
  );
}
