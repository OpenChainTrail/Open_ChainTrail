// What the traced money was worth in dollars when the payment was made (ADR-0164): one price for a
// trace, of its coin at the payment's time, read once the trace is on screen. An estimate to read
// amounts by. No share, end, sum or check uses it, every word beside it says which day's price it
// is, and where no price is known nothing is shown but one line that says so.

import { useSyncExternalStore } from "react";
import type { CaseTraceView, WorthHow, WorthView } from "../api/types";
import { call } from "../api/client";
import { formatInt, formatUtc, formatUtcDate } from "./format";
import { importedMark } from "./imported";
import { type MAsset, type Trace, severalStarts } from "./model";
import { quiet } from "./quiet";

export type Worth = { state: "asked" } | { state: "none" } | { state: "known"; worth: WorthView };

// By the trace's own result, as the looks past a sweep are kept (`lib/autoLook.ts`).
const held = new WeakMap<object, Worth>();
const listeners = new Set<() => void>();
const put = (of: object, w: Worth) => {
  held.set(of, w);
  for (const f of listeners) f();
};

const viewOf = (t: Trace): object => t.source.view;

/** The price of the trace's coin, where it is known. */
export function worthOf(t: Trace): WorthView | null {
  const w = held.get(viewOf(t));
  return w?.state === "known" ? w.worth : null;
}

export function useWorth(t: Trace): Worth | null {
  const of = viewOf(t);
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => held.get(of) ?? null,
  );
}

/** Reads the price once, beside the page: a slow or failed answer changes nothing else. Several
 * payments were made at several times, and one price would be wrong for most of them. */
export function readWorth(t: Trace): void {
  const of = viewOf(t);
  const start = t.starts[0];
  if (held.has(of) || !start || severalStarts(t) || start.time === null) return;
  held.set(of, { state: "asked" });
  // Only a source the trace itself was read from is asked for a bitcoin's price.
  const hosts = [...new Set((t.source.view.data?.requests?.requests ?? []).map((r) => r.host))];
  call("coin_worth", { chain: t.chain, contract: t.seedAsset.contract, time: start.time, hosts }).then(
    (w) => put(of, checked(w) ?? { state: "none" }),
    () => put(of, { state: "none" }),
  );
}

const seconds = (n: unknown): n is number => typeof n === "number" && Number.isSafeInteger(n) && n > 0 && n < 1e11;

function howOf(x: unknown): WorthHow | null {
  const h = x as { kind?: unknown; time?: unknown; from?: unknown; to?: unknown } | null | undefined;
  if (h?.kind === "assumed") return { kind: "assumed" };
  if ((h?.kind === "hour" || h?.kind === "pool") && seconds(h.time)) return { kind: h.kind, time: h.time };
  if (h?.kind === "between" && seconds(h.from) && seconds(h.to)) return { kind: "between", from: h.from, to: h.to };
  return null;
}

const SOURCES = ["", "mempool.space", "Uniswap", "SunSwap"];

/** A price as an answer or a case file gives it, read as untrusted. */
function checked(x: unknown): Worth | null {
  const w = x as Partial<WorthView> | null | undefined;
  const how = howOf(w?.how);
  if (!w || !how || typeof w.usd_micros !== "number" || !Number.isSafeInteger(w.usd_micros) || w.usd_micros <= 0) return null;
  if (typeof w.source !== "string" || !SOURCES.includes(w.source)) return null;
  return { state: "known", worth: { usd_micros: w.usd_micros, how, source: w.source } };
}

/** Shows a saved trace's price again as it was kept: the same number, source and time, nothing read. Never one that
 * came in with somebody else's case file, checked or not: Verify facts does not check a price. */
export function restoreWorth({ entry, view, view_state }: Pick<CaseTraceView, "entry" | "view" | "view_state">): void {
  const of = quiet(view);
  if (held.has(of) || importedMark(entry) !== undefined) return;
  const w = checked((view_state as { worth?: unknown } | null | undefined)?.worth);
  if (w) held.set(of, w);
}

/** Digits that mean something: three of a price read at the time, two of one worked out between two days or weeks. */
const digitsOf = (w: WorthView) => (w.how.kind === "between" ? 2 : 3);

/** "$4.1 million", "$58,300", "$12.40": an amount in dollars to so many digits. Integer maths only. */
export function dollars(cents: bigint, digits: number): string {
  if (cents < 1n) return "less than a cent";
  const size = cents.toString().length;
  const unit = 10n ** BigInt(Math.max(0, size - digits));
  const c = ((cents + unit / 2n) / unit) * unit;
  const whole = c / 100n;
  for (const [name, one] of [["billion", 10n ** 9n], ["million", 10n ** 6n]] as const)
    if (whole >= one) {
      const hundredths = (whole * 100n) / one;
      const rest = (hundredths % 100n).toString().padStart(2, "0").replace(/0+$/, "");
      return `$${formatInt(hundredths / 100n)}${rest ? `.${rest}` : ""} ${name}`;
    }
  const rest = c % 100n;
  return `$${formatInt(whole)}${rest > 0n ? `.${rest.toString().padStart(2, "0")}` : ""}`;
}

/** A coin's price, with enough digits for small values and the same dollars function above a dollar. */
export function coinPrice(usdMicros: number, digits: number): string {
  if (usdMicros >= 1_000_000) return dollars(BigInt(usdMicros) / 10_000n, digits);
  if (usdMicros <= 0) return "less than a cent";
  const exponent = Math.floor(Math.log10(usdMicros)) - 6;
  const places = Math.min(6, digits - exponent - 1);
  const unit = 10n ** BigInt(Math.max(0, 6 - places));
  const rounded = (BigInt(usdMicros) + unit / 2n) / unit * unit;
  if (rounded >= 1_000_000n) return "$1";
  let fraction = (rounded % 1_000_000n).toString().padStart(6, "0").slice(0, places).replace(/0+$/, "");
  if (fraction.length < 2) fraction = fraction.padEnd(2, "0");
  return `$0.${fraction}`;
}

/** An amount of the traced coin in dollars, "about $58,300"; null where it is another coin or no price is known. */
export function aboutDollars(t: Trace, amount: bigint, asset: MAsset = t.seedAsset): string | null {
  const w = worthOf(t);
  if (!w || amount <= 0n || asset.contract !== t.seedAsset.contract || asset.symbol !== t.seedAsset.symbol) return null;
  const cents = (amount * BigInt(w.usd_micros)) / 10n ** BigInt(asset.decimals) / 10_000n;
  return `${w.how.kind === "between" ? "roughly" : "about"} ${dollars(cents, digitsOf(w))}`;
}

/** Whether the coin is counted as a dollar: its amounts already read as dollars. */
export const isDollar = (w: WorthView) => w.how.kind === "assumed";

/** Whether a price is worked out between two of a day apart, not a week. */
const daily = (h: { from: number; to: number }) => h.to - h.from <= 86_400;

/** Beside every worth worked out between two prices. */
const roughly = (w: WorthView) => (w.how.kind !== "between" ? null : daily(w.how) ? "can be a few percent off" : "can be about 10% off");

/** The line under the headline. Null for a dollar coin, whose amount says it already. */
export function worthLine(t: Trace): string | null {
  const w = worthOf(t);
  if (!w || isDollar(w)) return null;
  const said = aboutDollars(t, t.seedAmount);
  return said && `The payment was worth ${said} when it was made, an estimate${roughly(w) ? ` that ${roughly(w)}` : ""}.`;
}

/** Beside an end's amount: which day's price it is, never the worth on the day the money arrived there. */
export function endWorth(t: Trace, amount: bigint, asset: MAsset): string | null {
  const w = worthOf(t);
  if (!w || isDollar(w)) return null;
  const said = aboutDollars(t, amount, asset);
  return said && `${said} at the price when the traced payment was made${roughly(w) ? ` (${roughly(w)})` : ""}`;
}

/** Where the price is from and what it is of, in one or two sentences. */
export function worthSource(t: Trace): string | null {
  const w = worthOf(t);
  if (!w) return null;
  const one = `One ${t.seedAsset.symbol}`;
  const h = w.how;
  if (h.kind === "assumed") return `${one} is counted as one dollar. That is an assumption: its price at the time was not looked up.`;
  const price = `${h.kind === "between" ? "roughly" : "about"} ${coinPrice(w.usd_micros, digitsOf(w) + 1)}`;
  if (h.kind === "hour") return `${one} was ${price} by the price ${w.source} keeps for ${formatUtc(h.time)}, the hour of the payment.`;
  if (h.kind === "pool") return `${one} was ${price} at the time of the payment (${formatUtc(h.time)}), by what a ${w.source} trading pool on the blockchain stood at.`;
  const tried = daily(h)
    ? "it keeps one a day. Tried on every hour since 2023, half the results were within 0.5% of the real price and 99 of 100 within 4%"
    : "it keeps one a week. Tried on 51 such times, half the results were within 2% of the real price and the worst was about 10% off";
  return `${one} was ${price}, worked out between the prices ${w.source} keeps for ${formatUtcDate(h.from)} and ${formatUtcDate(h.to)}: for that time ${tried}.`;
}

/** What the estimate is not, said wherever its source is. */
export const WORTH_IS =
  "The one price is used for every amount of the traced coin here, so an end's worth is not what it was on the day the money arrived there. An estimate to read amounts by: no share, end or fact of this trace rests on it.";
export const NO_WORTH = "No worth in dollars is shown: no price close enough to the time of the payment was found.";

/** For the payment's own rows in a report and in the words to copy. None for a dollar coin, whose amount says it already. */
export function worthField(t: Trace, amount: bigint): { label: string; value: string } | null {
  const w = worthOf(t);
  const said = aboutDollars(t, amount);
  if (!w || !said || w.how.kind === "assumed") return null;
  const h = w.how;
  const from =
    h.kind === "hour"
      ? `${w.source}'s price of ${formatUtc(h.time)}`
      : h.kind === "pool"
        ? `a ${w.source} pool's price at that time`
        : `${w.source}'s ${daily(h) ? "daily" : "weekly"} prices of ${formatUtcDate(h.from)} and ${formatUtcDate(h.to)}; ${roughly(w)}`;
  return { label: "Worth when paid", value: `${said} (estimate by ${from})` };
}
