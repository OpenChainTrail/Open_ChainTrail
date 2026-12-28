// The story view (ADR-0041): the trace told in plain words. The short answer (where the traced
// funds ended up), the route to the chosen end step by step with how each step is known, the end
// and what can be done next, and what the trace establishes and what it does not. The words come
// from lib/story.ts; this file only lays them out. Answer first, details on click (ADR-0055):
// the screen shows the short forms, and every longer sentence opens in place. The opening is one
// headline and one sentence (ADR-0089): where the trace starts from the person's own payment,
// in their money (`moneyAnswer`), with "amounts are shares" beside it where they are; the rest
// of the answer in a fold.

import { AutoLookLine, AutoLookRead, useLookRead, useLookShown } from "./AutoLook";
import { busySize } from "../lib/leadNames";
import { busyAfter, busyHeadline, busyStartNote, busyStoppedText, stoppedAtStart } from "../lib/busyStart";
import { goOn, readOn, readsOnFirst } from "../lib/goOn";
import { isMock } from "../api/client";
import { BusyStartNotice } from "./BusyStart";
import { PayoutChainNotice } from "./PayoutChain";
import { payoutChainNotes } from "../lib/payoutChain";
import { FeePayerNotice } from "./FeePayer";
import { SwapPayeesPart } from "./SwapPayees";
import { PaysIntoNotice } from "./PaysInto";
import { SwapNotice } from "./Swaps";
import { MatchedStartBox, PayoutMatchNotice } from "./PayoutMatch";
import { CarryOnLines, useWayOnFirst } from "./CarryOn";
import { NO_WORTH, WORTH_IS, endWorth, useWorth, worthLine, worthSource } from "../lib/worth";
import { swapNotes } from "../lib/swaps";
import { payoutMatchNotes } from "../lib/payoutMatch";
import { feePayerNotes } from "../lib/feePayer";
import { swapPayeeNotes, swapPayeesLine } from "../lib/swapPayees";
import { paysIntoNotes } from "../lib/paysInto";
import { SavedTraceContext } from "./CaseMemory";
import { ListingNotice, StartLabelLine } from "./LabelNotes";
import { StoryFreezeRoute, storyFreezeAddress } from "./FreezeRoute";
import { type ReactNode, useContext, useId, useMemo, useRef, useState } from "react";
import { MainAction } from "./MainAction";
import { formatShare, formatUnits, formatUnitsShort, formatUtcDate, plural, shortId } from "../lib/format";
import { nodeForLead } from "../lib/graph";
import { COUNTS_BACK, type Trace, leadName, saysConfidence, txHref } from "../lib/model";
import { useKeys } from "./useKeys";
import { sharesLine } from "../lib/panelWords";
import { STARTS_SHOWN, startText } from "../lib/starts";
import { href, ownHref, parseRoute, safeHref } from "../lib/route";
import { busyReportLines, paymentLines } from "../lib/reportPayment";
import { freezeAtHand } from "../lib/freezeRead";
import { freezeLines } from "../lib/freezeRoute";
import { type Outcome, type StepBasis, type StoryStep, answerDocumentNote, backwardAddresses, basisText, beyondBar, endHeading, limitCountText, namesNobody, ofWhole, placesOf, plainKind, routeChoices, sharesNote, stepDates, stepNumbers, storyAnswer, storyRoute, wayLabel, wayLeads } from "../lib/story";
import { categoryName } from "../lib/meaning";
import { linkedNotes } from "../lib/links";
import { nameQualityNote } from "../lib/namedBy";
import { shortAddressPieces, shortLabel } from "../lib/names";
import { Amount, Basis, Id, LinkSources, Meter } from "./bits";
import { OtherTransfers, TooBusy, busyForm, nextTrace, tooBusyToFollow } from "./DetailsPanel";
import { ShareBar, labelColour, outcomeColour } from "./LeadsPanel";
import { LookalikeNotice } from "./Lookalike";
import { lookalikeReading } from "../lib/lookalike";
import {
  BackwardSummaryBox,
  LOOK_PAST_HINT,
  LOOK_PAST_SHORT,
  LookPastBox,
  NextStepsBlock,
  ThroughServiceBox,
  lookPastRoute,
  pastService,
  startsAtMatch,
  CopyDetails,
  CopyText,
} from "./NextSteps";
import { type NextSteps, RECOVERY_SCAM, warnsOfRecovery, backwardSummary, copyFirst, nameOffer, nextSteps, recordsFrom, whoToTell } from "../lib/nextSteps";
import { useAdvanced } from "../lib/level";
import { otherLimitNotes } from "../lib/export";
import { moneyAnswer } from "../lib/storyMoney";
import { goesOn } from "../lib/goesOn";
import { documentSays, mostStoppedAt, isDocumentedCase, sentFromFlagged } from "../lib/documented";
import { listedCustomerText, listingNotes, senderPacks, senderText } from "../lib/labelNotes";

function StepBadge({ basis }: { basis: StepBasis }) {
  const cls = basis.kind === "fact" ? "fact" : "inference";
  return (
    <span className="story-badges">
      <span className={`basis ${cls}`}>{basisText(basis)}</span>
      {basis.kind === "inferred" && <Meter confidence={basis.confidence} />}
    </span>
  );
}

/** A step's basis in a word, for its one line; a fact needs none (the badge inside says it). */
function basisWord(b: StepBasis): string | null {
  return b.kind === "allocation" ? "share" : b.kind === "inferred" ? "inferred" : null;
}

/** Shortened ids stay in one inline piece, while the rest of the sentence wraps normally. */
function StoryText({ text }: { text: string }) {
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

function Step({ trace, step, index }: { trace: Trace; step: StoryStep; index: number }) {
  const number = stepNumbers(step) ?? index + 1;
  const exact = `${formatUnits(step.amount, step.asset.decimals)} ${step.asset.symbol}`;
  const word = basisWord(step.basis);
  return (
    <li className="story-step">
      <span className="story-num" aria-hidden="true">
        {number}
      </span>
      <details className="story-step-body">
        <summary className="story-line">
          <span className="story-line-text">
            <StoryText text={step.line} />
          </span>
          <span className="story-line-amount" title={`Exact amount: ${exact}`}>
            {formatUnitsShort(step.amount, step.asset.decimals)} {step.asset.symbol}
          </span>
          <span className="story-line-date muted small">
            {/* A date never breaks: at most the first over "to" the last. */}
            {stepDates(step)
              .split(/ (?=to )/)
              .map((d, i) => (
                <span key={d}>
                  {i > 0 && " "}
                  <span className="story-line-day">{d}</span>
                </span>
              ))}
          </span>
          {word && (
            <span className="story-line-basis small" title={basisText(step.basis)}>
              {word}
            </span>
          )}
        </summary>
        {step.rest && (
          <p className="story-rest">
            <StoryText text={step.rest} />
          </p>
        )}
        <p className="story-text" title={`Exact amount: ${exact}`}>
          <StoryText text={step.text} />
        </p>
        <div className="story-meta">
          <StepBadge basis={step.basis} />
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
      </details>
    </li>
  );
}

/** Ends offered in the Story's "Route to" list. */
const ROUTE_CHOICES = 8;

/** What a bar says after its words: the name of its end, or how many ends and the largest. Not
 * the bar's own words again (a labelled stop's bar already names it; "Not traced further back ·
 * Not traced further back (…)" said one thing twice): then only what the name adds. */
function outcomeNames(t: Trace, o: Outcome, advanced: boolean): string | null {
  // Counted as the results panel counts them: places at Standard, leads at Advanced.
  const count = advanced ? plural(o.leads.length, "lead") : plural(placesOf(t, o.leads), "place");
  const names = advanced ? o.names : o.plainNames;
  const first = names[0];
  if (!first) return null;
  // At Standard, nor the bar's own words over again ("Reached busy wallets, owner unknown · Busy
  // wallet, owner unknown"): what the name adds to them, else the count alone.
  if (!advanced && !o.named) {
    const adds = beyondBar(o.group, first);
    const several = o.leads.length > 1 && !count.startsWith("1 ");
    if (adds !== first) return adds === null ? (several ? count : null) : several ? `${count}, largest ${adds}` : adds;
  }
  if (o.named) return o.leads.length > 1 ? count : null;
  const added = /^Not (?:followed further|traced further back) \((.+)\)$/.exec(first)?.[1] ?? first.replace(/^Not followed: /, "");
  if (names.length === 1 || count.startsWith("1 ")) return added;
  // A whole sentence is not a name: "3 places; at the largest we stopped here after 3 steps".
  return first.startsWith("We ") ? `${count}; at the largest we ${first.slice(3)}` : `${count}, largest ${first}`;
}

/** A lead's name in the "Route to" list: a stop at a labelled address keeps its first words and
 * the label (the reason is in the end's heading below); any other long name is cut. */
function routeChoiceName(title: string): string {
  const stop = /^((?:Stopped at|Came from) a labelled address(?: \(low-confidence label\))?: .+?) \([^()]*\)$/.exec(title);
  return stop ? stop[1]! : shortLabel(title);
}

export function StoryView({
  trace,
  lead: chosen,
  onChooseLead,
  onShowRoute,
  own = false,
}: {
  trace: Trace;
  /** The lead whose route is told (null: the first of the short answer). */
  lead: number | null;
  onChooseLead: (lead: number) => void;
  /** Absent at the Standard level, which has no Route tab. */
  onShowRoute?: () => void;
  /** The person said this is their own payment (display only). */
  own?: boolean;
}) {
  const t = trace;
  const answerHead = useId();
  const routeHead = useId();
  // Pure functions of the trace and the lead: built once for each, not at every render.
  const answer = useMemo(() => storyAnswer(t), [t]);
  const throughWay = useMemo(() => (answer.way ? wayLeads(t, answer.way) : []), [t, answer]);
  const leadIndex = chosen ?? answer.outcomes[0]?.leads[0] ?? null;
  const story = useMemo(() => (leadIndex !== null ? storyRoute(t, leadIndex) : null), [t, leadIndex]);
  const lead = leadIndex !== null ? t.leads[leadIndex] : undefined;
  // The largest ends, and the one told, to choose a route from.
  const choices = useMemo(() => routeChoices(t, leadIndex, ROUTE_CHOICES), [t, leadIndex]);
  const node = useMemo(() => (leadIndex !== null ? nodeForLead(t, leadIndex) : undefined), [t, leadIndex]);
  const next = useMemo(() => (node && lead ? nextTrace(t, node, lead) : null), [t, node, lead]);
  const tooBusy = useMemo(() => tooBusyToFollow(t, lead), [t, lead]);
  // At an unnamed service the short look past its sweep is the main thing to try (it may name
  // an exchange); following everything onward stays beside it.
  const look = useMemo(() => (lead ? lookPastRoute(t, node, lead) : null), [t, node, lead]);
  // The look already made by itself for the answer's lead (ADR-0077 addendum): its line is under
  // the headline, so the button is not shown a second time at that end.
  const looked = useLookShown(t, lead?.address);
  const forward = t.direction === "forward";
  const back = useMemo(() => backwardSummary(t), [t]);
  const backAt = useMemo(() => backwardAddresses(t), [t]);
  // At an end no label names, naming it from the person's own withdrawal is one of the end's
  // buttons (ADR-0089; the way itself is ADR-0050 and ADR-0086).
  const steps = useMemo(() => (lead ? nextSteps(t, lead, pastService(t)) : null), [t, lead]);
  const withdrawal = steps?.lookups.find((k) => k.kind === "withdrawal") ?? null;
  const looking = look !== null && !looked;
  // Where the other chain shows the money went on, that is this end's one main button.
  const ways = useMemo(() => goesOn(t, lead), [t, lead]);
  const asks = lead && steps && steps.give.length > 0 && ways.length === 0 ? recordsFrom(lead, pastService(t)) : null;
  // The same offer under the answer itself, where the answer's own end has no name: a first-time
  // reader sees what to do before the route (ADR-0086, amended 2026-12-20).
  const answerIndex = answer.outcomes[0]?.leads[0];
  const offer = useMemo(() => nameOffer(t, answerIndex === undefined ? undefined : t.leads[answerIndex], pastService(t)), [t, answerIndex]);
  const sameDocument = useMemo(() => answerDocumentNote(t, answer), [t, answer]);
  const size = lead ? busySize(lead) : null;
  const limitWhy = story && lead ? limitCountText(t, lead, Math.max(0, ...story.steps.flatMap((s) => s.rows.map((r) => r.step)))) : null;
  // What to copy at the answer's own end: named or not, whoever runs it is asked with the same letter.
  const offerSteps = useMemo(() => {
    const l = answerIndex === undefined ? undefined : t.leads[answerIndex];
    return l && (offer || recordsFrom(l, pastService(t))) ? nextSteps(t, l, pastService(t)) : null;
  }, [t, offer, answerIndex]);
  // ADR-0059: the start looks like another address its payer dealt with (account traces).
  const lookalike = t.source.kind === "account" ? t.source.view.lookalike : null;
  const shares = useMemo(() => sharesNote(t), [t]);
  // ADR-0066: the address paid is itself a busy wallet; said before the answer.
  const busy = useMemo(() => busyStartNote(t), [t]);
  const chains = useMemo(() => payoutChainNotes(t), [t]);
  // ADR-0100: a busy end that is possibly an address at a named exchange; said under the answer.
  const paysInto = useMemo(() => paysIntoNotes(t), [t]);
  // ADR-0150: an unnamed end that is possibly a company's deposit address, by who pays its fees.
  const feePayer = useMemo(() => feePayerNotes(t), [t]);
  const swaps = useMemo(() => swapNotes(t), [t]);
  const swapPart = useId();
  const payouts = useMemo(() => payoutMatchNotes(t), [t]);
  const grouped = useMemo(() => ((pastService(t) ?? "chain") === "chain" ? nameQualityNote(t) : null), [t]);
  const linked = useMemo(() => ((pastService(t) ?? "chain") === "chain" ? linkedNotes(t) : []), [t]);
  const sender = useMemo(() => senderText(t), [t]);
  const listed = useMemo(() => listedCustomerText(t), [t]);
  const senderFrom = useMemo(() => senderPacks(t), [t]);
  // ADR-0077: a trace past a service says first that its ends are the service's own payments.
  const past = pastService(t);
  const swapPayees = useMemo(() => (past === null ? swapPayeeNotes(t) : []), [t, past]);
  const swapLine = swapPayeesLine(t, swapPayees);
  // Past what is only possibly a service's payout chain (ADR-0098) the ends may be this money's own:
  // what is known of them is still said, after the words that open the Story.
  const known = past === null || past === "chain";
  // ADR-0089: the answer in the person's own money where the trace starts from their payment;
  // "your" at the Standard level, which speaks to the person whose payment it is, never of the
  // start page's documented cases.
  const advanced = useAdvanced();
  const ownPayment = own && !advanced && !isDocumentedCase(t.seed) && !sentFromFlagged(t);
  // Where the payment was of a token its issuer can freeze, the freeze route is the Story's first line.
  const freezeFirst = past === null && storyFreezeAddress(t) !== null;
  // Nothing was followed past the address paid: one plain sentence says so, in place of the
  // answer's "not followed" ones (the trace read none of it).
  const atStart = past === null && stoppedAtStart(t, busy);
  // With the freeze route first, or nothing past the address paid, the busy wallet has no notice of its own
  // above the answer: the answer itself then opens with what to report.
  const ledByBusy = busy !== null && t.chain !== "bitcoin" && past === null && (freezeFirst || atStart);
  // The headline says to report the address paid first, so the main button copies that; what is copied
  // for an end past it is a second choice. Where the answer's own end is that address, the offer
  // under the bars does not repeat the button.
  const reportFirst = busy !== null && t.chain !== "bitcoin" && past === null;
  const offerIsPaid = offer !== null && answerIndex !== undefined && t.leads[answerIndex]?.address === busy?.found.address;
  // One name for the copying everywhere, and one main button on the screen: the words to send, where there is
  // someone to send them to (the report to hand over, in the bar under the Story, is then the second one).
  const copyLabel = reportFirst ? "Copy this end's details" : "Copy what to report";
  const onFirst = useWayOnFirst(t, past !== null);
  const main = copyFirst(t, past) && !onFirst ? "btn primary" : "btn";
  const offerCopies = offerSteps !== null && offerSteps.give.length > 0 && !(reportFirst && offerIsPaid);
  /** The first thing to do, which stays in view (`MainAction`). */
  const leading = (button: ReactNode) => (main === "btn primary" ? <MainAction>{button}</MainAction> : button);
  const copyPaid = reportFirst
    ? leading(
        <CopyText
          text={() => busyReportLines(t, busy, freezeLines(t, freezeAtHand(t))).join("\n")}
          className={main}
          label="Copy what to report"
          title="Copies the payment and the address paid, to paste into a message"
        />,
      )
    : null;
  const copyEnd = (steps: NextSteps) => {
    const button = <CopyDetails trace={t} lead={t.leads[answerIndex!]!} next={steps} first={paymentLines(t)} className={reportFirst ? "btn" : main} label={copyLabel} />;
    return reportFirst ? button : leading(button);
  };
  // The way on where a real part stopped at the trace's own limit: the main button of the answer.
  // From a saved trace it is a new trace on the trace page: the saved one stays as it is.
  const again = useContext(SavedTraceContext)?.again;
  const keys = useKeys();
  const tronKeys = keys !== null && keys.trongrid_key_set && keys.tronscan_key_set;
  const further = useMemo(() => {
    const here = again ?? parseRoute(window.location.hash);
    return known ? (readOn(t, here, tronKeys) ?? goOn(t, here)) : null;
  }, [t, known, again, tronKeys]);
  const says = useMemo(() => documentSays(
        t.seed,
        [...t.leads.flatMap((l) => (l.address ? [l.address] : [])), ...t.graph.nodes.flatMap((n) => (n.address ? [n.address] : []))],
        mostStoppedAt(t),
      ), [t]);
  const money = useMemo(() => moneyAnswer(t, answer, { past, own: ownPayment }), [t, answer, past, ownPayment]);
  // Not said on the start page (its box is easy to pass over once an id is typed): offered here,
  // beside the answer it changes, wherever the answer is in the money paid.
  const sayOwn = money && !own && !advanced && !isDocumentedCase(t.seed) && !sentFromFlagged(t) ? ownHref(window.location.hash) : null;
  const tell = useMemo(() => whoToTell(t, past), [t, past]);
  // A wallet too busy to read through: the bars name it, this says it in a sentence (never above the answer).
  const limits = useMemo(() => otherLimitNotes(t), [t]);
  // "The trace stopped at its limits" is said by the way on, where that is offered.
  const line = money?.line ?? (further ? null : answer.sub);
  // Whether "More about this answer" holds anything.
  const lookRead = useLookRead(t);
  const worth = useWorth(t);
  const more =
    shares !== null ||
    (worth !== null && worth.state !== "asked") ||
    senderFrom !== null ||
    limits.length > 0 ||
    ledByBusy ||
    Boolean(answer.starts) ||
    swapLine !== null ||
    says !== null ||
    offer !== null ||
    (past === null && lookRead) ||
    money !== null || answer.headline !== answer.short || t.startLabels.length > 0 || listingNotes(t).length > 0;

  // Where the address paid is a busy wallet and nobody past it is named, what to report is the answer: the shares
  // of wallets nobody knows, their route and what to copy for each were a second screen of rows that led nowhere.
  // They open in place, and by themselves when an end is chosen on another view.
  const quiet = ledByBusy && !atStart && namesNobody(t, answer) && feePayer.length + paysInto.length + payouts.length + swaps.length === 0;
  // The board opens on the answer's own end: only another one is a choice.
  const picked = chosen !== null && chosen !== answerIndex;
  const [after, setAfter] = useState(picked);
  const [told, setTold] = useState(chosen);
  if (told !== chosen) {
    setTold(chosen);
    if (picked) setAfter(true);
  }

  // A word beside the answer that opens "More about this answer" at its own part.
  const moreRef = useRef<HTMLDetailsElement | null>(null);
  const sharesPart = useId();
  const saysPart = useId();
  const openMore = (part: string) => {
    if (moreRef.current) moreRef.current.open = true;
    const el = document.getElementById(part);
    el?.scrollIntoView({ block: "nearest" });
    el?.focus({ preventScroll: true });
  };

  // One thing to do leads at an end: the records request, the look past a sweep or the way on to the
  // other chain. What else can be done is one press away (six buttons in a row said nothing about which).
  const led = (asks !== null && !(offerCopies && leadIndex === answerIndex)) || looking || ways.length > 0;
  // Going on through a pool is never the main thing to do at an end; the name from the person's own
  // withdrawal is under the answer already where this end is the answer's own.
  const nameIt = withdrawal !== null && !(offer && leadIndex === answerIndex);
  const otherActions = (
    <>
      {next && (
        <a className="btn" href={safeHref(href(next.route))} title={next.caution}>
          {next.label}
        </a>
      )}
      {nameIt && withdrawal && (
        <a
          className="btn"
          href={href({ page: "labels", withdrawal: withdrawal.chain })}
          title="If you have an account at the exchange you think this is: a withdrawal you made from it shows one of its wallets. Label it, as your own statement, and trace again"
        >
          Name the exchange from your own withdrawal
        </a>
      )}
      {onShowRoute && (
        <button type="button" className="btn" onClick={onShowRoute}>
          See every transfer in the Route table
        </button>
      )}
    </>
  );

  // The end the route is told to (backward: where the money came from), in its two parts: what it is, and what
  // can be done from it. Backward the first stands above the steps, which run oldest first: under the last of
  // them it read as if the money had ended there.
  const flag = (
    <span className="story-num" aria-hidden="true">
      <svg width="14" height="14" viewBox="0 0 14 14">
        <path d="M3 2 V12 M3 2 H11 L9 5 L11 8 H3" fill="none" stroke="currentColor" strokeWidth="1.6" />
      </svg>
    </span>
  );
  const endValue = story && worth ? endWorth(t, story.end.place?.amount ?? story.end.amount, story.end.asset) : null;
  const endIs = story && lead && (
    <>
      <p className="story-text">
        <strong>
          <StoryText
            text={endHeading({ kind: advanced ? story.end.kind : plainKind(story.end.kind, t.direction), title: advanced ? story.end.title : story.end.plain.replace(/\(this trace's limit; (the money [^)]+\))$/, "(this trace's limit was reached here; $1") })}
          />
        </strong>
      </p>
      <p className="story-end-amount">
        <Amount units={story.end.place?.amount ?? story.end.amount} asset={story.end.asset} />{" "}
        {(story.end.place?.share ?? story.end.share) !== null && <span className="muted">· {story.end.place?.share ?? story.end.share} of the traced amount</span>}
      </p>
      {endValue && <p className="small muted story-end-worth">{endValue.charAt(0).toUpperCase() + endValue.slice(1)}</p>}
      {limitWhy && (
        <details className="fold small muted story-end-limit">
          <summary>How the steps are counted</summary>
          <p>{limitWhy}</p>
        </details>
      )}
      {size && <p className="small muted story-end-size">{size}</p>}
      {story.end.place && (
        // One of several leads at this address: above, what they are together (the share the answer and the
        // "Route to" list say for the place); here, the one the route below follows.
        <p className="small muted story-end-place">
          In {story.end.place.count} {t.chain === "bitcoin" ? "coins" : "leads"} at this address. This route is one of them:{" "}
          <Amount units={story.end.amount} asset={story.end.asset} />
          {story.end.share !== null && <>, {story.end.share}</>}.
        </p>
      )}
      {saysConfidence(lead) && (
        <div className="story-meta">
          <Basis claim={lead.claim} term />
          <Meter confidence={story.end.confidence} term />
        </div>
      )}
    </>
  );
  const endDoes = story && lead && (
    <>
      <div className="story-actions">
        {/* At a service's own address the records request comes first (ADR-0089,
            addendum of 2026-12-21), once: not where the answer offers it for this end already. */}
        {asks && !(offerCopies && leadIndex === answerIndex) && <CopyDetails trace={t} lead={lead!} next={steps!} className="btn" label={copyLabel} />}
        {looking && (
          <a className="btn" href={href(look)} title={LOOK_PAST_HINT}>
            Look one step past the sweep
          </a>
        )}
        {ways.map((w) => (
          <a key={href(w.route)} className="btn continue-on" href={safeHref(href(w.route))}>
            {w.label}
          </a>
        ))}
        {!led && otherActions}
      </div>
      {led && (next || nameIt || onShowRoute) && (
        <details className="fold story-more-actions">
          <summary>Other things you can do from this end</summary>
          <div className="story-actions">{otherActions}</div>
        </details>
      )}
      {looking && <p className="small muted story-look">{LOOK_PAST_SHORT}</p>}
      {/* A trace on from one of several transfers says so (ADR-0088 part C). */}
      {next?.others?.length ? <p className="small muted">{next.caution}</p> : null}
      {next && <OtherTransfers next={next} />}
      {/* Under the answer already, with its own button, where that is offered. */}
      {tooBusy && node && !(atStart && further) && <TooBusy text={tooBusy} form={busyForm(t, node, lead)} />}
      <details className="fold" open={atStart || !(further && leadIndex === answerIndex)}>
        <summary>{forward ? "What this end means and what you can do" : "What this means and what you can do"}</summary>
        <p>{advanced ? story.end.meaning : story.end.meaningPlain}</p>
        <NextStepsBlock trace={t} lead={lead} node={node} lookShown={!!look} copyShown={asks !== null || (offerCopies && leadIndex === answerIndex)} />
      </details>
    </>
  );

  const bars = (
    <>
      {/* The bars are the answer's picture: right under its words, before any offer or note, so
          they are on the first screen of a low window. */}
      <ShareBar trace={t} />
      {answer.way && (
        // The address the answer opens with has the first bar (ADR-0141); the bars under it say where the
        // trace stopped, another question, so their shares do not add up with this one.
        <>
          <ul className="story-outcomes story-way">
            <li>
              <button
                type="button"
                className={`story-outcome${leadIndex !== null && throughWay.includes(leadIndex) ? " on" : ""}`}
                aria-pressed={leadIndex !== null && throughWay.includes(leadIndex)}
                disabled={throughWay.length === 0}
                onClick={() => onChooseLead(throughWay[0]!)}
                title="Tell the largest route through this address"
              >
                <span className="story-share">
                  <span className="swatch" style={{ background: labelColour(answer.way.category) }} aria-hidden="true" />
                  {formatShare(answer.way.equiv, answer.total)}
                </span>
                <span className="story-outcome-text">
                  <strong>
                    <StoryText text={wayLabel(answer.way)} />
                  </strong>
                  {answer.way.category && (
                    <span className="tag story-outcome-tag">
                      Label: {categoryName(answer.way.category)}
                    </span>
                  )}
                </span>
              </button>
            </li>
          </ul>
          <p className="small muted story-stopped-at">Where the trace stopped:</p>
        </>
      )}
      <ul className="story-outcomes">
        {answer.outcomes.map((o) => {
          const on = leadIndex !== null && o.leads.includes(leadIndex);
          return (
            <li key={o.key}>
              <button
                type="button"
                className={`story-outcome${on ? " on" : ""}`}
                aria-pressed={on}
                onClick={() => onChooseLead(o.leads[0]!)}
                title={o.leads.length === 1 ? "Tell the route to this end" : "Tell the route to the largest of these ends"}
              >
                <span className="story-share">
                  <span className="swatch" style={{ background: outcomeColour(t, o) }} aria-hidden="true" />
                  {formatShare(o.equiv, answer.total)}
                </span>
                <span className="story-outcome-text">
                  <strong>
                    <StoryText text={o.label} />
                  </strong>
                  {o.named?.category && (
                    // The labelled stop the headline leads with, in its label's colour; the
                    // words beside it say what the colour stands for (ADR-0068).
                    <span className="tag story-outcome-tag">
                      Label: {categoryName(o.named.category)}
                    </span>
                  )}
                  {/* Why the trace stopped is said once: by the line with the button under the list where it is this limit. */}
                  {outcomeNames(t, o, advanced) && !(further && !advanced && o.group === "open" && o.plainNames.every((n) => /^We stopped here after/.test(n))) && (
                    <span className="muted small story-outcome-names" title={(advanced ? o.names : o.plainNames).join("; ")}>
                      {" · "}
                      <StoryText text={outcomeNames(t, o, advanced)!} />
                    </span>
                  )}
                </span>
              </button>
            </li>
          );
        })}
        {answer.rest > 0n && (
          <li className="story-outcome story-outcome-rest">
            <span className="story-share">
              <span className="swatch swatch-rest" aria-hidden="true" />
              {formatShare(answer.rest, answer.total)}
            </span>
            <span className="story-outcome-text muted">Fees and amounts too small to follow.</span>
          </li>
        )}
      </ul>
      {/* Beside the bar of the swaps, never above the answer: often a small part of the money. */}
      {swapLine && (
        <p className="story-note story-swapped">
          {swapLine}{" "}
          <button type="button" className="linklike story-opens" onClick={() => openMore(swapPart)}>
            Who was paid
          </button>
        </p>
      )}
      {further && (
        <div className="story-further">
          {isMock ? (
            <button type="button" className="btn" disabled title="The demo holds recorded traces: in the app this traces again">
              {further.label} (not in the demo)
            </button>
          ) : (
            // At a busy address paid the thing to do is to report it, and reading on the second choice;
            // one just past the limit is read on first (the report's button is then a plain one).
            <a className={readsOnFirst(t) ? "btn primary" : "btn"} href={href(further.route)}>
              {further.label}
            </a>
          )}
          {/* Under the button: on a short window the words filled the view and the button was cut in half. */}
          <p>{further.line}</p>
        </div>
      )}
      {back && <BackwardSummaryBox summary={back} />}
      {(offer || offerCopies) && (
        // One line of what to do: the words to send first, then where a name may be found. The other ways to a
        // name are with this end, under "What you can do now".
        <div className="story-name-offer">
          {offer && <p>{offer.line}</p>}
          {offerCopies && copyEnd(offerSteps!)}
          {offer?.explorer && !offer.who && (
            <a className="btn" href={offer.explorer.link.url} target="_blank" rel="noreferrer noopener" title={offer.explorer.then}>
              Look it up on {offer.explorer.link.name}
            </a>
          )}
        </div>
      )}
    </>
  );

  return (
    <div className={quiet && !after ? "story-view story-one" : "story-view"}>
      {past === "sweep" ? <LookPastBox trace={t} /> : past === "service" || past === "chain" ? <ThroughServiceBox backward={!forward} chain={past === "chain"} /> : startsAtMatch() ? <MatchedStartBox /> : null}
      {/* A token its issuer can freeze, perhaps still at the address paid (ADR-0084): what to do today
          comes first, its place kept while the address is read. */}
      {freezeFirst && (
        <div className="story-freeze-first">
          <StoryFreezeRoute trace={t} />
        </div>
      )}
      {busy && t.chain !== "bitcoin" && past === null && !ledByBusy && (
        <BusyStartNotice chain={t.chain} note={busy} action={copyPaid} />
      )}
      <section className="story-answer" aria-labelledby={answerHead}>
        <h2 id={answerHead} className="sr-only">
          The short answer
        </h2>
        {/* ADR-0165: the end is a listed person's deposit address at a service: the listing before the answer. */}
        {listed && (
          <p className="story-sub story-listed">
            <span className="basis attribution">Label</span> <StoryText text={listed} />
          </p>
        )}
        {answer.starts && (
          // A trace from several starts says first how many and their sum (ADR-0095), and in
          // one sentence what they count twice; the reasons and the list are in "More about this answer".
          <div className="story-starts">
            <p className="story-starts-line">
              <strong>{answer.starts.line}</strong>
              {answer.starts.twice ? ` ${answer.starts.twice}` : ""}
            </p>
          </div>
        )}
        {ledByBusy ? (
          // The address paid is a busy wallet: what to report comes first, as on the report's
          // page one; the shares are the second sentence, said as estimates.
          <>
            <p className="story-headline">
              <StoryText text={busyHeadline(busy, own)} />
            </p>
            {/* What to report, ready to copy. */}
            <div className="story-sub story-report-first">
              <Id value={busy.found.address} />
              {copyPaid}
            </div>
            <p className="story-sub story-after-busy">
              <StoryText text={atStart ? busyStoppedText(t, ownPayment) : `${busyAfter(busy)} ${money?.headline ?? answer.short}`} />
            </p>
          </>
        ) : (
          <p className="story-headline">
            <StoryText text={money?.headline ?? answer.short} />
          </p>
        )}
        {/* A name a third party gave the wallet by grouping addresses is said as that party's. */}
        {grouped && !atStart && (
          <p className="story-sub">
            <StoryText text={grouped} />
          </p>
        )}
        {/* ADR-0151: a company linked to the one named, where the person has to know of it. */}
        {!atStart &&
          linked.map((x) => (
            <p className="story-sub story-linked" key={x.text}>
              {x.text} <LinkSources link={x} />
            </p>
          ))}
        {/* The addresses the headline speaks of, to copy. */}
        {backAt.map((x) => (
          <p className="story-sub story-back-at" key={x.address}>
            {x.what}: <Id value={x.address} />
          </p>
        ))}
        {known && chains.map((n) => <PayoutChainNotice key={n.found.first} note={n} />)}
        {known && feePayer.map((n) => <FeePayerNotice key={n.found.address} note={n} />)}
        {known && paysInto.map((n) => <PaysIntoNotice key={n.found.address} chain={t.chain} note={n} />)}
        {/* ADR-0104, ADR-0125: a payment into a swap service, its record and what the other chain shows. */}
        {known && swaps.map((n, i) => <SwapNotice key={n.found.deposit_tx} note={n} first={onFirst && swaps.findIndex((x) => x.outs.some((o) => o.next)) === i} />)}
        {/* ADR-0134: the payment out possibly made for a payment into FixedFloat or SideShift. */}
        {known && payouts.map((n) => <PayoutMatchNotice key={`${n.found.deposit_tx}:${n.found.address}`} note={n} />)}
        {past === null && <CarryOnLines trace={t} />}
        {((line && !atStart && !quiet) || (shares && !quiet) || sayOwn) && (
          <div className="story-lede">
            {line && !atStart && !quiet && (
              <p className="story-sub">
                <StoryText text={line} />
              </p>
            )}
            {/* What is a share is said beside the answer in a word; pressed, it opens "More about
                this answer" at its sentence (before: the word could no
                longer be pressed for its explanation). */}
            {shares && !quiet && (
              <button type="button" className="linklike story-opens" onClick={() => openMore(sharesPart)}>
                {sharesLine(t, advanced)}
              </button>
            )}
            {sayOwn && (
              <a className="linklike story-opens" href={sayOwn}>
                This is my own payment
              </a>
            )}
          </div>
        )}
        {/* The engine follows the payment and never looks its sender up: what a label says of them is said here,
            after the sentence that goes on from the headline ("That is 99.80% of the payment"). */}
        {sender && (
          <p className="story-sub story-sender">
            <span className="basis attribution">Label</span> <StoryText text={sender} />
          </p>
        )}
        {/* What the payment was worth when it was made, an estimate (ADR-0164). */}
        {worth && worthLine(t) && <p className="story-sub story-worth">{worthLine(t)}</p>}
        {/* The look one step past a swept deposit address, made when the trace finished (ADR-0077 addendum). */}
        {past === null && <AutoLookLine trace={t} />}
        {says && (
          // A documented case (the start page's cards): what its court document says about the
          // addresses the trace reached, as the document's claim, never the trace's finding.
          <div className="story-document">
            <p className="story-note">
              <span className="basis attribution">The document&apos;s claim</span> {says.short}{" "}
              <button type="button" className="linklike story-opens" onClick={() => openMore(saysPart)}>
                Address by address
              </button>
            </p>
          </div>
        )}
        {sameDocument && (!says || answer.way) && <p className="story-note">{sameDocument}</p>}
        {lookalike && t.chain !== "bitcoin" && (
          // Said before the bars, in one line: the line a person who may have paid a copied address
          // needs most must be on the first screen. The whole
          // notice, with both addresses, is under the bars.
          <p className="callout story-alike">
            <span className="story-alike-head">Check the address you copied</span> <span className="basis inference">Inferred</span> {lookalikeReading(lookalike)}{" "}
            <button
              type="button"
              className="linklike story-opens"
              onClick={() => {
                const el = document.getElementById("story-lookalike");
                el?.scrollIntoView({ block: "start" });
                el?.focus();
              }}
            >
              Compare the two addresses
            </button>
          </p>
        )}
        {quiet ? (
          <details className="fold story-after" open={after} onToggle={(e) => setAfter(e.currentTarget.open)}>
            <summary>Where the money may have gone next, as estimated shares</summary>
            {line && (
              <p className="story-sub">
                <StoryText text={line} />
              </p>
            )}
            {bars}
          </details>
        ) : (
          bars
        )}
        {tell && <p className="small story-tell">{tell}</p>}
        {warnsOfRecovery(t, past) && <p className="small muted">{RECOVERY_SCAM}</p>}
        {more && (
          <details className="fold story-more" ref={moreRef}>
            <summary>More about this answer</summary>
            {/* Everything the answer holds back, in this one place (ADR-0089, addendum of
                2026-12-21): nothing else under the answer opens. */}
            {shares && <p id={sharesPart} tabIndex={-1}>{shares}</p>}
            {/* The whole answer in shares, as reports print it. */}
            {(money || answer.headline !== answer.short) && <p>{answer.headline}</p>}
            {money && answer.sub && <p>{answer.sub}</p>}
            {limits.map((n) => (
              <p key={n}>{n}</p>
            ))}
            {/* The start's label, where the record has none, and sanctions labels' listing dates
                beside the transfers'. */}
            <StartLabelLine trace={t} />
            {senderFrom && <p>{senderFrom}</p>}
            <ListingNotice trace={t} />
            {ledByBusy && t.chain !== "bitcoin" && <BusyStartNotice chain={t.chain} note={busy} folded />}
            {answer.starts && (
              <section className="story-more-part">
                <h3>How several payments are counted</h3>
                {answer.starts.more.map((p) => (
                  <p key={p}>{p}</p>
                ))}
                <ol className="story-starts-list small">
                  {t.starts.slice(0, STARTS_SHOWN).map((s) => (
                    <li key={`${s.txid}:${s.vout ?? ""}:${s.address ?? ""}`}>{startText(t, s)}</li>
                  ))}
                </ol>
                {t.starts.length > STARTS_SHOWN && (
                  <p className="muted small">and {t.starts.length - STARTS_SHOWN} more: the full report lists every one.</p>
                )}
              </section>
            )}
            {swapPayees.length > 0 && <SwapPayeesPart notes={swapPayees} id={swapPart} />}
            {says && (
              <section className="story-more-part" id={saysPart} tabIndex={-1}>
                <h3>What the document says, address by address</h3>
                <p className="small muted">{says.document}. A court filing is an allegation, not a judgment, and not a finding of this trace.</p>
                <ul className="small">
                  {says.claims.map((c) => (
                    <li key={c.address}>
                      <Id value={c.address} short copy={false} />: {c.says}
                    </li>
                  ))}
                </ul>
              </section>
            )}
            {past === null && <AutoLookRead trace={t} />}
            {worth && worth.state !== "asked" && (
              <section className="story-more-part">
                <h3>Worth in dollars</h3>
                <p>{worth.state === "known" ? `${worthSource(t)} ${WORTH_IS}` : NO_WORTH}</p>
              </section>
            )}
            {offer && (
              <section className="story-more-part">
                <h3>How naming the exchange helps</h3>
                <p>{offer.more}</p>
              </section>
            )}
          </details>
        )}
        {lookalike && t.chain !== "bitcoin" && (
          <div id="story-lookalike" tabIndex={-1}>
            <LookalikeNotice chain={t.chain} found={lookalike} />
          </div>
        )}
      </section>

      {story && lead && (!quiet || after) && (
        <section className="story-route" aria-labelledby={routeHead}>
          <div className="story-route-main">
            <h2 id={routeHead} className="story-kicker">
              {forward ? "How the funds got to this end" : "Where these funds came from"}
            </h2>
            {choices.length > 1 && (
              // One line to tell another end's route (ADR-0080); the bars above do the same.
              <label className="small story-route-for">
                {forward ? "Route to" : "Route from"}{" "}
                <select value={leadIndex ?? ""} onChange={(e) => onChooseLead(Number(e.currentTarget.value))}>
                  {choices.map((c) => (
                    // A place's leads together (twenty coins at one source are one line).
                    <option key={c.lead} value={c.lead}>
                      {c.share === null ? "" : `${c.share} · `}
                      {routeChoiceName(leadName(t.leads[c.lead]!, advanced))}
                      {t.leads[c.lead]!.address ? ` (${shortId(t.leads[c.lead]!.address!, 6, 4)})` : ""}
                      {c.leads.length > 1 ? ` · ${c.leads.length} ${t.chain === "bitcoin" ? "coins" : "leads"}` : ""}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <p className="muted small">
              {story.intro} {!forward && story.steps.length > 1 && `${COUNTS_BACK} `}{story.gaps && `${story.gaps} `}Click a line for its details.
            </p>
            <ol className="story-steps">
              {!forward && (
                <li className="story-step story-end story-origin">
                  {flag}
                  <div className="story-step-body">{endIs}</div>
                </li>
              )}
              {story.steps.map((s, i) => (
                <Step key={s.rows[0]!.edge} trace={t} step={s} index={i} />
              ))}
              {story.others.length > 0 && (
                // The other ways to the same end, each its own list, folded (before: two
                // routes told as one list read as dates jumping back and forth).
                <li className="story-step story-others">
                  <span className="story-num" aria-hidden="true">
                    +
                  </span>
                  <details className="fold">
                    <summary>
                      {story.others.length === 1 ? "Another route to this end" : `${story.others.length} other routes to this end`}{" "}
                      <span className="muted">
                        ({story.others.reduce((n, w) => n + w.transfers, 0)} transfer{story.others.reduce((n, w) => n + w.transfers, 0) === 1 ? "" : "s"})
                      </span>
                    </summary>
                    {story.others.map((w, k) => (
                      <section key={w.steps[0]?.rows[0]?.edge ?? k} className="story-way" aria-label={`Route ${k + 2}: ${w.line}`}>
                        <p className="small story-way-line">
                          Route {k + 2}: <StoryText text={w.line} />
                        </p>
                        <ol className="story-steps">
                          {w.steps.map((s, i) => (
                            <Step key={s.rows[0]!.edge} trace={t} step={s} index={i} />
                          ))}
                        </ol>
                      </section>
                    ))}
                  </details>
                </li>
              )}
              {!forward && (
                <li className="story-step story-asked">
                  <span className="story-num" aria-hidden="true">
                    ✓
                  </span>
                  <div className="story-step-body">
                    <p className="story-text">
                      <strong>{t.starts.length > 1 ? "The payments you asked about" : "The payment you asked about"}</strong>
                    </p>
                  </div>
                </li>
              )}
              {forward && (
                <li className="story-step story-end">
                  {flag}
                  <div className="story-step-body">
                    {endIs}
                    {endDoes}
                  </div>
                </li>
              )}
            </ol>
            {!forward && (
              <div className="story-origin-does story-end">
                <h3>About where the money came from</h3>
                {endDoes}
              </div>
            )}
            <div className="story-knowledge" role="group" aria-label="What this establishes">
              <details className="story-known">
                <summary>
                  Known from the blockchain <span className="muted">({story.known.length})</span>
                </summary>
                <ul>
                  {story.known.map((k) => (
                    <li key={k}>{k}</li>
                  ))}
                </ul>
              </details>
              {story.notKnown.length > 0 && (
                <details className="story-unknown">
                  <summary>
                    Not known from this trace <span className="muted">({story.notKnown.length})</span>
                  </summary>
                  <ul>
                    {story.notKnown.map((k) => (
                      <li key={k}>{k}</li>
                    ))}
                  </ul>
                </details>
              )}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
