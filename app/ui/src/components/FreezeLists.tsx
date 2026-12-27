// Issuer freeze lists on the address page and in the freeze request (ADR-0051): what the
// official token contracts answer now, with who checked it. Display only; never a label.

import type { FreezeView } from "../api/types";
import { FREEZE_CAVEAT, checkLine, freezeLine, listingLine } from "../lib/freezes";

export function FreezeLists({ freezes, error }: { freezes?: FreezeView[] | null; error?: string | null }) {
  if (error) return <p className="small muted">Issuer freeze lists could not be read ({error}).</p>;
  if (!freezes || freezes.length === 0) return null;
  const listed = freezes.some((f) => f.listed && f.check !== "disagrees");
  return (
    <div style={{ marginTop: 10 }} role="group" aria-label="Issuer freeze lists">
      <h3 className="small">Issuer freeze lists now</h3>
      <ul className="small" style={{ listStyle: "none", padding: 0, margin: 0 }}>
        {freezes.map((f) => {
          const listing = listingLine(f);
          return (
            <li key={`${f.issuer}-${f.asset.symbol}`} className={f.listed && f.check !== "disagrees" ? "callout" : undefined}>
              {freezeLine(f)}
              {listing && <> {listing}</>}
              <span className="muted"> {checkLine(f)}</span>
            </li>
          );
        })}
      </ul>
      {listed && <p className="small muted">{FREEZE_CAVEAT}</p>}
    </div>
  );
}
