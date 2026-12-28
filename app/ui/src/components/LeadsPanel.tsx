// Leads: where the traced funds ended up (or came from), largest first.
//
// Works on the trace model (lib/model.ts) for every chain. Amounts are shown in each lead's
// own asset; shares, the summary bar and the accounting use seed equivalents (for Bitcoin the
// same sats). Where Bitcoin and account traces differ (coins and outputs; assets, swaps and
// allocation rules), the difference is spelled out below.

import type { AccountChain } from "../api/types";
import { arrivalShort, bridgeExitText } from "../lib/bridge";
import { type CSSProperties, type KeyboardEvent, type ReactNode, useEffect, useMemo, useState } from "react";
import { formatInt, formatShare, formatUnits, formatUtcDate, shareBasisPoints, shortId } from "../lib/format";
import { categoryName, categoryStyle, hopsBeyond } from "../lib/meaning";
import { isPlainContract, isBusyOnly, leadCategory } from "../lib/leadNames";
import { barCount, kindWords, ruleWords, sameplaceWords, shareTag, stepsText } from "../lib/panelWords";
import { stepOf,
  type MLead,
  type Trace,
  LABEL_PLACE_WORDS,
  RULE_NAMES,
  assetKey,
  certainPart,
  countedTwice,
  isAllocated,
  isAtStart,
  isCertain,
  labelPlace,
  labelRecord,
  leadName,
  severalStarts,
  traceLabels,
  saysConfidence,
} from "../lib/model";
import { AT_START_NAME, atStartText, historyLimit } from "../lib/meaning";
import { startsShort } from "../lib/starts";
import { continuationTrail, href, safeHref } from "../lib/route";
import { Amount, Basis, CautionTag, Meter, categoryColor } from "./bits";
import { Term } from "./Term";
import { useFindingDrag, useSavedTraceInCase } from "./FindingsTray";
import { leadDragged } from "../lib/findingDrop";
import { exactText } from "../lib/spoken";
import { useAdvanced } from "../lib/level";
import { ListingNotice } from "./LabelNotes";
import { type Outcome, storyAnswer, wayLabel, wayLeads } from "../lib/story";
import { plural } from "../lib/format";
import { readInPartLines } from "../lib/readInPart";

/** React keys for the small branches: a coin or address can be listed twice (reached on two
 * branches), so the position is part of the key; the list is never reordered in place. */
export function smallBranchKeys(list: { txid: string; vout: number | null; address: string | null }[]): string[] {
  return list.map((b, i) => `${i}:${b.txid}:${b.vout ?? b.address}`);
}

function LeadRow({
  trace,
  lead,
  index,
  selected,
  tabbable,
  onSelect,
  count,
}: {
  trace: Trace;
  lead: MLead;
  index: number;
  selected: boolean;
  /** The one row of the list reachable with Tab (arrow keys move within the list). */
  tabbable: boolean;
  onSelect: (i: number, moving?: boolean) => void;
  /** Standing for this many leads at one address (the amount is their total). */
  count?: number;
}) {
  const total = trace.shareBase;
  // Money counted at another start has an amount and no share (ADR-0095).
  const twice = isAtStart(lead);
  const pct = Math.min(100, Number(shareBasisPoints(lead.equiv, total)) / 100);
  const swapped = assetKey(lead.asset) !== assetKey(trace.seedAsset);
  // A stop at a labelled address wears its label's colour, as on the graph and in the Story's bar.
  const colour = lead.swapped
    ? categoryColor("swap_service")
    : lead.kind.kind === "at_rest"
      ? "var(--n-at_rest)"
      : lead.stopLabel
        ? labelColour(lead.stopLabel.category)
        : lead.kind.kind === "unexplored"
          ? "var(--n-unexplored)"
          : isPlainContract(lead)
            ? "var(--n-contract)"
            : isBusyOnly(lead)
              ? "var(--n-busy)"
            : lead.category === null && (lead.kind.kind === "mined" || lead.kind.kind === "burned")
              ? originColour(trace)
              : categoryColor(lead.category);
  const account = trace.chain !== "bitcoin";
  const advanced = useAdvanced();
  const dragProps = useFindingDrag();
  const savedTrace = useSavedTraceInCase();
  return (
    <li
      className="lead"
      role="option"
      {...dragProps(leadDragged(trace.chain, lead, index, savedTrace))}
      aria-selected={selected}
      // Named by what it shows (before: an aria-label read differently from the row's
      // words fails people using voice control): the name, the amount and share, and the marks
      // (kind, confidence, how it is known) all stand in the row as words.
      data-lead={index}
      tabIndex={tabbable ? 0 : -1}
      onClick={() => onSelect(index)}
      onKeyDown={(e) => {
        // A row holds no control; keys from anything inside are left alone.
        if (e.target !== e.currentTarget) return;
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelect(index);
        }
      }}
    >
      <div className="lead-top">
        <span className="lead-title">
          <span className="swatch" style={{ background: colour }} />
          {/* One run of words: the count stands after the name, never in a narrow column beside it. */}
          <span>
            {leadName(lead, advanced)}
            {count !== undefined && (
              <span className="muted small">
                {" "}
                · {sameplaceWords(trace, count, advanced)}, total
              </span>
            )}
          </span>
        </span>
      </div>
      {(lead.address || lead.txid) && (
        <div className="lead-where" title={lead.address ?? lead.txid ?? ""}>
          {lead.address ? shortId(lead.address, 12, 10) : `transaction ${shortId(lead.txid ?? "")}`}
        </div>
      )}
      <div className="lead-top">
        <Amount units={lead.amount} asset={lead.asset} />
        {!twice && <span className="muted small">{formatShare(lead.equiv, total)}</span>}
      </div>
      {swapped && (
        <div className="small muted">
          After a swap: stands for <Amount units={lead.equiv} asset={trace.seedAsset} /> of the traced amount
        </div>
      )}
      {!twice && (
        <div className="share" aria-hidden="true">
          <b style={{ width: `${Math.max(pct, 0.5)}%` }} />
        </div>
      )}
      <div className="lead-meta">
        <span>{kindWords(trace, lead, advanced)}</span>
        {lead.category && <span>{leadCategory(lead)}</span>}
        {lead.stopLabel && <span>Label: {categoryName(lead.stopLabel.category)}</span>}
        {saysConfidence(lead) && <Meter confidence={lead.confidence} />}
        {saysConfidence(lead) && <Basis claim={lead.claim} />}
        {isAllocated(trace, lead) && (
          <span
            className="tag-allocated"
            title={
              trace.chain === "bitcoin"
                ? `The traced funds were mixed with other funds in transaction ${lead.mixed_in}: this amount is their share in proportion to value (the pro-rata rule), not an on-chain fact.`
                : trace.rule === "poison"
                  ? "Poison rule: every payment made while traced funds were held counts as fully traced. This amount is an upper bound, not an on-chain fact."
                  : `The traced funds were mixed with other funds${lead.mixed_in ? ` (or swapped) in transaction ${lead.mixed_in}` : ""}: this amount is their share under the ${RULE_NAMES[trace.rule]} rule, not an on-chain fact.`
            }
          >
            {shareTag(trace, advanced)}
          </span>
        )}
        {lead.mixed_in && isCertain(lead) && (
          <span
            className="small muted"
            title={`Other funds reached the address (mixing point: transaction ${lead.mixed_in}), but too little to replace any of the traced funds (e.g. dust from a look-alike address): the amount is an on-chain fact under every rule.`}
          >
            fact whatever the rule
          </span>
        )}
        {certainPart(lead) !== null && (
          <span
            className="small muted"
            title="Whatever the allocation rule, at least this much of the amount is traced funds: the other funds the address held could not have covered more of it."
          >
            at least {formatUnits(certainPart(lead)!, lead.asset.decimals)} {lead.asset.symbol} certain
          </span>
        )}
        {/* Bitcoin hops are transactions, account hops are transfers. */}
        <span
          title={`${account ? "Transfers between the start of the trace and this place" : "Transactions between the start of the trace and this place"}${hopsBeyond(lead.hops, trace.config.maxHops)}`}
        >
          {stepsText(lead.hops, trace.config.maxHops, advanced)}
        </span>
        {lead.first_time !== null && <span>{formatUtcDate(lead.first_time)}</span>}
      </div>
      {(lead.bridgeExits ?? []).map((e, k) => {
        const x = bridgeExitText(e);
        const a = e.arrival?.status === "arrived" ? e.arrival : null;
        return (
          <div key={k} className="lead-bridge small" title={x.details.join("\n")}>
            <span className="muted">{x.kind}: </span>
            <span>{x.headline}</span>
            {x.arrival && (
              <div className={a ? undefined : "muted"} title={x.arrival}>
                {arrivalShort(e.arrival)}
              </div>
            )}
            {/* "Continue on …" is in the lead's details, not in the row: a link inside an option
                is not allowed in a listbox. */}
          </div>
        );
      })}
    </li>
  );
}

/** Something that can be grouped: a lead (Bitcoin view or model) with its amount. */
interface Groupable<A> {
  title: string;
  address: { value: string } | string | null;
  amount: A;
  asset?: { contract: string | null };
}

/** Leads with the same outcome at the same address (coins of one wallet stopped at the hop
 * limit, say): one row with the total, its members listed on request. Account leads are also
 * kept apart by asset (an exchange reached in ETH and in USDT is two rows). */
export interface LeadGroup<L, A> {
  key: string;
  members: { lead: L; index: number }[];
  amount: A;
}

export function groupLeads<A extends number | bigint, L extends Groupable<A>>(list: { lead: L; index: number }[]): LeadGroup<L, A>[] {
  const by = new Map<string, LeadGroup<L, A>>();
  const out: LeadGroup<L, A>[] = [];
  for (const x of list) {
    const a = x.lead.address;
    const where = a === null ? null : typeof a === "string" ? a : a.value;
    const key = where ? `${x.lead.title}|${where}|${x.lead.asset?.contract ?? ""}` : `#${x.index}`;
    let g = by.get(key);
    if (!g) {
      g = { key, members: [], amount: (typeof x.lead.amount === "bigint" ? 0n : 0) as A };
      by.set(key, g);
      out.push(g);
    }
    g.members.push(x);
    g.amount = ((g.amount as number) + (x.lead.amount as number)) as A;
  }
  return out;
}

function LeadList({
  trace,
  groups,
  label,
  selectedLead,
  onSelect,
  onClear,
  style,
}: {
  trace: Trace;
  groups: LeadGroup<MLead, bigint>[];
  label: string;
  selectedLead: number | null;
  onSelect: (i: number, moving?: boolean) => void;
  onClear?: () => void;
  style?: CSSProperties;
}) {
  const all = groups.flatMap((g) => g.members);
  const selectedHere = all.some((x) => x.index === selectedLead);
  let first = true;
  const tab = (i: number) => {
    const t = selectedHere ? selectedLead === i : first;
    first = false;
    return t;
  };
  return (
    <ul className="leads" role="listbox" aria-label={label} style={style} onKeyDown={listKeys(onSelect, onClear)}>
      {groups.map((g) => {
        if (g.members.length === 1) {
          const { lead, index } = g.members[0]!;
          return (
            <LeadRow
              key={index}
              trace={trace}
              lead={lead}
              index={index}
              selected={selectedLead === index}
              tabbable={tab(index)}
              onSelect={onSelect}
            />
          );
        }
        // The group row stands for its largest member; the members open under it while the
        // group's row or one of them is chosen. No button in the list: only options belong in a
        // listbox.
        const head = g.members.reduce((a, b) => (b.lead.equiv > a.lead.equiv ? b : a));
        const equiv = g.members.reduce((s, x) => s + x.lead.equiv, 0n);
        const expanded = g.members.some((x) => x.index === selectedLead);
        return (
          <li key={g.key} className="lead-group" role="presentation">
            <ul role="presentation">
              <LeadRow
                trace={trace}
                lead={{ ...head.lead, amount: g.amount, equiv }}
                index={head.index}
                selected={selectedLead === head.index}
                tabbable={tab(head.index)}
                onSelect={onSelect}
                count={g.members.length}
              />
            </ul>
            {expanded && (
              <ul role="presentation" className="group-members">
                {g.members.map(({ lead, index }) => (
                  <LeadRow
                    key={index}
                    trace={trace}
                    lead={lead}
                    index={index}
                    selected={selectedLead === index}
                    tabbable={false}
                    onSelect={onSelect}
                  />
                ))}
              </ul>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** One slice of the result: a bar of the Story's answer (the same groups, words and shares; one
 * taxonomy on the screen), or the small branches and fees. */
interface Bucket {
  key: string;
  name: string;
  colour: string;
  /** Seed equivalent. */
  amount: bigint;
  leads: readonly number[];
}

/** Where money was made: mined, or issued on an account chain. One colour in lists, bars and views. */
const originColour = (t: Trace) => (t.chain === "bitcoin" ? "var(--n-mining)" : "var(--n-origin)");

/** A bar's colour: its label's where it is a stop at a labelled address, its category's where
 * the bar is one category, else its group's. The words beside it always say what it is. */
export function labelColour(category: MLead["category"]): string {
  // A label that names no kind of service (a forfeiture case, a person) takes the label's own
  // colour: a plain address's grey beside "not followed" read as one bar.
  return category !== null && categoryStyle(category) === null ? "var(--n-labelled)" : categoryColor(category);
}

export function outcomeColour(t: Trace, o: Outcome): string {
  if (o.named) return labelColour(o.named.category);
  switch (o.group) {
    case "held":
      return "var(--n-at_rest)";
    case "swapped":
      return categoryColor("swap_service");
    case "open":
    case "past_chain":
      return "var(--n-unexplored)";
    case "exchange":
      return categoryColor("exchange");
    case "mixer":
      return categoryColor("mixer");
    case "origin":
      return originColour(t);
    // A contract, a wallet nobody has named and a likely service each have their own colour.
    case "contract":
      return "var(--n-contract)";
    case "busy":
    case "batches":
      return "var(--n-busy)";
    case "flagged":
    case "service": {
      const cats = new Set(o.leads.map((i) => t.leads[i]!.category ?? "unknown_service"));
      return cats.size === 1 ? categoryColor([...cats][0]!) : categoryColor(o.group === "flagged" ? "scam" : "unknown_service");
    }
  }
}

/** The filter of the address the answer opens with: the places whose route goes through it. */
const WAY = "way";

/** Which bar each lead is in. */
function bucketKeys(t: Trace): Map<number, string> {
  const m = new Map<number, string>();
  for (const o of storyAnswer(t).outcomes) for (const i of o.leads) m.set(i, o.key);
  return m;
}

function buckets(t: Trace): Bucket[] {
  const list: Bucket[] = storyAnswer(t).outcomes.map((o) => ({ key: o.key, name: o.label, colour: outcomeColour(t, o), amount: o.equiv, leads: o.leads }));
  if (t.belowThreshold > 0n)
    list.push({
      key: "small",
      name: "Small branches not followed",
      colour: "repeating-linear-gradient(135deg, var(--rule) 0 3px, var(--surface-2) 3px 6px)",
      amount: t.belowThreshold,
      leads: [],
    });
  if (t.fees > 0n) list.push({ key: "fees", name: "Fees", colour: "var(--rule)", amount: t.fees, leads: [] });
  return list;
}

/** The traced amount as one bar, a part for each bar of the answer in its colour: a picture of what the lines
 * under it say in words. */
export function ShareBar({ trace }: { trace: Trace }) {
  const total = trace.shareBase;
  return (
    <div className="exposure-bar" aria-hidden="true">
      {buckets(trace).map((b) => (
        <span
          key={b.key}
          title={`${b.name}: ${formatShare(b.amount, total)}`}
          style={{
            // Tiny parts stay visible; the bar as a whole never exceeds its width.
            flex: `${Math.max(Number(shareBasisPoints(b.amount, total)), 60)} 1 0`,
            background: b.colour,
          }}
        />
      ))}
    </div>
  );
}

/** Where the traced amount went, by kind of endpoint, at a glance; rows filter the leads. */
function Exposure({
  trace,
  filter,
  onFilter,
  onLowerMinimum,
}: {
  trace: Trace;
  filter: string | null;
  onFilter: (key: string | null) => void;
  onLowerMinimum?: () => void;
}) {
  const total = trace.shareBase;
  const list = buckets(trace);
  // The address the answer opens with has the first row here too; the bar itself adds up the ends.
  const way = useMemo(() => storyAnswer(trace).way, [trace]);
  const advanced = useAdvanced();
  return (
    <section aria-label="Summary" className="exposure">
      <ShareBar trace={trace} />
      {way && (
        <>
          <ul className="exposure-list">
            <li>
              <button type="button" className="exposure-row" aria-pressed={filter === WAY} title="Show only the places reached through it" onClick={() => onFilter(filter === WAY ? null : WAY)}>
                <span className="swatch" style={{ background: labelColour(way.category) }} />
                <span className="exposure-name">{wayLabel(way)}</span>
                <span className="exposure-amount">
                  <Amount units={way.equiv} asset={trace.seedAsset} />
                </span>
                <span className="muted small exposure-share">{formatShare(way.equiv, total)}</span>
              </button>
            </li>
          </ul>
          <p className="small muted story-stopped-at">Where the trace stopped:</p>
        </>
      )}
      <ul className="exposure-list">
        {list.map((b) => (
          <li key={b.key}>
            <button
              type="button"
              className="exposure-row"
              aria-pressed={filter === b.key}
              disabled={b.key === "fees" || b.key === "small"}
              title={
                b.key === "fees"
                  ? "Paid as transaction fees (and, on Bitcoin, the few satoshis rounding leaves)"
                  : b.key === "small"
                    ? `Branches under the minimum of ${exactText(trace, trace.minAmount, trace.seedAsset)} were not followed`
                    : "Show only these"
              }
              onClick={() => onFilter(filter === b.key ? null : b.key)}
            >
              <span className="swatch" style={{ background: b.colour }} />
              <span className="exposure-name">
                {b.name}
                {b.leads.length > 0 && <span className="muted small"> · {barCount(trace, b.leads, advanced)}</span>}
              </span>
              <span className="exposure-amount">
                <Amount units={b.amount} asset={trace.seedAsset} />
              </span>
              <span className="muted small exposure-share">{formatShare(b.amount, total)}</span>
            </button>
          </li>
        ))}
      </ul>
      {trace.chain !== "bitcoin" && trace.leads.some((l) => assetKey(l.asset) !== assetKey(trace.seedAsset)) && (
        <p className="small muted">
          Amounts here are in {trace.seedAsset.symbol}: what was reached after a swap counts with the share of the traced{" "}
          {trace.seedAsset.symbol} it stands for.
        </p>
      )}
      <PassedThrough trace={trace} />
      <SmallBranches trace={trace} />
      {onLowerMinimum && Number(shareBasisPoints(trace.belowThreshold, total)) >= SMALL_BRANCHES_WARN_BP && (
        <p className="callout small">
          {formatShare(trace.belowThreshold, total)} of the traced amount went into branches smaller than{" "}
          <Amount units={trace.minAmount} asset={trace.seedAsset} />, which were not followed.{" "}
          <button type="button" className="btn subtle" onClick={onLowerMinimum}>
            Follow smaller branches
          </button>
        </p>
      )}
    </section>
  );
}

/** Labelled addresses the funds went through (the trace went on): indirect exposure, with
 * the traced amount that passed there. Names come from third-party labels. */
function PassedThrough({ trace }: { trace: Trace }) {
  const all = trace.labelsSeen
    .map((l) => {
      // An address can be drawn once per asset (account chains): add them up.
      const nodes = trace.graph.nodes.filter((x) => x.address === l.address);
      const amount = nodes.reduce((s, n) => s + (n.equivIn > n.equivOut ? n.equivIn : n.equivOut), 0n);
      return { l, amount, place: labelPlace(trace, l.address) };
    })
    .filter((x) => x.amount > 0n)
    .sort((a, b) => (b.amount > a.amount ? 1 : b.amount < a.amount ? -1 : 0));
  // Only addresses the trace went on past (ADR-0080): an end is in the leads above, and an
  // address it only looked up is not on the route.
  const rows = all.filter((x) => x.place === "past");
  const forward = trace.direction === "forward";
  const list = (xs: typeof all) =>
    xs
      .slice(0, 2)
      .map((x) => x.l.entity)
      .join(", ");
  const sanctionedPast = rows.filter((x) => x.l.category === "sanctioned");
  const sanctionedEnd = all.filter((x) => x.place === "end" && x.l.category === "sanctioned");
  const sanctioned = [...sanctionedPast, ...sanctionedEnd];
  if (rows.length === 0 && sanctioned.length === 0) return null;
  return (
    <div className="passed-through">
      {sanctionedPast.length > 0 && (
        <p className="callout small" role="note">
          Sanctions exposure: the funds {forward ? "passed through" : "came through"}{" "}
          {sanctionedPast.length === 1 ? "an address" : `${sanctionedPast.length} addresses`} on a sanctions list ({list(sanctionedPast)}). The
          trace followed the funds on through them; dealing with these addresses may be prohibited.
        </p>
      )}
      {sanctionedEnd.length > 0 && (
        <p className="callout small" role="note">
          Sanctions exposure: the funds {forward ? "reached" : "came from"}{" "}
          {sanctionedEnd.length === 1 ? "an address" : `${sanctionedEnd.length} addresses`} on a sanctions list ({list(sanctionedEnd)}). The
          trace stopped there; dealing with these addresses may be prohibited.
        </p>
      )}
      {sanctioned.length > 0 && <ListingNotice trace={trace} addresses={sanctioned.map((x) => x.l.address)} />}
      {/* One line until opened (ADR-0055); a sanctions list on the way is said above it. */}
      {rows.length > 0 && (
      <details className="fold">
      <summary>
        {trace.direction === "forward" ? "Passed through" : "Came through"} {rows.length === 1 ? "1 labelled address" : `${rows.length} labelled addresses`}
      </summary>
      <ul className="exposure-list">
        {rows.slice(0, 5).map(({ l, amount }) => (
          <li key={l.address} className="exposure-row static" title={l.address}>
            <span className="swatch" style={{ background: categoryColor(l.category) }} />
            <span className="exposure-name">
              {l.entity || categoryName(l.category)}
              <span className="muted small"> · {categoryName(l.category)}</span> <Basis claim={l.claim} />
            </span>
            <span className="exposure-amount">
              <Amount units={amount} asset={trace.seedAsset} />
            </span>
            <span className="muted small exposure-share">{formatShare(amount, trace.shareBase)}</span>
          </li>
        ))}
      </ul>
      </details>
      )}
    </div>
  );
}

/** How many small branches are listed before the rest is asked for. */
const SMALL_SHOWN = 10;

/** The largest branches under the minimum. Bitcoin: each coin with a link to trace it on its
 * own. Account chains: listed with their transaction; no link, because the report does not
 * say whether a small branch was already mixed (a new trace could then show an allocation as
 * an on-chain fact). */
function SmallBranches({ trace }: { trace: Trace }) {
  const [opened, setOpened] = useState(false);
  const advanced = useAdvanced();
  const account = trace.chain !== "bitcoin";
  const [all, setAll] = useState(false);
  // Largest first, by what each stands for of the traced amount.
  const list = trace.smallBranches.filter((b) => account || b.vout !== null).sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  if (list.length === 0) return null;
  const keys = smallBranchKeys(list);
  const inSeedAsset = list.filter((b) => assetKey(b.asset) === assetKey(trace.seedAsset));
  const listed = inSeedAsset.reduce((s, b) => s + b.amount, 0n);
  return (
    // The list is drawn once opened: a large trace has hundreds of small branches, each a
    // link, and none of them is any use folded away (356 clickable things).
    <details className="small-branches" onToggle={(e) => setOpened((o) => o || e.currentTarget.open)}>
      <summary className="small">
        {inSeedAsset.length === list.length && listed < trace.belowThreshold
          ? `The ${list.length} largest small branches (${formatShare(listed, trace.belowThreshold)} of their amount)`
          : `Small branches (${list.length})`}
      </summary>
      {opened && (
      <ul className="evidence">
        {(all ? list : list.slice(0, SMALL_SHOWN)).map((b, i) => (
          <li key={keys[i]}>
            <Amount units={b.amount} asset={b.asset} />{" "}
            <span className="muted small">
              {b.address ? shortId(b.address) : `${shortId(b.txid)}:${b.vout}`} · {advanced ? "hop" : "step"} {stepOf(trace, b.hop)}
              {b.hop > trace.config.maxHops && <span title={hopsBeyond(b.hop, trace.config.maxHops).trim()}> (peel steps not counted)</span>}
            </span>{" "}
            {trace.source.kind === "bitcoin" ? (
              <a
                className="small"
                href={href({
                  page: "trace",
                  params: {
                    txid: b.txid,
                    vout: b.vout!,
                    direction: trace.direction,
                    share: Number(b.amount),
                    mixed: b.mixed_in ?? undefined,
                    from: continuationTrail(trace.source.view.report),
                    run: true,
                  },
                })}
              >
                Trace
              </a>
            ) : (
              <a className="small mono" href={safeHref(href({ page: "atx", chain: trace.chain as AccountChain, hash: b.txid }))}>
                {shortId(b.txid)}
              </a>
            )}
          </li>
        ))}
      </ul>
      )}
      {opened && !all && list.length > SMALL_SHOWN && (
        <button type="button" className="linklike small" onClick={() => setAll(true)}>
          Show the {formatInt(list.length - SMALL_SHOWN)} smaller ones too
        </button>
      )}
      {account && (
        <p className="small muted">
          To follow one of these, open its transaction and trace that transfer. Whether it was already mixed with other
          funds is not recorded for small branches, so check the earlier trace before relying on its amounts.
        </p>
      )}
    </details>
  );
}

/** Above this share of the seed in unfollowed small branches, offer a re-run with a lower minimum. */
const SMALL_BRANCHES_WARN_BP = 500;

/** Arrow keys, Home and End move through a list of leads and select (one Tab stop). */
function listKeys(onSelect: (i: number, moving?: boolean) => void, onClear?: () => void) {
  return (e: KeyboardEvent<HTMLUListElement>) => {
    if (e.key === "Escape" && onClear) {
      e.preventDefault();
      onClear();
      return;
    }
    const items = [...e.currentTarget.querySelectorAll<HTMLLIElement>("li[data-lead]")];
    const at = items.indexOf(document.activeElement as HTMLLIElement);
    const to =
      e.key === "ArrowDown" ? at + 1 : e.key === "ArrowUp" ? at - 1 : e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : null;
    if (to === null || items.length === 0) return;
    e.preventDefault();
    const next = items[Math.max(0, Math.min(items.length - 1, to))]!;
    next.focus();
    onSelect(Number(next.dataset.lead), true);
  };
}

/** Leads + fees + small branches = the traced amount (seed equivalents for account chains). */
function Accounting({ trace }: { trace: Trace }) {
  const advanced = useAdvanced();
  const forward = trace.direction === "forward";
  // What one start paid into another is its own line: it is in the traced amount (the starts
  // added up) and in no end (ADR-0095).
  const twice = countedTwice(trace);
  const leadsTotal = trace.leads.reduce((s, l) => (isAtStart(l) ? s : s + l.equiv), 0n);
  const sum = leadsTotal + twice + trace.fees + trace.belowThreshold - trace.overAllocated;
  const a = trace.seedAsset;
  const account = trace.chain !== "bitcoin";
  const poison = account && trace.rule === "poison";
  return (
    <section className="accounting" aria-label="Accounting">
      <div className="row">
        <span>
          {advanced ? <Term id="lead">Leads</Term> : forward ? "Where it went" : "Where it came from"}
        </span>
        <Amount units={leadsTotal} asset={a} />
      </div>
      <div className="row">
        <span>Fees</span>
        <Amount units={trace.fees} asset={a} />
      </div>
      <div className="row">
        <span>
          <Term id="small-branches">Small branches</Term> not followed
        </span>
        <Amount units={trace.belowThreshold} asset={a} />
      </div>
      {trace.overAllocated > 0n && (
        <div className="row" title="A branch already followed got slightly less on a later replay of its address; the difference is counted twice above and taken off here">
          <span>Counted twice (replay corrections)</span>
          <Amount units={-trace.overAllocated} asset={a} />
        </div>
      )}
      {twice > 0n && (
        <div className="row" title="Money one start paid into a payment that is itself another start: in the sum of the starts twice, in the ends once">
          <span>{AT_START_NAME}</span>
          <Amount units={twice} asset={a} />
        </div>
      )}
      <div className="row total">
        <span>
          <Term id="traced-amount">Traced amount</Term>
          {twice > 0n ? " (the starts added up)" : ""}
        </span>
        <Amount units={sum} asset={a} />
      </div>
      <details className="fold">
        <summary>How this adds up</summary>
      {account ? (
          <p className="muted small">
            In {a.symbol}
            {trace.leads.some((l) => assetKey(l.asset) !== assetKey(a)) ? " equivalents: what was reached after a swap counts with the share of the traced amount it stands for" : ""}
            . Fees are the traced part of the fees paid on the way.{" "}
            {poison
              ? "Under the Poison rule these amounts are upper bounds (every payment made while traced funds were held counts in full): their totals in each asset can exceed the traced amount. This line splits the traced amount over them so it still adds up."
              : `Where traced funds were mixed with other funds, amounts follow the ${RULE_NAMES[trace.rule]} rule.`}
          </p>
        ) : (
          <p className="muted small">
            Every satoshi is accounted for. Mixed funds are split in proportion to value{advanced ? " (pro-rata)" : ""}, rounded down; the few satoshis
            rounding leaves are counted with fees.
          </p>
        )}
      </details>
    </section>
  );
}

export function LeadsPanel({
  trace,
  selectedLead,
  onSelectLead,
  onClearLead,
  onGoToStart,
  onLowerMinimum,
}: {
  trace: Trace;
  selectedLead: number | null;
  /** `moving`: the arrow keys go through the list; else the lead was pressed. */
  onSelectLead: (i: number, moving?: boolean) => void;
  /** Esc in the list: no lead selected. */
  onClearLead?: () => void;
  /** Show the start of the trace on the graph. */
  onGoToStart?: () => void;
  /** Trace again with a lower minimum branch size. */
  onLowerMinimum?: () => void;
}) {
  const t = trace;
  const [showOpen, setShowOpen] = useState(false);
  const [filter, setFilter] = useState<string | null>(null);
  useEffect(() => setFilter(null), [t]);
  // Recomputed only when the leads shown change (a group's opened members stay open).
  const { found, open, twice } = useMemo(() => {
    const keys = bucketKeys(t);
    const way = filter === WAY ? storyAnswer(t).way : null;
    const through = new Set(way ? wayLeads(t, way) : []);
    const indexed = t.leads.map((lead, index) => ({ lead, index })).filter((x) => filter === null || (filter === WAY ? through.has(x.index) : keys.get(x.index) === filter));
    // A stop at a labelled address is listed with what the trace found, under the name the
    // Story gives it; "Not followed" holds the stops no label names.
    const stopped = (l: MLead) => l.kind.kind === "unexplored" && !l.stopLabel;
    return {
      found: indexed.filter((x) => !stopped(x.lead) && !isAtStart(x.lead)),
      open: indexed.filter((x) => stopped(x.lead) && !isAtStart(x.lead)),
      // Several starts (ADR-0095): money one start paid into another, never "not followed".
      twice: t.leads.map((lead, index) => ({ lead, index })).filter((x) => isAtStart(x.lead)),
    };
  }, [t, filter]);
  const twiceTotal = countedTwice(t);
  const [showTwice, setShowTwice] = useState(false);
  useEffect(() => {
    if (selectedLead !== null && t.leads[selectedLead] && isAtStart(t.leads[selectedLead]!)) setShowTwice(true);
  }, [selectedLead, t.leads]);
  const openTotal = open.reduce((s, x) => s + x.lead.equiv, 0n);
  const foundGroups = useMemo(() => groupLeads<bigint, MLead>(found), [found]);
  const openGroups = useMemo(() => groupLeads<bigint, MLead>(open), [open]);
  // With no endpoint reached, the branches not followed are the result: show them.
  useEffect(() => setShowOpen(found.length === 0), [t, found.length]);
  useEffect(() => {
    if (filter === "open" || filter === WAY) setShowOpen(true);
  }, [filter]);
  // Keep a selected branch visible.
  useEffect(() => {
    const l = selectedLead !== null ? t.leads[selectedLead] : undefined;
    if (l && l.kind.kind === "unexplored" && !l.stopLabel && !isAtStart(l)) setShowOpen(true);
  }, [selectedLead, t.leads]);
  const forward = t.direction === "forward";
  const account = t.chain !== "bitcoin";
  const several = severalStarts(t);
  // The start in one short line: a trace from several names the first and how many more.
  const seedShort = several
    ? startsShort(shortId(t.starts[0]!.txid, 8, 6), t.starts.length - 1)
    : t.seed.length > 28
      ? `${t.seed.slice(0, 12)}…${t.seed.slice(-12)}`
      : t.seed;
  const btc = t.source.kind === "bitcoin" ? t.source.view.report : null;
  const met = useMemo(() => traceLabels(t), [t]);
  const acct = t.source.kind === "account" ? t.source.view.report : null;
  // "What the trace read" opens by itself when a limit or a failed check changed the result.
  const readOpen = btc
    ? btc.stats.budget_exhausted ||
      (btc.stats.address_checks_failed ?? 0) > 0 ||
      (btc.stats.address_checks_skipped ?? 0) > 0 ||
      (btc.stats.start_input_checks_failed ?? 0) > 0
    : acct
      ? acct.stats.budget_exhausted || acct.stats.shortfalls > 0 || (acct.stats.unlisted_placed ?? 0) > 0
      : false;
  // At the Standard level the accounting and the record of what was
  // read are one line until opened (the summary above already gives fees and small branches);
  // the Advanced level lists them as before.
  const advanced = useAdvanced();
  const rule = ruleWords(t, advanced);
  // A function, not a component: what it wraps keeps its state when the panel draws again.
  const more = (children: ReactNode) =>
    advanced ? (
      children
    ) : (
      <details className="fold more-fold" open={readOpen}>
        <summary>How it adds up, and what the trace read</summary>
        <div className="more-fold-body">{children}</div>
      </details>
    );

  return (
    <>
      <section aria-label="Traced amount">
        <p className="muted small">
          <Term id="direction">{forward ? "Traced forward" : "Traced back"}</Term> from
        </p>
        <p className="summary-amount">
          <Amount units={t.seedAmount} asset={t.seedAsset} />
        </p>
        {t.config.seedShare !== null &&
          (btc ? (
            <p className="small">
              of <Amount units={btc.seed_outputs.reduce((s, o) => s + BigInt(o.amount), 0n)} asset={t.seedAsset} /> in this
              output: continued from an earlier trace, following only its share. Percentages below are of this amount, not
              of the earlier trace's.
            </p>
          ) : (
            <p className="small">
              Continued from an earlier trace, following only its share of this transfer. Percentages below are of this
              amount, not of the earlier trace's.
            </p>
          ))}
        {several && (
          <p className="small">
            {t.starts.length} payments together.
            {twiceTotal > 0n && (
              <>
                {" "}
                <Amount units={twiceTotal} asset={t.seedAsset} /> of it passed from one start into another and is counted once:
                percentages below are of <Amount units={t.shareBase} asset={t.seedAsset} />.
              </>
            )}
          </p>
        )}
        {onGoToStart ? (
          <button type="button" className="linklike small mono nowrap" title={`${t.seed}: show on the graph`} onClick={onGoToStart}>
            {seedShort}
          </button>
        ) : (
          <p className="muted small mono nowrap" title={t.seed}>
            {seedShort}
          </p>
        )}
        {account && rule && (
          <p className="small muted">
            <Term id="allocation">{rule.term}</Term>: <strong>{rule.rule}</strong>
          </p>
        )}
      </section>

      {account && t.rule === "poison" && (
        <p className="upper-bound" role="note">
          <strong>Upper bound.</strong> Under the <Term id="allocation">Poison rule</Term> every payment made while traced funds were held counts as
          fully traced, so the amounts below can add up to more than the traced amount. Use this to find every place the
          funds could have gone, not to state how much went there.
        </p>
      )}

      <Exposure trace={t} filter={filter} onFilter={setFilter} onLowerMinimum={onLowerMinimum} />

      <section aria-label={advanced ? "Leads" : "Places"}>
        <h2 style={{ marginBottom: 8 }}>{!forward ? "Where the funds came from" : trace.leads.every((l) => l.kind.kind === "unexplored") ? "Where the trace stopped" : "Where the funds ended up"}</h2>
        {filter !== null && (
          <p className="small">
            Showing one kind only.{" "}
            <button type="button" className="btn subtle" onClick={() => setFilter(null)}>
              Show all
            </button>
          </p>
        )}
        {found.length === 0 && filter === null && open.length > 0 && (
          <p className="muted small">{open.every((x) => x.lead.kind.kind === "unexplored" && historyLimit(x.lead.kind.stop) !== null) ? "The trace stopped at an address with more movements than it reads." : "No end reached within the limits: raise them, or continue a branch below."}</p>
        )}
        {filter === null && found.length > 0 && found.every((x) => x.lead.stopLabel) && (
          // Said beside a stop at a labelled address (one name for one end): where the trace
          // stopped, and that by its rules this is not an end.
          <p className="muted small">
            The trace stopped at {found.length === 1 ? "an address a label names" : "addresses labels name"} before its limits let it go
            on: not an end by the trace's rules. Raise the limits, or trace onward from there.
          </p>
        )}
        {t.leads.length === 0 && (
          <p className="muted small">
            Nothing to follow: all of the traced amount went to fees or to branches smaller than the minimum of{" "}
            <Amount units={t.minAmount} asset={t.seedAsset} /> (see the accounting below). Lower the minimum under "Limits
            and options" to follow small amounts.
          </p>
        )}
        <LeadList
          trace={t}
          groups={foundGroups}
          label={advanced ? "Leads" : "Places"}
          selectedLead={selectedLead}
          onSelect={onSelectLead}
          onClear={onClearLead}
        />
      </section>

      {open.length > 0 && (
        <section aria-label="Not followed">
          <button type="button" className="btn group-toggle" aria-expanded={showOpen} onClick={() => setShowOpen((v) => !v)}>
            <span>
              Not followed: {advanced ? plural(open.length, "branch", "branches") : plural(openGroups.length, "place")}
              {advanced && openGroups.length < open.length && ` at ${plural(openGroups.length, "place")}`}
            </span>
            <span>
              <Amount units={openTotal} asset={t.seedAsset} />{" "}
              <span className="muted small">{formatShare(openTotal, t.shareBase)}</span>
            </span>
          </button>
          {showOpen && (
            <LeadList
              trace={t}
              groups={openGroups}
              label="Branches not followed"
              selectedLead={selectedLead}
              onSelect={onSelectLead}
              onClear={onClearLead}
              style={{ marginTop: 6 }}
            />
          )}
        </section>
      )}

      {twice.length > 0 && (
        <section aria-label={AT_START_NAME}>
          <button type="button" className="btn group-toggle" aria-expanded={showTwice} onClick={() => setShowTwice((v) => !v)}>
            <span>
              {AT_START_NAME}: {plural(twice.length, "payment")}
            </span>
            <span>
              <Amount units={twiceTotal} asset={t.seedAsset} />
            </span>
          </button>
          {showTwice && (
            <>
              <p className="muted small" style={{ marginTop: 6 }}>
                {atStartText(t.direction)}
              </p>
              <LeadList
                trace={t}
                groups={twice.map((x) => ({ key: `#${x.index}`, members: [x], amount: x.lead.amount }))}
                label={AT_START_NAME}
                selectedLead={selectedLead}
                onSelect={onSelectLead}
                onClear={onClearLead}
                style={{ marginTop: 6 }}
              />
            </>
          )}
        </section>
      )}

      {more(
      <>
      <Accounting trace={t} />

      {met.length > 0 && (
        <section aria-label="Labelled addresses the trace met">
          <details className="fold">
          {/* No button inside the line that opens the fold: the word's meaning is inside. */}
          <summary>Labelled addresses the trace met ({met.length})</summary>
          <p className="muted small" style={{ marginBottom: 6 }}>
            Each says where the trace met it. <Term id="passed-through">Passed through</Term>: the trace went on past these. Wallets of
            perpetrators and individuals are followed through, and other labels here were too weak to stop it.
          </p>
          <ul className="leads">
            {met.map((l) => {
              // The label's own record, with its caution (ADR-0083).
              const record = labelRecord(t, l.address, l.claim);
              return (
                <li key={`${l.address} ${l.claim.kind === "attribution" ? l.claim.source : ""}`} className="small">
                  <span className="mono">{l.address}</span>
                  <br />
                  {l.entity} ({categoryName(l.category)}) <Basis claim={l.claim} />
                  <span className="muted"> · {LABEL_PLACE_WORDS[labelPlace(t, l.address)]}</span>
                  {record && <CautionTag label={record} />}
                </li>
              );
            })}
          </ul>
          </details>
        </section>
      )}

      {/* What the trace read: one line until opened, open already when a limit or a failed
          check changed the result. */}
      {btc && (
        <details className="fold" open={readOpen}>
        <summary>What the trace read</summary>
        <p className="muted small">
          Examined {btc.stats.txs_examined} transaction{btc.stats.txs_examined === 1 ? "" : "s"} and checked {btc.stats.addresses_checked} address{btc.stats.addresses_checked === 1 ? "" : "es"}.
          {btc.stats.budget_exhausted && " The transaction budget ran out; raise it to go further."}
          {(btc.stats.address_checks_failed ?? 0) > 0 &&
            ` ${btc.stats.address_checks_failed} address check${btc.stats.address_checks_failed === 1 ? "" : "s"} failed (data source error): those branches are listed as not followed; try again later.`}
          {(btc.stats.address_checks_skipped ?? 0) > 0 &&
            ` ${btc.stats.address_checks_skipped} address check${btc.stats.address_checks_skipped === 1 ? " was" : "s were"} skipped (their budget was used up): only labels were used there.`}
          {(btc.stats.start_input_checks_failed ?? 0) > 0 &&
            ` At the start, the inputs of ${btc.stats.start_input_checks_failed} transaction${btc.stats.start_input_checks_failed === 1 ? "" : "s"} could not all be checked (age, CoinJoin origin, funders): followed anyway, since nothing at the start is a service stop; the edge's note says what could not be checked.`}
        </p>
        </details>
      )}
      {acct && (
        <details className="fold" open={readOpen}>
        <summary>What the trace read</summary>
        <p className="muted small">
          Read the histories of {acct.stats.histories} address{acct.stats.histories === 1 ? "" : "es"} ({acct.stats.requests}{" "}
          request{acct.stats.requests === 1 ? "" : "s"}) and checked {acct.stats.addresses_checked} address{acct.stats.addresses_checked === 1 ? "" : "es"}
          {acct.stats.swaps > 0 ? `; ${acct.stats.swaps} swap${acct.stats.swaps === 1 ? "" : "s"} decoded` : ""}.
          {acct.stats.budget_exhausted && " The address budget ran out; raise “Max addresses” to go further."}
          {acct.stats.shortfalls > 0 &&
            ` ${acct.stats.shortfalls} time${acct.stats.shortfalls === 1 ? "" : "s"} an address paid out more than its history shows it received (rewards, withdrawals or other credits that are not transfers): those amounts count as other funds, and amounts from there are allocations.`}
          {(acct.stats.unlisted_placed ?? 0) > 0 &&
            ` At ${acct.stats.unlisted_placed} address${acct.stats.unlisted_placed === 1 ? "" : "es"}, ether the data source does not list (paid by contracts) was placed by the address's balance at blocks: ${forward ? "what is not traced funds counts as other funds there." : "what the traced funds took from it ends there, since who paid it is not listed."}`}
          {readInPartLines(t).map((line) => ` ${line}`)}
        </p>
        </details>
      )}
      </>,
      )}
    </>
  );
}
