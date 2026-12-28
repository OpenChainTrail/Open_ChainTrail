// The answer's rows (ADR-0167): a bar of shares and one row a place, each with its share, its name and
// amount. What is known past an end stands under its row. A press tells that place's route and what to do there.

import type { ReactNode } from "react";
import { formatShare } from "../../lib/format";
import { categoryName } from "../../lib/meaning";
import type { Trace } from "../../lib/model";
import { type PlaceRow, confidenceOf, holds } from "../../lib/shortAnswer";
import { type StoryAnswer, wayLabel, wayLeads } from "../../lib/story";
import { aboutUnits } from "../../lib/storyMoney";
import { Basis, Meter } from "../bits";
import { labelColour, outcomeColour } from "../LeadsPanel";
import { StoryText } from "./Steps";

/** Groups whose name, or lack of one, has to say how it is known. */
const NAMED = new Set(["exchange", "service", "mixer", "flagged", "past_chain"]);

export interface Under {
  leads: readonly number[];
  row: ReactNode;
}

export function StoryRows({ trace: t, answer, rows, head, lead, onChooseLead, under }: { trace: Trace; answer: StoryAnswer; rows: readonly PlaceRow[]; /** The row whose mark stands beside the headline's figure. */ head: PlaceRow | null; lead: number | null; onChooseLead: (lead: number) => void; under: readonly Under[] }) {
  const through = answer.way ? wayLeads(t, answer.way) : [];
  const on = lead !== null && through.includes(lead);
  // A note goes under the first row that holds one of its leads; one that is at none of them, under the last.
  const at = (u: Under) => {
    const i = rows.findIndex((r) => u.leads.some((l) => r.leads.includes(l)));
    return i < 0 ? rows.length - 1 : i;
  };
  return (
    <>
      <div className="exposure-bar" aria-hidden="true">
        {rows.map((r) => (
          <span key={r.key} title={`${r.name}: ${r.share}`} style={{ flex: `${Math.max(Number((r.equiv * 10000n) / (answer.total || 1n)), 60)} 1 0`, background: outcomeColour(t, r.outcome) }} />
        ))}
        {answer.rest > 0n && <span className="swatch-rest" style={{ flex: `${Math.max(Number((answer.rest * 10000n) / (answer.total || 1n)), 60)} 1 0` }} />}
      </div>
      {answer.way && (
        // The address the answer opens with has the first bar (ADR-0141); the rows under it say where the
        // trace stopped, another question, so their shares do not add up with this one.
        <>
          <ul className="story-outcomes story-way">
            <li>
              <button type="button" className={`story-outcome${on ? " on" : ""}`} aria-pressed={on} disabled={through.length === 0} onClick={() => onChooseLead(through[0]!)} title="Tell the largest route through this address">
                <span className="swatch" style={{ background: labelColour(answer.way.category) }} aria-hidden="true" />
                <span className="story-share">{formatShare(answer.way.equiv, answer.total)}</span>
                <span className="story-outcome-text">
                  <strong>
                    <StoryText text={wayLabel(answer.way)} />
                  </strong>
                  {answer.way.category && <span className="tag story-outcome-tag">Label: {categoryName(answer.way.category)}</span>}
                </span>
                <span className="story-row-amount">
                  {aboutUnits(answer.way.equiv, t.seedAsset.decimals)} {t.seedAsset.symbol}
                </span>
              </button>
            </li>
          </ul>
          <p className="small muted story-stopped-at">Where the trace stopped:</p>
        </>
      )}
      <ul className="story-outcomes">
        {rows.map((r, i) => {
          const chosen = holds(r, lead);
          const mark = r.claim && r !== head && (NAMED.has(r.outcome.group) || r.outcome.named || confidenceOf(r.claim) === "low") ? r.claim : null;
          return (
            <li key={r.key} className={chosen ? "on" : undefined}>
              <button type="button" className={`story-outcome${chosen ? " on" : ""}`} aria-pressed={chosen} onClick={() => onChooseLead(r.leads[0]!)} title={r.leads.length === 1 ? "Tell the route to this end" : "Tell the route to the largest of these ends"}>
                <span className="swatch" style={{ background: outcomeColour(t, r.outcome) }} aria-hidden="true" />
                <span className="story-share">{r.share}</span>
                <span className="story-outcome-text">
                  <strong>
                    <StoryText text={r.name} />
                  </strong>
                  {r.kind && <span className="muted"> {r.kind}</span>}
                  {r.outcome.named?.category && <span className="tag story-outcome-tag">Label: {categoryName(r.outcome.named.category)}</span>}
                  {r.sub && (
                    <span className="muted story-outcome-names">
                      {" · "}
                      <StoryText text={r.sub} />
                    </span>
                  )}
                </span>
                {mark && (
                  <span className="story-row-basis">
                    <Basis claim={mark} /> <Meter confidence={confidenceOf(mark)} />
                  </span>
                )}
                <span className="story-row-amount">{r.amount}</span>
              </button>
              {under.some((u) => at(u) === i) && <ul className="story-unders">{under.filter((u) => at(u) === i).map((u) => u.row)}</ul>}
            </li>
          );
        })}
        {answer.rest > 0n && (
          <li className="story-outcome story-outcome-rest">
            <span className="swatch swatch-rest" aria-hidden="true" />
            <span className="story-share">{formatShare(answer.rest, answer.total)}</span>
            <span className="story-outcome-text muted">Fees and amounts too small to follow</span>
          </li>
        )}
      </ul>
    </>
  );
}
