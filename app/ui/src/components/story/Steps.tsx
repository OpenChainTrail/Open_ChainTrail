// "How it got there" (ADR-0041, ADR-0167): the route to the chosen end as short lines, each with where the
// money went, how much and when. A line opens its sentence, how it is known and its transaction. A long
// route shows its first and last steps, the rest behind one line.

import { type ReactNode, useId, useMemo } from "react";
import { formatUnits, formatUnitsShort, formatUtcDate, plural, shortId } from "../../lib/format";
import { type MLead, type Trace, saysConfidence, txHref } from "../../lib/model";
import { shortAddressPieces } from "../../lib/names";
import { payerField } from "../../lib/reportPayment";
import { endShort, stepShort } from "../../lib/shortAnswer";
import { type StepBasis, type StoryRoute as Route, type StoryStep, basisText, endHeading, ofWhole, plainKind, routeChoices, stepDates, stepNumbers } from "../../lib/story";
import { busySize } from "../../lib/leadNames";
import { endWorth, useWorth } from "../../lib/worth";
import { routePicture } from "../../lib/routePicture";
import type { PlaceRow } from "../../lib/shortAnswer";
import { Amount, Basis, Id, Meter } from "../bits";
import { StoryPicture } from "./Picture";

/** A route of more steps than this shows its first and last `ENDS_SHOWN`. */
const STEPS_SHOWN = 8;
const ENDS_SHOWN = 3;
/** Places of one row offered to choose a route to; the rest are in the list under the Story. */
const PLACES_SHOWN = 12;

/** A step's basis in a word, for its one line; a fact needs none (the badge inside says it). */
function basisWord(b: StepBasis): string | null {
  return b.kind === "allocation" ? "share" : b.kind === "inferred" ? "inferred" : null;
}

/** Shortened ids stay in one inline piece, while the rest of the sentence wraps normally. */
export function StoryText({ text }: { text: string }) {
  return (
    <>
      {shortAddressPieces(text).map((piece, i) =>
        piece.address ? (
          <span className="nowrap" key={i}>
            {piece.text}
          </span>
        ) : (
          piece.text
        ),
      )}
    </>
  );
}

/** One line of the route: a round number, words, an amount and a date, and what opens under them. */
function Line({ className = "", mark, text, at = null, amount, exact, dates, word, wordTitle, children }: { className?: string; mark: string; text: string; /** The address it is at, in one piece. */ at?: string | null; amount: string; exact?: string; dates: string; word?: string | null; wordTitle?: string; children: ReactNode }) {
  return (
    <li className={`story-step${className}`}>
      <span className="story-num" aria-hidden="true">
        {mark}
      </span>
      <details className="story-step-body">
        <summary className="story-line">
          <span className="story-line-text">
            <StoryText text={text} />
            {at && <span className="nowrap story-line-at"> {shortId(at, 6, 4)}</span>}
            {word && (
              <span className="story-line-basis small" title={wordTitle}>
                {word}
              </span>
            )}
          </span>
          <span className="story-line-amount" title={exact ? `Exact amount: ${exact}` : undefined}>
            {amount}
          </span>
          <span className="story-line-date muted small">
            {/* A date never breaks: at most the first over "to" the last. */}
            {dates.split(/ (?=to )/).map((d, i) => (
              <span key={d}>
                {i > 0 && " "}
                <span className="story-line-day">{d}</span>
              </span>
            ))}
          </span>
        </summary>
        {children}
      </details>
    </li>
  );
}

function StepMore({ trace, step, exact }: { trace: Trace; step: StoryStep; exact: string }) {
  return (
    <>
      {step.rest && (
        <p className="story-rest">
          <StoryText text={step.rest} />
        </p>
      )}
      <p className="story-text" title={`Exact amount: ${exact}`}>
        <StoryText text={step.text} />
      </p>
      <div className="story-meta">
        <span className="story-badges">
          <span className={`basis ${step.basis.kind === "fact" ? "fact" : "inference"}`}>{basisText(step.basis)}</span>
          {step.basis.kind === "inferred" && <Meter confidence={step.basis.confidence} />}
        </span>
        {step.rows.length === 1 ? (
          <span className="small">
            Transaction <Id value={step.rows[0]!.txid} short href={txHref(trace, step.rows[0]!.txid)} copy={false} />
          </span>
        ) : (
          <details className="story-transfers">
            <summary className="small">The {step.rows.length} transfers</summary>
            <ol>
              {step.rows.map((r) => (
                <li key={r.edge} className="small">
                  {r.time !== null ? `${formatUtcDate(r.time)}: ` : ""}
                  <Amount units={r.amount} asset={r.asset} />
                  {ofWhole(r, trace.chain === "bitcoin")} in <Id value={r.txid} short href={txHref(trace, r.txid)} copy={false} />
                </li>
              ))}
            </ol>
          </details>
        )}
      </div>
    </>
  );
}

const exactOf = (s: StoryStep) => `${formatUnits(s.amount, s.asset.decimals)} ${s.asset.symbol}`;
const shortOf = (s: StoryStep) => `${formatUnitsShort(s.amount, s.asset.decimals)} ${s.asset.symbol}`;

function Step({ trace, step, index, text, className, children }: { trace: Trace; step: StoryStep; index: number; text: string; className?: string; children?: ReactNode }) {
  return (
    <Line
      className={className}
      mark={stepNumbers(step) ?? String(index + 1)}
      text={text}
      amount={shortOf(step)}
      exact={exactOf(step)}
      dates={stepDates(step)}
      word={basisWord(step.basis)}
      wordTitle={basisText(step.basis)}
    >
      <StepMore trace={trace} step={step} exact={exactOf(step)} />
      {children}
    </Line>
  );
}

/** The payment itself, where the route's first step is what the address paid did with it. */
function PaymentLine({ trace }: { trace: Trace }) {
  const s = trace.starts[0]!;
  const from = payerField(trace, s);
  const exact = `${formatUnits(s.amount, trace.seedAsset.decimals)} ${trace.seedAsset.symbol}`;
  return (
    <Line className=" story-paid" mark="•" text={`The payment${s.address ? `, to ${shortId(s.address)}` : ""}`} amount={`${formatUnitsShort(s.amount, trace.seedAsset.decimals)} ${trace.seedAsset.symbol}`} exact={exact} dates={s.time === null ? "" : formatUtcDate(s.time)}>
      <p className="story-text">
        {exact}, {from.field.label.toLowerCase()} {from.field.value.replace(/\n/g, ", ")}
        {s.address ? <>, to <Id value={s.address} /></> : null}.
      </p>
      <div className="story-meta">
        <span className="basis fact">On-chain fact</span>
        <span className="small">
          Transaction <Id value={s.txid} short href={txHref(trace, s.txid)} copy={false} />
        </span>
      </div>
    </Line>
  );
}

/** What the end is, behind its line: its whole words, amount, what it is worth and what it means. */
function EndMore({ trace: t, story, lead }: { trace: Trace; story: Route; lead: MLead }) {
  const worth = useWorth(t);
  const end = story.end;
  const value = worth ? endWorth(t, end.place?.amount ?? end.amount, end.asset) : null;
  const size = busySize(lead);
  return (
    <div className="story-end-more">
      <p className="story-text">
        <strong>
          <StoryText
            text={endHeading({ kind: plainKind(end.kind, t.direction), title: end.plain.replace(/\(this trace's limit; (the money [^)]+\))$/, "(this trace's limit was reached here; $1") })}
          />
        </strong>
      </p>
      <p className="story-end-amount">
        <Amount units={end.place?.amount ?? end.amount} asset={end.asset} />{" "}
        {(end.place?.share ?? end.share) !== null && <span className="muted">· {end.place?.share ?? end.share} of the traced amount</span>}
      </p>
      {value && <p className="small muted story-end-worth">{value.charAt(0).toUpperCase() + value.slice(1)}</p>}
      {lead.address && (
        <p className="small">
          Address <Id value={lead.address} />
        </p>
      )}
      {size && <p className="small muted story-end-size">{size}</p>}
      {end.place && (
        // One of several leads at this address: above, what they are together; here, the one the route follows.
        <p className="small muted story-end-place">
          In {end.place.count} {t.chain === "bitcoin" ? "coins" : "leads"} at this address. This route is one of them: <Amount units={end.amount} asset={end.asset} />
          {end.share !== null && <>, {end.share}</>}.
        </p>
      )}
      {saysConfidence(lead) && (
        <div className="story-meta">
          <Basis claim={lead.claim} term />
          <Meter confidence={end.confidence} term />
        </div>
      )}
      <p>{end.meaningPlain}</p>
    </div>
  );
}

/** The steps in words: behind a line where the picture tells them already. */
function Steps({ folded, children }: { folded: boolean; children: ReactNode }) {
  return folded ? (
    <details className="fold story-by-step">
      <summary>Step by step</summary>
      {children}
    </details>
  ) : (
    children
  );
}

export function StoryRoute({ trace: t, story, lead, largest, among, rows, toGraph, onChooseLead, onShowRoute, routeOpen = false }: { trace: Trace; story: Route; lead: MLead; /** Whether this is the largest part of the answer's own end. */ largest: boolean; /** The leads of the answer's row this end is in: another of its places can be told. */ among: readonly number[]; /** Every place the money went: the picture draws the largest beside the route. */ rows: readonly PlaceRow[]; /** The button to the graph, where no tab leads there. */ toGraph?: ReactNode; onChooseLead: (lead: number) => void; onShowRoute?: () => void; /** The list of transfers is open under the Story. */ routeOpen?: boolean }) {
  const head = useId();
  const choices = routeChoices(t, story.end.lead, PLACES_SHOWN, among);
  const forward = t.direction === "forward";
  const { steps, end } = story;
  const own = steps.some((s) => s.rows.some((r) => r.hop === 0));
  const paid = forward && !own && t.starts.length === 1;
  const name = endShort(lead, end.plain);
  const word = !saysConfidence(lead) ? null : lead.claim.kind === "attribution" ? "label" : lead.claim.kind === "inference" ? "inferred" : null;
  // The last transfer and the end it reached are one line, which says the end: two lines of one name read as two places.
  const last = forward ? steps.at(-1) : undefined;
  const crosses = last ? / → a bridge to /.test(last.line) : false;
  const told = forward ? steps.slice(0, -1) : steps;
  const before = (i: number): string | null => (i > 0 ? steps[i - 1]!.line : null);
  const line = (s: StoryStep, i: number) => {
    const first = forward && i === 0 && own;
    // Backward the last step is the payment asked about.
    const asked = !forward && i === steps.length - 1;
    return (
      <Step
        key={s.rows[0]!.edge}
        trace={t}
        step={s}
        index={i}
        className={asked ? " story-asked" : ""}
        text={asked && i > 0 ? `The payment you asked about, to ${s.line.split(" → ").at(-1)}` : stepShort(s.line, before(i), first)}
      />
    );
  };
  const long = told.length > STEPS_SHOWN;
  const other = story.others.reduce((n, w) => n + w.transfers, 0);
  // What the row says of this address, all its coins together; the steps under it may follow one of them.
  const whole = end.place ?? { share: end.share, amount: end.amount };
  const share = whole.share;
  const picture = useMemo(() => routePicture(t, story, rows), [t, story, rows]);
  return (
    <section className="story-route" aria-labelledby={head}>
      <div className="story-route-head">
      <h2 id={head} className="story-part">
        {forward ? "How it got there" : "Where it came from"}
        {share !== null && !/^(?:100\.00|>99\.99)%$/.test(share) && <span className="muted"> {largest ? `The largest part, ${share}` : `This part, ${share}`}</span>}
      </h2>
      {choices.length > 1 && (
        <label className="small muted story-route-for">
          {forward ? "To" : "From"}{" "}
          <select value={story.end.lead} onChange={(e) => onChooseLead(Number(e.currentTarget.value))}>
            {choices.map((c) => {
              const l = t.leads[c.lead]!;
              return (
                <option key={c.lead} value={c.lead}>
                  {[c.share, l.address ? shortId(l.address, 6, 4) : endShort(l, l.title), ...(c.leads.length > 1 ? [plural(c.leads.length, t.chain === "bitcoin" ? "coin" : "payment")] : [])].filter(Boolean).join(" · ")}
                </option>
              );
            })}
          </select>
        </label>
      )}
      {toGraph}
      </div>
      {end.place && (
        <p className="small muted story-one-of">
          In {end.place.count} {t.chain === "bitcoin" ? "coins" : "payments"} at this address; the steps follow one of them
          {end.share !== null && ` (${end.share})`}.
        </p>
      )}
      {picture && <StoryPicture picture={picture} />}
      <Steps folded={picture !== null}>
      <ol className="story-steps">
        {!forward && (
          <Line className=" story-end story-origin" mark="⚑" text={name} at={lead.address} amount={`${formatUnitsShort(whole.amount, end.asset.decimals)} ${end.asset.symbol}`} dates="" word={word}>
            <EndMore trace={t} story={story} lead={lead} />
          </Line>
        )}
        {paid && <PaymentLine trace={t} />}
        {(long ? told.slice(0, ENDS_SHOWN) : told).map(line)}
        {long && (
          <li className="story-step story-between">
            <span className="story-num" aria-hidden="true">
              …
            </span>
            <details className="fold">
              <summary>{plural(told.length - 2 * ENDS_SHOWN, "step")} between</summary>
              <ol className="story-steps">{told.slice(ENDS_SHOWN, -ENDS_SHOWN).map((s, i) => line(s, i + ENDS_SHOWN))}</ol>
            </details>
          </li>
        )}
        {long && told.slice(-ENDS_SHOWN).map((s, i) => line(s, told.length - ENDS_SHOWN + i))}
        {forward &&
          (last ? (
            <Line
              className=" story-end"
              mark={stepNumbers(last) ?? String(steps.length)}
              text={crosses ? `${name}, into a bridge to another chain` : `${steps.length === 1 && own ? "The payment, to " : ""}${name}`}
              at={crosses ? null : lead.address}
              amount={shortOf(last)}
              exact={exactOf(last)}
              dates={stepDates(last)}
              // How the end is known, and that its amount is a share where it is.
              word={[word, basisWord(last.basis)].filter((x, i, all) => x && all.indexOf(x) === i).join(", ") || null}
              wordTitle={basisText(last.basis)}
            >
              <EndMore trace={t} story={story} lead={lead} />
              <StepMore trace={t} step={last} exact={exactOf(last)} />
            </Line>
          ) : (
            <Line className=" story-end" mark="⚑" text={name} amount={`${formatUnitsShort(end.amount, end.asset.decimals)} ${end.asset.symbol}`} dates="" word={word}>
              <EndMore trace={t} story={story} lead={lead} />
            </Line>
          ))}
        {story.others.length > 0 && (
          // The other ways to the same end, each its own list, folded: two routes told as one list read as dates
          // jumping back and forth.
          <li className="story-step story-others">
            <span className="story-num" aria-hidden="true">
              +
            </span>
            <details className="fold">
              <summary>
                {story.others.length === 1 ? "Another route to this end" : `${story.others.length} other routes to this end`} <span className="muted">({plural(other, "transfer")})</span>
              </summary>
              {story.others.map((w, k) => (
                <section key={w.steps[0]?.rows[0]?.edge ?? k} className="story-way" aria-label={`Route ${k + 2}: ${w.line}`}>
                  <p className="small story-way-line">
                    Route {k + 2}: <StoryText text={w.line} />
                  </p>
                  <ol className="story-steps">
                    {w.steps.map((s, i) => (
                      <Step key={s.rows[0]!.edge} trace={t} step={s} index={i} text={s.line} />
                    ))}
                  </ol>
                </section>
              ))}
            </details>
          </li>
        )}
      </ol>
      <div className="story-route-more">
        {onShowRoute && (
          <button type="button" className="linklike" aria-expanded={routeOpen} onClick={onShowRoute}>
            {routeOpen ? "Close the list of transfers" : "Every transfer on this route"}
          </button>
        )}
      </div>
      </Steps>
    </section>
  );
}
