// Small building blocks used everywhere: amounts, trust markers, ids, errors.

import { useCallback, useEffect, useRef, useState } from "react";
import type { Claim, CompanyLinkView, Confidence, EntityCategory, LabelView } from "../api/types";
import { ApiError } from "../api/client";
import { btcParts, shortId, tokenSymbol, unitsParts } from "../lib/format";
import { safeHref } from "../lib/route";
import { messageParts, shortMessage } from "../lib/errorText";
import {
  CONFIDENCE_MEANING,
  CONFIDENCE_NAMES,
  CONFIDENCE_RANK,
  categoryName,
  categoryStyle,
  describeClaim,
} from "../lib/meaning";
import { categoryGlyph } from "../lib/glyphs";
import { basisTag, labelCaution, labelTooltip, shortCaution } from "../lib/labelBasis";
import { Term } from "./Term";
import { KeySetup } from "./KeySetup";
import { isKeyRequired, onKeysChanged } from "../lib/keys";

/** A BTC amount from sats; trailing zeros to 8 decimals shown faint. */
export function Btc({ sats, unit = true, signed = false }: { sats: number; unit?: boolean; signed?: boolean }) {
  const p = btcParts(sats);
  const cls = signed ? (sats > 0 ? "btc pos" : sats < 0 ? "btc neg" : "btc") : "btc";
  return (
    <span className={cls}>
      {signed && sats > 0 ? "+" : ""}
      {p.sign}
      {p.whole}.{p.decimals}
      <span className="zeros">{p.zeros}</span>
      {unit && <> <span className="unit">BTC</span></>}
    </span>
  );
}

/**
 * An amount of any asset from base units (a decimal string for wei): exact, grouped, every
 * significant decimal. For assets with up to 8 decimals the trailing zeros are shown faint
 * (as for BTC), so amounts line up. For assets with more (ether's 18), the first six decimals
 * are shown and a faint "…" stands for the rest, the exact amount a hover away and read out
 * in full (ADR-0080): eighteen digits in a list read as noise.
 */
/** Decimals shown at full strength in an amount of an asset with more than 8 decimals. */
export const FINE_AFTER = 6;

export function Amount({
  units,
  asset,
  unit = true,
  signed = false,
}: {
  units: number | bigint | string;
  asset: { symbol: string; decimals: number };
  unit?: boolean;
  signed?: boolean;
}) {
  const p = unitsParts(units, asset.decimals);
  const negative = p.sign === "-";
  const positive = !negative && (p.whole !== "0" || /[1-9]/.test(p.decimals));
  const cls = signed ? (positive ? "btc pos" : negative ? "btc neg" : "btc") : "btc";
  const cut = asset.decimals > 8 ? FINE_AFTER : p.decimals.length;
  const more = p.decimals.length > cut;
  const exact = `${p.sign}${p.whole}${p.decimals ? `.${p.decimals}` : ""} ${tokenSymbol(asset.symbol)}`;
  return (
    <span className={cls} title={more ? exact : undefined}>
      {signed && positive ? "+" : ""}
      {p.sign}
      {p.whole}
      {p.decimals ? `.${p.decimals.slice(0, cut)}` : ""}
      {more && (
        <>
          <span className="zeros" aria-hidden="true">
            …
          </span>
          <span className="sr-only">{p.decimals.slice(cut)}</span>
        </>
      )}
      {asset.decimals <= 8 && <span className="zeros">{p.zeros}</span>}
      {unit && <> <span className="unit">{tokenSymbol(asset.symbol)}</span></>}
    </span>
  );
}

/** `term`: the level's name opens what confidence means (not inside a button, link or option). */
/** `whole`: "Medium confidence", where it stands alone. */
export function Meter({ confidence, term = false, whole = false }: { confidence: Confidence; term?: boolean; whole?: boolean }) {
  const rank = CONFIDENCE_RANK[confidence];
  return (
    <span className="meter" title={CONFIDENCE_MEANING[confidence]}>
      <i aria-hidden="true">
        {[1, 2, 3, 4].map((i) => (
          <b key={i} className={i <= rank ? "on" : ""} />
        ))}
      </i>
      {term ? <Term id="confidence">{CONFIDENCE_NAMES[confidence]}</Term> : CONFIDENCE_NAMES[confidence]}
      {/* Read out as "Medium confidence": a row named by its own words says what the blocks mean. */}
      {whole ? " confidence" : <span className="sr-only"> confidence</span>}
    </span>
  );
}

const BASIS_TERM: Record<Claim["kind"], string> = { fact: "fact", inference: "inference", attribution: "label" };

/** Fact (solid), inferred (dashed) or label (tag-shaped): how we know something.
 * `term`: the badge opens what its word means (not inside a button, link or option). */
export function Basis({ claim, term = false }: { claim: Claim; term?: boolean }) {
  const t = describeClaim(claim);
  const badge = (
    <span className={`basis ${claim.kind}`} title={term ? undefined : t.headline}>
      {t.kind}
    </span>
  );
  return term ? <Term id={BASIS_TERM[claim.kind]}>{badge}</Term> : badge;
}

export function categoryColor(c: EntityCategory | null | undefined): string {
  const key = c ? categoryStyle(c) : null;
  return key ? `var(--n-${key})` : "var(--n-address)";
}

/** A label's colour: one that names no kind of service (a forfeiture case, a person) takes the label's own,
 * a plain address's grey beside "not followed" read as one bar. */
export function labelColour(category: EntityCategory | null): string {
  return category !== null && categoryStyle(category) === null ? "var(--n-labelled)" : categoryColor(category);
}

/** The kind of a label whose source names a company and not what it does: "Unidentified service" beside
 * a name reads as if nobody knew it. */
export function labelKind(category: EntityCategory): string | undefined {
  return category === "unknown_service" ? "Kind of service not stated" : undefined;
}

/** The colour of a row or a tag, with the picture of its kind as on the graph. `named`: a label names it. */
export function KindIcon({ category, named = true, colour }: { category: EntityCategory | null | undefined; named?: boolean; colour: string }) {
  const glyph = category ? categoryGlyph(category, named) : undefined;
  return (
    <span className={`swatch${glyph ? " kind-icon" : ""}`} style={{ background: colour }} aria-hidden="true">
      {glyph && (
        <svg viewBox="0 0 24 24">
          <path d={glyph} />
        </svg>
      )}
    </span>
  );
}

/** `busy`: a wallet only its activity tells of, in the colour it has on the graph and in the bars. `words`: what an end is called where its category alone says too much (`leadCategory`). */
export function CategoryTag({ category, words, busy }: { category: EntityCategory; words?: string; busy?: boolean }) {
  return (
    <span className="tag">
      <KindIcon category={category} named={words !== undefined && !busy} colour={busy ? "var(--n-busy)" : labelColour(category)} />
      {words ?? categoryName(category)}
    </span>
  );
}

/** The warning a label carries (what it does not establish): a "Caution" tag that opens in place to the warning
 * (ADR-0055 fold; never in a tooltip alone: tooltips fail on touch and with the keyboard). Its
 * parent must take block content (a `div`, not a `span` or `p`). */
export function CautionTag({ label }: { label: Pick<LabelView, "caution"> }) {
  const caution = labelCaution(label);
  if (!caution) return null;
  return (
    <span className="basis caution" title={caution}>
      {shortCaution(caution).replace(/\.$/, "")}
    </span>
  );
}

/** A label next to an address: marked as a label (a lead, not proof). */
export function LabelInline({ label }: { label: LabelView }) {
  return (
    <div className="lead-meta" title={labelTooltip(label)}>
      <span className="basis attribution">{basisTag(label)}</span>
      <strong style={{ color: "var(--ink)" }}>{label.entity}</strong>
      <CategoryTag category={label.category} words={labelKind(label.category)} />
      <Meter confidence={label.confidence} />
      <CautionTag label={label} />
    </div>
  );
}

/** What is on record about companies linked to the one a label names, (ADR-0151). */
export function LinkedCompanies({ links }: { links: readonly CompanyLinkView[] | undefined }) {
  return (
    <>
      {(links ?? []).map((x) => (
        <p className="small linked-company" key={x.text}>
          {x.text}
        </p>
      ))}
    </>
  );
}

export function CopyButton({ text, label = "Copy" }: { text: string; label?: string }) {
  const [done, setDone] = useState(false);
  const copy = useCallback(() => {
    navigator.clipboard?.writeText(text).then(
      () => {
        setDone(true);
        setTimeout(() => setDone(false), 1200);
      },
      () => {},
    );
  }, [text]);
  return (
    <button type="button" className="copy" onClick={copy} aria-label={done ? "Copied" : `${label} ${text}`}>
      {done ? "Copied" : label}
    </button>
  );
}

/** A long id (address or txid): full in mono, or shortened with the full value on hover. `block`:
 * on a line of its own, the id wrapping in its column with "Copy" beside its first line, so no
 * last character lands alone beside the button (ADR-0085). */
export function Id({
  value,
  short = false,
  href,
  copy = true,
  block = false,
}: {
  value: string;
  short?: boolean;
  href?: string;
  copy?: boolean;
  block?: boolean;
}) {
  const text = short ? shortId(value) : value;
  const link = safeHref(href);
  return (
    <span className={short ? "nowrap" : block ? "id-block" : undefined}>
      {link ? (
        <a className="mono" href={link} title={value}>
          {text}
        </a>
      ) : (
        <span className="mono" title={value}>
          {text}
        </span>
      )}
      {copy && <CopyButton text={value} />}
    </span>
  );
}

/** Raw provider and parser messages in words an investigator can act on. */
function friendlyError(message: string): string {
  if (/\b429\b|rate.?limit|too many requests/i.test(message)) {
    const by = /rate limited by (\S+?);/i.exec(message)?.[1];
    return `${by ? `The data source (${by})` : "The free data source"} is limiting requests right now. Wait a minute and try again: what was already fetched is kept, so the next try is faster.`;
  }
  if (/\b5\d\d\b|bad gateway|service unavailable|timed? ?out/i.test(message))
    return `The free data source did not answer (${message}). Try again in a moment.`;
  if (/invalid character|invalid checksum|unknown address format|not a valid address/i.test(message))
    return "That is not a valid address or transaction id. Check for missing or extra characters.";
  if (/unknown command|command \S+ not found/i.test(message))
    return "This version of OpenChainTrail cannot do that yet (the app is older than this page). Update OpenChainTrail and try again.";
  return message;
}

/** `id`: for the field the message is about to name it as its description (`aria-describedby`).
 *  `onRetry`: asks the same again; offered where a source did not answer. */
export function ErrorBox({ error, id, onRetry }: { error: unknown; id?: string; onRetry?: () => void }) {
  if (!error) return null;
  // A missing key is not a dead end: its setup is shown here, and the page carries on once the
  // key is saved (ADR-0042; `useLoad` and the trace pages listen for it).
  if (isKeyRequired(error)) return <KeySetup which="alchemy" />;
  const { said, detail } = messageParts(shortMessage(error instanceof ApiError || error instanceof Error ? error.message : String(error)));
  const again = onRetry && error instanceof ApiError && error.kind === "unavailable";
  return (
    <div className="error" role="alert" id={id}>
      {friendlyError(said)}
      {again && (
        <button type="button" className="btn small error-again" onClick={onRetry}>
          Try again
        </button>
      )}
      {detail && (
        <details className="small">
          <summary>Details</summary>
          {detail}
        </details>
      )}
    </div>
  );
}

/** Run an async loader when `deps` change; returns data, error and loading state. */
export function useLoad<T>(load: () => Promise<T>, deps: unknown[]) {
  const [state, setState] = useState<{ data: T | null; error: unknown; loading: boolean }>({
    data: null,
    error: null,
    loading: true,
  });
  const seq = useRef(0);
  // Bumped when a key is saved after this load stopped for one: it runs again (ADR-0042).
  const [retry, setRetry] = useState(0);
  const stoppedForKey = isKeyRequired(state.error);
  useEffect(() => {
    if (!stoppedForKey) return;
    return onKeysChanged(() => setRetry((r) => r + 1));
  }, [stoppedForKey]);
  useEffect(() => {
    const n = ++seq.current;
    setState({ data: null, error: null, loading: true });
    load().then(
      (data) => n === seq.current && setState({ data, error: null, loading: false }),
      (error) => n === seq.current && setState({ data: null, error, loading: false }),
    );
    // The caller's `deps` say when `load` asks for something new; `load` itself is a new function each render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, retry]);
  return { ...state, again: () => setRetry((r) => r + 1) };
}

/** Where a page sits: "Cases / <case> / Saved trace t1". The last item is this page. */
export function Breadcrumbs({ items }: { items: { label: string; href?: string }[] }) {
  return (
    <nav aria-label="Breadcrumb" className="breadcrumbs">
      <ol>
        {items.map((it, i) => (
          <li key={i}>
            {i < items.length - 1 && it.href ? <a href={it.href}>{it.label}</a> : <span aria-current={i === items.length - 1 ? "page" : undefined}>{it.label}</span>}
          </li>
        ))}
      </ol>
    </nav>
  );
}

export function Loading({ what }: { what: string }) {
  return (
    <div className="progress" role="status">
      <div className="track" />
      <span className="muted small">{what}</span>
    </div>
  );
}

