// The story view (ADR-0041, ADR-0167): the trace told in plain words, on one page a person who has never
// seen the program can take in. Left: the answer in one short sentence, how much of the money that is, a row
// for every place it went, and "Good to know", a line for each caution. Right: what to do now, and the route
// to the chosen place. Every longer sentence opens in place (ADR-0055): nothing the trace knows is left out,
// and a label, an inference and a share are marked where they are first said. The words come from `lib/`;
// the parts are in `components/story/`, and this file puts them together.

import { type ReactNode, useContext, useId, useMemo, useRef, useState } from "react";
import { isMock } from "../api/client";
import { busyAfter, busyHeadline, busyStartNote, busyStoppedText, stoppedAtStart } from "../lib/busyStart";
import { documentSays, isDocumentedCase, mostStoppedAt, sentFromFlagged } from "../lib/documented";
import { otherLimitNotes } from "../lib/export";
import { feePayerAt, feePayerNotes } from "../lib/feePayer";
import { formatShare } from "../lib/format";
import { freezeAtHand } from "../lib/freezeRead";
import { freezeLines } from "../lib/freezeRoute";
import { goesOn } from "../lib/goesOn";
import { goOn, readOn, readsOnFirst } from "../lib/goOn";
import { nodeForLead } from "../lib/graph";
import { listedCustomerText, listingNotes, senderText } from "../lib/labelNotes";
import { useAdvanced } from "../lib/level";
import { linkedNotes } from "../lib/links";
import { lookalikeReading } from "../lib/lookalike";
import type { Trace } from "../lib/model";
import { RECOVERY_SCAM, backwardSummary, copyFirst, nameOffer, nextSteps, recordsFrom, warnsOfRecovery, whoToTell } from "../lib/nextSteps";
import { payoutChainNotes } from "../lib/payoutChain";
import { payoutMatchAt, payoutMatchNotes } from "../lib/payoutMatch";
import { paysIntoAt, paysIntoNotes } from "../lib/paysInto";
import { busyReportLines, paymentLines } from "../lib/reportPayment";
import { href, ownHref, parseRoute, safeHref } from "../lib/route";
import { confidenceOf, headRow, holds, nameCaution, placeRows, senderCaution, sharesCaution, shortSteps } from "../lib/shortAnswer";
import { STARTS_SHOWN, startText } from "../lib/starts";
import { answerDocumentNote, backwardAddresses, namesNobody, sharesNote, storyAnswer, storyRoute, wayLeads } from "../lib/story";
import { aboutUnits, moneyAnswer } from "../lib/storyMoney";
import { swapPayeeNotes, swapPayeesLine } from "../lib/swapPayees";
import { swapAt, swapNotes } from "../lib/swaps";
import { NO_WORTH, WORTH_IS, useWorth, worthLine, worthSource } from "../lib/worth";
import { AutoLookLine, AutoLookRead, useLookRead, useLookShown } from "./AutoLook";
import { Basis, Id, Meter } from "./bits";
import { BusyStartNotice } from "./BusyStart";
import { CarryOnLines, useWayOnFirst } from "./CarryOn";
import { SavedTraceContext } from "./CaseMemory";
import { OtherTransfers, TooBusy, busyForm, nextTrace, tooBusyToFollow } from "./DetailsPanel";
import { FeePayerNotice } from "./FeePayer";
import { StoryFreezeRoute, storyFreezeAddress } from "./FreezeRoute";
import { ListingNotice, StartLabelLine } from "./LabelNotes";
import { LookalikeNotice } from "./Lookalike";
import { BackwardSummaryBox, CopyDetails, CopyText, LOOK_PAST_HINT, LOOK_PAST_SHORT, LookPastBox, NextStepsBlock, ThroughServiceBox, lookPastRoute, pastService, startsAtMatch } from "./NextSteps";
import { PayoutChainWords } from "./PayoutChain";
import { FollowPayout, MatchedStartBox, PayoutMatchNotice } from "./PayoutMatch";
import { PaysIntoNotice } from "./PaysInto";
import { type KnowItem, StoryKnow } from "./story/Know";
import { StoryRows, type Under } from "./story/Rows";
import { StoryRoute, StoryText } from "./story/Steps";
import { type Act, StoryTodo } from "./story/Todo";
import { SwapPayeesPart } from "./SwapPayees";
import { SwapNotice } from "./Swaps";
import { useKeys } from "./useKeys";

export function StoryView({
  trace: t,
  lead: chosen,
  onChooseLead,
  onShowRoute,
  transfers = null,
  own = false,
  report,
}: {
  trace: Trace;
  /** The lead whose route is told (null: the first of the short answer). */
  lead: number | null;
  onChooseLead: (lead: number) => void;
  /** Opens or closes the list of the route's transfers under the Story. */
  onShowRoute?: () => void;
  /** That list, while it is open. */
  transfers?: ReactNode;
  /** The person said this is their own payment (display only). */
  own?: boolean;
  /** "Report to hand over", where the page has no other place for it (the Standard level). */
  report?: (className: string) => ReactNode;
}) {
  const answerHead = useId();
  const advanced = useAdvanced();
  const forward = t.direction === "forward";
  // ADR-0077: a trace past a service says first that its ends are the service's own payments.
  const past = pastService(t);
  // Past what is only possibly a service's payout chain (ADR-0098) the ends may be this money's own:
  // what is known of them is still said, after the words that open the Story.
  const known = past === null || past === "chain";

  // Pure functions of the trace and the lead: built once for each, not at every render.
  const answer = useMemo(() => storyAnswer(t), [t]);
  const rows = useMemo(() => placeRows(t, answer), [t, answer]);
  const answerIndex = (answer.way ? wayLeads(t, answer.way)[0] : undefined) ?? answer.outcomes[0]?.leads[0];
  const leadIndex = chosen ?? answer.outcomes[0]?.leads[0] ?? null;
  const lead = leadIndex !== null ? t.leads[leadIndex] : undefined;
  const story = useMemo(() => (leadIndex !== null ? storyRoute(t, leadIndex) : null), [t, leadIndex]);
  const node = useMemo(() => (leadIndex !== null ? nodeForLead(t, leadIndex) : undefined), [t, leadIndex]);
  const mainRow = answerIndex === undefined ? undefined : rows.find((r) => r.leads.includes(answerIndex));
  const row = rows.find((r) => holds(r, leadIndex));
  // The board opens on the answer's own end: only another row is a choice.
  const picked = chosen !== null && row !== undefined && row !== mainRow && !(answer.way && answerIndex !== undefined && wayLeads(t, answer.way).includes(chosen));

  // ---- the answer --------------------------------------------------------------------------------
  // "your" at the Standard level, which speaks to the person whose payment it is, never of the start page's
  // documented cases (ADR-0089).
  const mayBeOwn = !advanced && !isDocumentedCase(t.seed) && !sentFromFlagged(t);
  const money = useMemo(() => moneyAnswer(t, answer, { past, own: own && mayBeOwn }), [t, answer, past, own, mayBeOwn]);
  const sayOwn = money && !own && mayBeOwn ? ownHref(window.location.hash) : null;
  // ADR-0066: the address paid is itself a busy wallet; said before the answer.
  const busy = useMemo(() => busyStartNote(t), [t]);
  // Where the payment was of a token its issuer can freeze, the freeze route is the Story's first line.
  const freezeFirst = past === null && storyFreezeAddress(t) !== null;
  const atStart = past === null && stoppedAtStart(t, busy);
  // With the freeze route first, or nothing past the address paid, the busy wallet has no notice of its own
  // above the answer: the answer itself then opens with what to report.
  const ledByBusy = busy !== null && t.chain !== "bitcoin" && past === null && (freezeFirst || atStart);
  const headline = ledByBusy ? busyHeadline(busy, own) : (money?.short ?? answer.short);
  const head = money && !ledByBusy && !answer.way ? headRow(rows, money.figure.share) : null;
  const worth = useWorth(t);
  const worthSaid = worth ? worthLine(t) : null;
  const back = useMemo(() => backwardSummary(t), [t]);
  const backAt = useMemo(() => backwardAddresses(t), [t]);
  const listed = useMemo(() => listedCustomerText(t), [t]);
  // ADR-0059: the start looks like another address its payer dealt with (account traces).
  const lookalike = t.source.kind === "account" && t.chain !== "bitcoin" ? t.source.view.lookalike : null;

  // ---- what is known past an end ---------------------------------------------------------------
  const swaps = useMemo(() => swapNotes(t), [t]);
  const payouts = useMemo(() => payoutMatchNotes(t), [t]);
  const paysInto = useMemo(() => paysIntoNotes(t), [t]);
  const feePayer = useMemo(() => feePayerNotes(t), [t]);
  const under: Under[] = known
    ? [
        ...swaps.map((n) => ({ leads: n.leads, row: <SwapNotice key={n.found.deposit_tx} note={n} /> })),
        ...payouts.map((n) => ({ leads: n.leads, row: <PayoutMatchNotice key={`${n.found.deposit_tx}:${n.found.address}`} note={n} /> })),
        ...feePayer.map((n) => ({ leads: n.leads, row: <FeePayerNotice key={n.found.address} note={n} /> })),
        ...paysInto.map((n) => ({ leads: n.leads, row: <PaysIntoNotice key={n.found.address} chain={t.chain} note={n} /> })),
      ]
    : [];
  // Where the address paid is a busy wallet and nobody past it is named, what to report is the answer: the shares
  // of wallets nobody knows open in place, and by themselves when an end is chosen on another view.
  const quiet = ledByBusy && !atStart && namesNobody(t, answer) && under.length === 0;
  const [after, setAfter] = useState(picked);
  const [told, setTold] = useState(chosen);
  if (told !== chosen) {
    setTold(chosen);
    if (picked) setAfter(true);
  }

  // ---- good to know ----------------------------------------------------------------------------
  const moreRef = useRef<HTMLDetailsElement | null>(null);
  const alikeRef = useRef<HTMLDivElement | null>(null);
  const swapPart = useId();
  const openMore = (part: string) => {
    if (moreRef.current) moreRef.current.open = true;
    const el = document.getElementById(part);
    el?.scrollIntoView({ block: "nearest" });
    el?.focus({ preventScroll: true });
  };
  const swapPayees = useMemo(() => (past === null ? swapPayeeNotes(t) : []), [t, past]);
  const swapLine = swapPayeesLine(t, swapPayees);
  const chains = useMemo(() => payoutChainNotes(t), [t]);
  const shares = useMemo(() => sharesNote(t), [t]);
  const says = useMemo(
    () => documentSays(t.seed, [...t.leads.flatMap((l) => (l.address ? [l.address] : [])), ...t.graph.nodes.flatMap((n) => (n.address ? [n.address] : []))], mostStoppedAt(t)),
    [t],
  );
  const know = useMemo((): KnowItem[] => {
    const items: KnowItem[] = [];
    const p = (x: string) => <p key={x}>{x}</p>;
    const document = answerDocumentNote(t, answer);
    const name = known && !atStart && !answer.way ? nameCaution(t, answer.outcomes[0]?.leads[0]) : null;
    if (name) items.push({ key: "name", line: name.line, body: <>{p(name.text)}{document && p(document)}</> });
    else if (document) items.push({ key: "document-name", line: "This name and the payment rest on one record, not two.", body: p(document) });
    if (known && !atStart)
      for (const x of linkedNotes(t))
        items.push({
          key: `linked:${x.text}`,
          line: /^.+?\.(?= |$)/.exec(x.text)?.[0] ?? x.text,
          body: (
            <p>
              {x.text}
            </p>
          ),
        });
    if (known)
      for (const n of chains) items.push({ key: `chain:${n.found.first}`, line: `${formatShare(n.leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n), t.shareBase)} may be other people's money.`, body: <PayoutChainWords note={n} /> });
    for (const n of known ? payouts : []) if (n.claim) items.push({ key: `payout:${n.found.deposit_tx}`, line: "The payment out is a match, not a record of this swap.", body: <p>{n.short} {n.means[0]}</p> });
    const mixed = quiet ? null : sharesCaution(shares);
    if (mixed) items.push({ key: "shares", line: mixed.line, body: p(mixed.text) });
    const sender = senderText(t);
    if (sender) items.push({ key: "sender", line: senderCaution(sender), body: <>{p(sender)}</> });
    if (says)
      items.push({
        key: "document",
        line: "What the court document says about these addresses",
        body: (
          <>
            <p>
              <span className="basis attribution">The document&apos;s claim</span> {says.short}
            </p>
            <p className="small muted">{says.document}. A court filing is an allegation, not a judgment, and not a finding of this trace.</p>
            <ul className="small">
              {says.claims.map((c) => (
                <li key={c.address}>
                  <Id value={c.address} short copy={false} />: {c.says}
                </li>
              ))}
            </ul>
          </>
        ),
      });
    return items;
  }, [t, answer, known, atStart, quiet, chains, payouts, shares, says]);
  const limits = useMemo(() => otherLimitNotes(t), [t]);
  const lookRead = useLookRead(t);

  // ---- what to do now, at the chosen place -----------------------------------------------------
  const steps = useMemo(() => (lead ? nextSteps(t, lead, past) : null), [t, lead, past]);
  const next = useMemo(() => (node && lead ? nextTrace(t, node, lead) : null), [t, node, lead]);
  const tooBusy = useMemo(() => tooBusyToFollow(t, lead), [t, lead]);
  const looked = useLookShown(t, lead?.address);
  const look = useMemo(() => (lead ? lookPastRoute(t, node, lead) : null), [t, node, lead]);
  const offer = useMemo(() => nameOffer(t, lead, past), [t, lead, past]);
  const ways = useMemo(() => goesOn(t, lead), [t, lead]);
  const onFirst = useWayOnFirst(t, past !== null);
  // The way on where a real part stopped at the trace's own limit. From a saved trace it is a new trace on
  // the trace page: the saved one stays as it is.
  const again = useContext(SavedTraceContext)?.again;
  const keys = useKeys();
  const tronKeys = keys !== null && keys.trongrid_key_set;
  const further = useMemo(() => {
    const here = again ?? parseRoute(window.location.hash);
    return known ? (readOn(t, here, tronKeys) ?? goOn(t, here)) : null;
  }, [t, known, again, tronKeys]);
  // At a busy address paid, that address is what to report, whatever is past it.
  const reportFirst = busy !== null && t.chain !== "bitcoin" && past === null && !picked;
  const swap = known && leadIndex !== null ? swapAt(swaps, leadIndex) : null;
  const payout = known && leadIndex !== null ? payoutMatchAt(payouts, leadIndex) : null;
  const possibly = known && leadIndex !== null ? (paysIntoAt(paysInto, leadIndex)?.found.entity ?? feePayerAt(feePayer, leadIndex)?.found.entity ?? null) : null;

  const acts: Act[] = [];
  const onward = new Set<string>();
  const wayOn = (to: string, label: string, title?: string) => {
    if (onward.has(to)) return;
    onward.add(to);
    acts.push({
      key: to,
      button: (c) => (
        <a className={`${c} continue-on`} href={safeHref(to)} title={title}>
          {label}
        </a>
      ),
    });
  };
  for (const o of swap?.outs ?? []) if (o.next) wayOn(href(o.next.route), o.next.label, `A new trace from ${o.out.tx} to ${o.out.recipient}`);
  for (const w of ways) wayOn(href(w.route), w.label);
  if (payout?.follow && payout.paid) {
    const { amount, asset } = payout.paid;
    acts.push({ key: "payout", button: (c) => <FollowPayout note={payout} className={c} label={`Follow the ${aboutUnits(BigInt(amount), asset.decimals)} ${asset.symbol}`} /> });
  }
  const looking = look !== null && !looked;
  const furtherAct: Act | null = further && {
    key: "further",
    button: (c) =>
      isMock ? (
        <button type="button" className={`${c} story-further`} disabled title="The demo holds recorded traces: in the app this traces again">
          {further.label} (not in the demo)
        </button>
      ) : (
        <a className={`${c} story-further`} href={href(further.route)}>
          {further.label}
        </a>
      ),
  };
  const readsOn = furtherAct !== null && !picked && readsOnFirst(t);
  if (furtherAct && readsOn) acts.push(furtherAct);
  const copies = steps !== null && steps.give.length > 0 && lead !== undefined && (offer !== null || possibly !== null || steps.kind === "at_rest" || recordsFrom(lead, past) !== null);
  if (reportFirst)
    acts.push({
      key: "copy",
      button: (c) => <CopyText text={() => busyReportLines(t, busy, freezeLines(t, freezeAtHand(t))).join("\n")} className={c} label="Copy what to report" title="Copies the payment and the address paid, to paste into a message" />,
    });
  else if (copies) acts.push({ key: "copy", button: (c) => <CopyDetails trace={t} lead={lead} next={steps} first={paymentLines(t)} className={c} label="Copy what to report" /> });
  // The way to a name at an unnamed deposit address, where the look has not run by itself (ADR-0077).
  if (looking)
    acts.push({
      key: "look",
      button: (c) => (
        <a className={c} href={href(look)} title={LOOK_PAST_HINT}>
          Look one step past the sweep
        </a>
      ),
    });
  if (furtherAct && !readsOn && !picked) acts.push(furtherAct);
  // Where the trace stopped at its limit and cannot be made longer as it is, a new one from there.
  const stoppedHere = steps !== null && (steps.kind === "limit" || steps.kind === "stopped" || steps.kind === "flagged");
  if (next && stoppedHere && !acts.some((a) => a.key === "further"))
    acts.push({
      key: "next",
      button: (c) => (
        <a className={c} href={safeHref(href(next.route))} title={next.caution}>
          {next.label}
        </a>
      ),
    });
  const shownNext = acts.some((a) => a.key === "next");
  // The main button is a way on, reading on, or the words to send where there is someone to send them to; else
  // the report. The demo cannot trace again.
  const leads = acts.length > 0 && (acts[0]!.key === "copy" ? picked || possibly !== null || copyFirst(t, past) : acts[0]!.key === "next" ? picked : acts[0]!.key === "further" ? !isMock && readsOn : picked || onFirst || acts[0]!.key === "payout");

  const tell = useMemo(() => whoToTell(t, past), [t, past]);
  const said = useMemo((): string[] => {
    if (!lead || !steps) return [];
    if (reportFirst) return [`Report the address ${own ? "you paid" : "paid"} first: whoever runs it can say whose account the money went to.`, ...(tell ? ["If the money was stolen, report the theft in your country and add the report. Tell the company you sent the payment from too."] : ["If the money was stolen, report the theft and add the report."])];
    const short = shortSteps(t, lead, steps, past).map((x) => (further && !picked && x.startsWith("The trace stopped at its limit") ? further.line : x));
    const first = payout?.follow ? ["Follow the payout: the money may have gone on there."] : swap?.outs.some((o) => o.next) && !short.some((x) => x.includes("Continue ")) ? [forward ? "Follow the payment out: the trail goes on there." : "Follow it back: the trail goes on there."] : [];
    return [...first, ...(possibly ? [`Ask ${possibly} first: this is possibly an address there (inferred).`, ...short.slice(-1)] : short)];
  }, [t, lead, steps, past, reportFirst, own, tell, payout, swap, possibly, forward, further, picked]);

  const top = (
    <>
      {past === "sweep" ? <LookPastBox trace={t} /> : past === "service" || past === "chain" ? <ThroughServiceBox backward={!forward} chain={past === "chain"} /> : startsAtMatch() ? <MatchedStartBox /> : null}
      {/* A token its issuer can freeze, perhaps still at the address paid (ADR-0084): what to do today comes
          first, its place kept while the address is read. */}
      {freezeFirst && (
        <div className="story-freeze-first">
          <StoryFreezeRoute trace={t} />
        </div>
      )}
      {busy && t.chain !== "bitcoin" && past === null && !ledByBusy && <BusyStartNotice chain={t.chain} note={busy} />}
      {lookalike && (
        // The line a person who may have paid a copied address needs most comes before the answer. The whole
        // notice, with both addresses, opens under "Good to know".
        <p className="callout story-alike">
          <span className="story-alike-head">Check the address you copied.</span> {lookalikeReading(lookalike)} <span className="basis inference">Inferred</span>{" "}
          <button
            type="button"
            className="linklike story-opens"
            onClick={() => {
              const d = alikeRef.current?.closest("details");
              if (d) d.open = true;
              alikeRef.current?.scrollIntoView({ block: "nearest" });
              alikeRef.current?.focus({ preventScroll: true });
            }}
          >
            Compare the two addresses
          </button>
        </p>
      )}
    </>
  );

  const places = (
    <>
      <StoryRows trace={t} answer={answer} rows={rows} head={head} lead={leadIndex} onChooseLead={onChooseLead} under={under} />
      {/* Beside the row of the swaps, never above the answer: often a small part of the money. */}
      {swapLine && (
        <p className="story-note story-swapped">
          {swapLine}{" "}
          <button type="button" className="linklike story-opens" onClick={() => openMore(swapPart)}>
            Who was paid
          </button>
        </p>
      )}
      {past === null && <CarryOnLines trace={t} />}
      {/* The look one step past a swept deposit address, made when the trace finished (ADR-0077 addendum). */}
      {past === null && <AutoLookLine trace={t} />}
      {back && <BackwardSummaryBox summary={back} />}
    </>
  );

  const items: KnowItem[] = lookalike
    ? [
        {
          key: "alike",
          line: "The address paid is possibly a copy of another one.",
          body: (
            <div ref={alikeRef} id="story-lookalike" tabIndex={-1}>
              <LookalikeNotice chain={t.chain as Exclude<Trace["chain"], "bitcoin">} found={lookalike} />
            </div>
          ),
        },
        ...know,
      ]
    : know;

  const more = (
    <>
      {/* The whole answer in shares, as reports print it. */}
      {(money || answer.headline !== answer.short) && <p>{answer.headline}</p>}
      {money && answer.sub && <p>{answer.sub}</p>}
      {limits.map((n) => (
        <p key={n}>{n}</p>
      ))}
      {/* The start's label, where the record has none, and sanctions labels' listing dates beside the transfers'. */}
      <StartLabelLine trace={t} />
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
          {t.starts.length > STARTS_SHOWN && <p className="muted small">and {t.starts.length - STARTS_SHOWN} more: the full report lists every one.</p>}
        </section>
      )}
      {swapPayees.length > 0 && <SwapPayeesPart notes={swapPayees} id={swapPart} />}
      {past === null && <AutoLookRead trace={t} />}
      {worth && worth.state !== "asked" && (
        <section className="story-more-part">
          <h3>Worth in dollars</h3>
          <p>{worth.state === "known" ? `${worthSource(t)} ${WORTH_IS}` : NO_WORTH}</p>
        </section>
      )}
    </>
  );
  const hasMore =
    money !== null ||
    answer.headline !== answer.short ||
    limits.length > 0 ||
    ledByBusy ||
    Boolean(answer.starts) ||
    swapPayees.length > 0 ||
    (past === null && lookRead) ||
    (worth !== null && worth.state !== "asked") ||
    t.startLabels.length > 0 ||
    listingNotes(t).length > 0;

  return (
    <div className="story-view">
      <section className="story-answer" aria-labelledby={answerHead}>
        <h2 id={answerHead} className="sr-only">
          The short answer
        </h2>
        {top}
        {/* ADR-0165: the end is a listed person's deposit address at a service: the listing before the answer. */}
        {listed && (
          <p className="story-sub story-listed">
            <span className="basis attribution">Label</span> <StoryText text={listed} />
          </p>
        )}
        {answer.starts && (
          // A trace from several starts says first how many and their sum (ADR-0095).
          <p className="story-starts-line">
            <strong>{answer.starts.line}</strong>
            {answer.starts.twice ? ` ${answer.starts.twice}` : ""}
          </p>
        )}
        <p className="story-headline">
          <StoryText text={headline} />
        </p>
        {ledByBusy ? (
          <>
            <p className="story-figure">
              <Id value={busy.found.address} />
            </p>
            <p className="story-sub story-after-busy">
              <StoryText text={atStart ? busyStoppedText(t, own && mayBeOwn) : `${busyAfter(busy)} ${money?.headline ?? answer.short}`} />
            </p>
          </>
        ) : (
          money && (
            <p className="story-figure">
              <span>
                {money.figure.amount} · {money.figure.share}
              </span>
              {head?.claim && (
                <span className="story-row-basis">
                  <Basis claim={head.claim} term /> <Meter confidence={confidenceOf(head.claim)} term />
                </span>
              )}
            </p>
          )
        )}
        {!money && !ledByBusy && !further && answer.sub && (
          <p className="story-sub">
            <StoryText text={answer.sub} />
          </p>
        )}
        {/* What the payment was worth when it was made, an estimate (ADR-0164). */}
        {worthSaid && <p className="story-sub story-worth">{worthSaid}</p>}
        {/* The addresses the headline speaks of, to copy. */}
        {backAt.map((x) => (
          <p className="story-sub story-back-at" key={x.address}>
            {x.what}: <Id value={x.address} />
          </p>
        ))}
        {quiet ? (
          <details className="fold story-after" open={after} onToggle={(e) => setAfter(e.currentTarget.open)}>
            <summary>Where the money may have gone next, as estimated shares</summary>
            {places}
          </details>
        ) : (
          !atStart && places
        )}
        <StoryKnow items={items} story={story} more={hasMore ? more : null} moreRef={moreRef} />
      </section>

      {story && lead && (
        <aside className="story-side" aria-label="What to do, and the route">
          <StoryTodo
            steps={said}
            acts={acts}
            leads={leads}
            report={report}
            about={
              picked && row ? (
                <p className="small story-about">
                  At {row.share} <strong>{row.name}</strong>.{" "}
                  <button type="button" className="linklike" onClick={() => onChooseLead(answerIndex!)}>
                    Back to the largest part
                  </button>
                </p>
              ) : null
            }
            at={steps?.kind === "at_rest" ? lead.address : null}
            note={further && acts.some((a) => a.key === "further") && !said.includes(further.line) ? <p className="small muted story-further-why">{further.line}</p> : undefined}
            scam={warnsOfRecovery(t, past) ? RECOVERY_SCAM : null}
          >
            {((next && !shownNext) || sayOwn) && (
              <div className="story-actions">
                {next && !shownNext && (
                  <a className="btn" href={safeHref(href(next.route))} title={next.caution}>
                    {next.label}
                  </a>
                )}
                {sayOwn && (
                  <a className="btn" href={sayOwn} title="The answer is then told as yours. Nothing is sent or saved">
                    This is my own payment
                  </a>
                )}
              </div>
            )}
            {looking && <p className="small muted story-look">{LOOK_PAST_SHORT}</p>}
            {/* A trace on from one of several transfers says so (ADR-0088 part C). */}
            {next?.others?.length ? <p className="small muted">{next.caution}</p> : null}
            {next && <OtherTransfers next={next} />}
            {tooBusy && node && !(atStart && further) && <TooBusy text={tooBusy} form={busyForm(t, node, lead)} />}
            {offer && (
              <div className="story-name-offer">
                <p>{offer.line}</p>
                {offer.explorer && !offer.who && (
                  <a className="btn" href={offer.explorer.link.url} target="_blank" rel="noreferrer noopener" title={offer.explorer.then}>
                    Look it up on {offer.explorer.link.name}
                  </a>
                )}
              </div>
            )}
            {tell && <p className="small story-tell">{tell}</p>}
            <NextStepsBlock trace={t} lead={lead} node={node} lookShown={look !== null} copyShown={acts.some((a) => a.key === "copy")} />
          </StoryTodo>
          {(!quiet || after) && <StoryRoute trace={t} story={story} lead={lead} largest={!picked && row?.leads[0] === leadIndex} among={row?.leads ?? []} onChooseLead={onChooseLead} onShowRoute={onShowRoute} routeOpen={transfers !== null} />}
        </aside>
      )}
      {!lead && (
        // "The trace found no end": there is no route to tell, and still something to do.
        <aside className="story-side" aria-label="What to do">
          <StoryTodo steps={forward && known ? [tell ? "If the money was stolen, report the theft in your country and add the report. Tell the company you sent the payment from too." : "If the money was stolen, report the theft and add the report."] : []} acts={furtherAct ? [furtherAct] : []} leads={false} report={report} about={null} scam={warnsOfRecovery(t, past) ? RECOVERY_SCAM : null}>
            {tell && <p className="small story-tell">{tell}</p>}
          </StoryTodo>
        </aside>
      )}
      {transfers}
    </div>
  );
}
