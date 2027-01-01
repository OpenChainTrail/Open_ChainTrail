// Hash routes, so links work the same in the desktop app and in the browser:
// #/  #/address/<addr>  #/tx/<txid>  #/trace?txid=…&vout=…&to=…&dir=forward&run=1  #/labels
// Ethereum and Tron links carry the chain:
// #/ethereum/tx/<hash>  #/tron/address/<addr>  #/trace?chain=ethereum&hash=…&to=…&token=…&rule=fifo
// Wallets compared: #/connect?a=<addr>,<addr>&run=1
// Case files: #/cases  #/case/<id>  #/case/<id>/trace/<trace id>
// Settings: #/settings, #/settings/<section> (scrolled to that part)
// Glossary: #/glossary  #/glossary/<term>
// Accuracy: #/accuracy  #/accuracy/<measured row id>

import { noteIntent } from "./linkIntent";
import { CHAIN_NAMES, isEvm, NATIVE } from "./assets";
import { useEffect, useState } from "react";
import type { AccountChain, AllocationRule, Chain, Direction } from "../api/types";

/** One more start of a Bitcoin trace from several (ADR-0095): an output, or the payment to an
 * address. */
export interface MoreStart {
  txid: string;
  vout?: number;
  to?: string;
}

/** One more start of an account trace from several: what a transaction paid an address, and,
 * when continuing an earlier trace, the share to follow there and where it was mixed. */
export interface MoreAccountStart {
  hash: string;
  to: string;
  share?: string;
  mixed?: string;
}

/** The most starts one trace takes (`ct_trace::btc::MAX_STARTS`). */
export const MAX_STARTS = 200;

// More starts in a link: one `more` parameter, the starts joined by ",", in the order given.
// Bitcoin: "txid:vout" or "txid~address". Accounts: "hash~address", then "~share" and
// "~mixed" where a start has them ("hash~address~~mixed" for mixing without a share). None of
// these characters occurs in a transaction id or an address. A link without it is one start.
const ID = /^(0x)?[0-9a-fA-F]{64}$/;
const PLAIN = /^[0-9A-Za-z]+$/;

function encodeMore(more: MoreStart[] | undefined): string | null {
  if (!more || more.length === 0) return null;
  return more.map((m) => (m.vout !== undefined ? `${m.txid}:${m.vout}` : `${m.txid}~${m.to ?? ""}`)).join(",");
}

function decodeMore(text: string | null): MoreStart[] | undefined {
  if (!text) return undefined;
  const out: MoreStart[] = [];
  for (const part of text.split(",").slice(0, MAX_STARTS)) {
    const o = /^([0-9a-fA-F]{64}):(\d{1,6})$/.exec(part);
    const a = /^([0-9a-fA-F]{64})~([0-9A-Za-z]+)$/.exec(part);
    if (o) out.push({ txid: o[1]!, vout: Number(o[2]) });
    else if (a) out.push({ txid: a[1]!, to: a[2]! });
    // A start the link does not give whole is no start: the link is refused as a whole, so a
    // cut-off link never runs a trace of fewer payments than it names.
    else return undefined;
  }
  return out.length > 0 ? out : undefined;
}

function encodeAccountMore(more: MoreAccountStart[] | undefined): string | null {
  if (!more || more.length === 0) return null;
  return more
    .map((m) => [m.hash, m.to, ...(m.mixed ? [m.share ?? "", m.mixed] : m.share ? [m.share] : [])].join("~"))
    .join(",");
}

function decodeAccountMore(text: string | null): MoreAccountStart[] | undefined {
  if (!text) return undefined;
  const out: MoreAccountStart[] = [];
  for (const part of text.split(",").slice(0, MAX_STARTS)) {
    const [hash = "", to = "", share = "", mixed = "", ...rest] = part.split("~");
    if (rest.length > 0 || !ID.test(hash) || !PLAIN.test(to) || (share !== "" && !/^\d+$/.test(share)) || (mixed !== "" && !ID.test(mixed)))
      return undefined;
    out.push({ hash, to, ...(share ? { share } : {}), ...(mixed ? { mixed } : {}) });
  }
  return out.length > 0 ? out : undefined;
}

/** Whether a link named more starts that could not be read (then the page does not run). */
export function moreUnreadable(hash: string): boolean {
  const q = new URLSearchParams(hash.replace(/^#/, "").split("?")[1] ?? "");
  const text = q.get("more");
  if (!text) return false;
  return (isAccountChain(q.get("chain")) ? decodeAccountMore(text) : decodeMore(text)) === undefined;
}

export interface TraceParams {
  txid: string;
  vout?: number;
  to?: string;
  /** More starts of the same trace (ADR-0095); absent for a trace from one start. */
  more?: MoreStart[];
  direction: Direction;
  maxHops?: number;
  maxTxs?: number;
  minBtc?: string;
  checkAddresses?: boolean;
  /** Continuing an earlier trace: follow only this many sats (the share it traced here). */
  share?: number;
  /** Continuing an earlier trace whose funds were mixed in this transaction. */
  mixed?: string;
  /** Continuing an earlier trace: its seed, for the record. */
  from?: string;
  /** Trace as the chain stood at this block (later spends ignored). */
  asOf?: number;
  /** A short trace one step past a service's sweep ("Look one step past the sweep"): the
   * story says whether it reached a labelled exchange. */
  look?: boolean;
  /** Traced on through a service ("Trace onward through this service", or onward from a trace
   * that was): every payment from here is the service's own, from pooled funds (ADR-0077). */
  through?: boolean;
  /** Asked to go on past an end at the very address the trace starts at ("Trace onward through this
   * service", ADR-0162): the engine then does not end it there again. */
  pastStart?: boolean;
  /** Taken on from an end reached through what is possibly a service's payout chain (ADR-0098):
   * the money may be another person's payment from there on. */
  chained?: boolean;
  /** Starts at a payment out a swap service only possibly made for the money traced before
   * ("Follow it", ADR-0134): said first on the page and in the reports. */
  matched?: boolean;
  /** Start the trace immediately. */
  run?: boolean;
  /** The person said this is their own payment (display only). */
  own?: boolean;
}

/** A trace on Ethereum or Tron: what one transaction paid one address in one asset. */
export interface AccountTraceParams {
  chain: AccountChain;
  hash: string;
  /** The recipient of the traced transfer. */
  to: string;
  /** Token contract; absent for the native coin. */
  token?: string;
  /** More starts of the same trace, in the same asset (ADR-0095). */
  more?: MoreAccountStart[];
  direction: Direction;
  rule?: AllocationRule;
  maxHops?: number;
  /** Most addresses whose history is read. */
  maxAddresses?: number;
  /** Most movements read of one address's history. */
  maxHistory?: number;
  /** Ignore branches under this amount of the traced asset, as typed ("0.5"). */
  min?: string;
  checkAddresses?: boolean;
  /** Continuing an earlier trace: follow only this much (base units, a decimal string). */
  share?: string;
  /** Continuing an earlier trace whose funds were mixed (or swapped) in this transaction. */
  mixed?: string;
  /** Continuing an earlier trace: its seed, for the record. */
  from?: string;
  /** Trace as the chain stood at this block (later movements ignored). */
  asOf?: number;
  /** As in `TraceParams`. */
  look?: boolean;
  /** As in `TraceParams`. */
  through?: boolean;
  /** As in `TraceParams`. */
  chained?: boolean;
  /** As in `TraceParams`. */
  matched?: boolean;
  run?: boolean;
  /** The person said this is their own payment (display only). */
  own?: boolean;
}

export const ACCOUNT_CHAINS: readonly AccountChain[] = ["ethereum", "tron", "arbitrum", "optimism", "base"];

export function isAccountChain(c: string | null | undefined): c is AccountChain {
  return (ACCOUNT_CHAINS as readonly string[]).includes(c ?? "");
}

const RULES: readonly AllocationRule[] = ["pro_rata", "fifo", "lifo", "libr", "poison"];

export type Route =
  /** `unknown`: the link opened names no page of the app; the start page says so. */
  | { page: "home"; unknown?: true }
  | { page: "address"; address: string; own?: boolean }
  | { page: "tx"; txid: string; own?: boolean }
  | { page: "trace"; params: TraceParams | null }
  | { page: "atx"; chain: AccountChain; hash: string; own?: boolean }
  | { page: "aaddress"; chain: AccountChain; address: string; own?: boolean }
  | { page: "atrace"; chain: AccountChain; params: AccountTraceParams | null }
  /** `chain`: the chain the address is on, where the link knows it (labels are kept per chain).
   * `withdrawal`: open on "Label an exchange from your own withdrawal" with that chain chosen (ADR-0086). */
  | { page: "labels"; address?: string; chain?: Chain; withdrawal?: Chain }
  | { page: "settings"; section?: string }
  /** The glossary; `term`: the entry to show (its id). */
  | { page: "glossary"; term?: string }
  /** How accurate the app is (ADR-0040); `row`: the measured row to show (its id). */
  | { page: "accuracy"; row?: string }
  /** "Are these wallets connected?" (ADR-0115); `run`: compare at once, if asked for here. */
  | { page: "connect"; addresses?: string[]; run?: boolean; wallets?: number; steps?: number; chain?: AccountChain }
  | { page: "cases" }
  | { page: "case"; id: string }
  /** A trace saved in a case, shown as it was saved. */
  /** `lead`: a lead to select on opening (its index in the trace's leads). */
  | { page: "ctrace"; id: string; trace: string; lead?: number };

/** A path part decoded; a malformed escape (a mangled pasted link) is kept as written. */
function safeDecode(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    return part;
  }
}

export function parseRoute(hash: string): Route {
  const h = hash.replace(/^#/, "");
  const [path = "", query = ""] = h.split("?");
  const parts = path.split("/").filter(Boolean).map(safeDecode);
  const q = new URLSearchParams(query);
  const num = (k: string) => {
    const v = q.get(k);
    return v !== null && v !== "" && /^\d+$/.test(v) ? Number(v) : undefined;
  };
  if (isAccountChain(parts[0])) {
    const chain = parts[0];
    if (parts[1] === "tx" && parts[2]) return { page: "atx", chain, hash: parts[2], ...(q.get("own") === "1" ? { own: true } : {}) };
    if (parts[1] === "address" && parts[2]) return { page: "aaddress", chain, address: parts[2], ...(q.get("own") === "1" ? { own: true } : {}) };
    return { page: "home", unknown: true };
  }
  if (parts[0] === "trace" && isAccountChain(q.get("chain"))) {
    const chain = q.get("chain") as AccountChain;
    const hash = q.get("hash");
    const to = q.get("to");
    if (!hash) return { page: "atrace", chain, params: null };
    const rule = q.get("rule");
    const share = q.get("share");
    const more = decodeAccountMore(q.get("more"));
    return {
      page: "atrace",
      chain,
      params: {
        chain,
        hash,
        to: to ?? "",
        token: q.get("token") || undefined,
        ...(more ? { more } : {}),
        direction: q.get("dir") === "backward" ? "backward" : "forward",
        rule: RULES.includes(rule as AllocationRule) ? (rule as AllocationRule) : undefined,
        maxHops: num("hops"),
        maxAddresses: num("addrs"),
        maxHistory: num("hist"),
        min: q.get("min") ?? undefined,
        checkAddresses: q.get("check") === "0" ? false : undefined,
        share: share && /^\d+$/.test(share) ? share : undefined,
        mixed: q.get("mixed") ?? undefined,
        from: q.get("from") ?? undefined,
        asOf: num("asof"),
        look: q.get("look") === "sweep" ? true : undefined,
        through: q.get("via") === "service" ? true : undefined,
        chained: q.get("via") === "chain" ? true : undefined,
        matched: q.get("via") === "payout" ? true : undefined,
        own: q.get("own") === "1" ? true : undefined,
        // More starts the link does not give whole: the form opens, nothing runs.
        run: q.get("run") === "1" && (more !== undefined || !q.get("more")),
      },
    };
  }
  switch (parts[0]) {
    case "connect": {
      const addresses = (q.get("a") ?? "").split(",").map((x) => x.trim()).filter(Boolean);
      if (addresses.length === 0) return { page: "connect" };
      const [wallets, steps] = [num("wallets"), num("steps")];
      return {
        page: "connect",
        addresses,
        ...(wallets !== undefined ? { wallets } : {}),
        ...(steps !== undefined ? { steps } : {}),
        ...(isAccountChain(q.get("chain")) ? { chain: q.get("chain") as AccountChain } : {}),
        ...(q.get("run") === "1" ? { run: true } : {}),
      };
    }
    case "cases":
      return { page: "cases" };
    case "case":
      if (!parts[1]) return { page: "cases" };
      if (parts[2] === "trace" && parts[3]) {
        // Shown from 1 in the link, as leads are numbered on screen.
        const lead = num("lead");
        return lead !== undefined && lead >= 1
          ? { page: "ctrace", id: parts[1], trace: parts[3], lead: lead - 1 }
          : { page: "ctrace", id: parts[1], trace: parts[3] };
      }
      return { page: "case", id: parts[1] };
    case "address":
      return parts[1] ? { page: "address", address: parts[1], ...(q.get("own") === "1" ? { own: true } : {}) } : { page: "home" };
    case "tx":
      return parts[1] ? { page: "tx", txid: parts[1], ...(q.get("own") === "1" ? { own: true } : {}) } : { page: "home" };
    case "labels": {
      const chain = q.get("chain");
      const withdrawal = q.get("withdrawal");
      return {
        page: "labels",
        address: q.get("address") ?? undefined,
        ...(chain === "bitcoin" || isAccountChain(chain) ? { chain } : {}),
        ...(withdrawal === "bitcoin" || isAccountChain(withdrawal) ? { withdrawal } : {}),
      };
    }
    case "settings":
      return parts[1] ? { page: "settings", section: parts[1] } : { page: "settings" };
    case "glossary":
      return parts[1] ? { page: "glossary", term: parts[1] } : { page: "glossary" };
    case "accuracy":
      return parts[1] ? { page: "accuracy", row: parts[1] } : { page: "accuracy" };
    case "trace": {
      const txid = q.get("txid");
      if (!txid) return { page: "trace", params: null };
      const more = decodeMore(q.get("more"));
      return {
        page: "trace",
        params: {
          txid,
          vout: num("vout"),
          to: q.get("to") ?? undefined,
          ...(more ? { more } : {}),
          direction: q.get("dir") === "backward" ? "backward" : "forward",
          maxHops: num("hops"),
          maxTxs: num("txs"),
          minBtc: q.get("min") ?? undefined,
          checkAddresses: q.get("check") === "0" ? false : undefined,
          share: num("share"),
          mixed: q.get("mixed") ?? undefined,
          from: q.get("from") ?? undefined,
          asOf: num("asof"),
          look: q.get("look") === "sweep" ? true : undefined,
          through: q.get("via") === "service" ? true : undefined,
        pastStart: q.get("past") === "1" ? true : undefined,
        chained: q.get("via") === "chain" ? true : undefined,
          matched: q.get("via") === "payout" ? true : undefined,
          own: q.get("own") === "1" ? true : undefined,
          run: q.get("run") === "1" && (more !== undefined || !q.get("more")),
        },
      };
    }
    default:
      return parts.length === 0 || parts[0] === "home" ? { page: "home" } : { page: "home", unknown: true };
  }
}

/** A link target the app made itself: one of its own pages (`#/…`) or a web page (`http:`,
 * `https:`). Anything else, such as a `javascript:` or `data:` URL from data, is refused
 * (`undefined`): the text shows without a link. */
export function safeHref(target: string | null | undefined): string | undefined {
  if (!target) return undefined;
  return target.startsWith("#/") ? target : externalHref(target);
}

/** A web page's address (`http:` or `https:` only), or `undefined`. */
export function externalHref(target: string | null | undefined): string | undefined {
  if (!target) return undefined;
  try {
    const u = new URL(target);
    return u.protocol === "http:" || u.protocol === "https:" ? u.href : undefined;
  } catch {
    return undefined;
  }
}

/** The route with the person's word that the payment is theirs carried on (display only). */
export function ownRoute(route: Route, own: boolean): Route {
  if (!own) return route;
  if (route.page === "trace") return route.params ? { ...route, params: { ...route.params, own: true } } : route;
  if (route.page === "atrace") return route.params ? { ...route, params: { ...route.params, own: true } } : route;
  return route;
}

/** The link that says of the trace on the page "this is my own payment" (display only): the same
 * trace with `own` set. Null where the page is no trace or already says it. */
export function ownHref(hash: string): string | null {
  const r = parseRoute(hash);
  if ((r.page !== "trace" && r.page !== "atrace") || !r.params || r.params.own) return null;
  return href(ownRoute(r, true));
}

/** Text escaped for a link, the few marks included that `encodeURIComponent` leaves and a chat program may take for its own. */
const escaped = (text: string) => encodeURIComponent(text).replace(/[!'()~]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);

/** The words after a link's "?": every name and value escaped here, so that no text a link carries can
 * be read as anything but text. */
const queryText = (q: URLSearchParams): string => [...q].map(([name, value]) => `${escaped(name)}=${escaped(value)}`).join("&");

export function href(route: Route): string {
  switch (route.page) {
    case "home":
      return "#/";
    case "address":
      return `#/address/${encodeURIComponent(route.address)}${route.own ? "?own=1" : ""}`;
    case "tx":
      return `#/tx/${encodeURIComponent(route.txid)}${route.own ? "?own=1" : ""}`;
    case "labels":
      if (route.withdrawal) return `#/labels?withdrawal=${encodeURIComponent(route.withdrawal)}`;
      return route.address
        ? `#/labels?address=${encodeURIComponent(route.address)}${route.chain ? `&chain=${encodeURIComponent(route.chain)}` : ""}`
        : "#/labels";
    case "settings":
      return route.section ? `#/settings/${encodeURIComponent(route.section)}` : "#/settings";
    case "glossary":
      return route.term ? `#/glossary/${encodeURIComponent(route.term)}` : "#/glossary";
    case "accuracy":
      return route.row ? `#/accuracy/${encodeURIComponent(route.row)}` : "#/accuracy";
    case "connect":
      return route.addresses?.length
        ? `#/connect?a=${route.addresses.map(encodeURIComponent).join(",")}${route.wallets !== undefined ? `&wallets=${route.wallets}` : ""}${route.steps !== undefined ? `&steps=${route.steps}` : ""}${route.chain ? `&chain=${encodeURIComponent(route.chain)}` : ""}${route.run ? "&run=1" : ""}`
        : "#/connect";
    case "cases":
      return "#/cases";
    case "case":
      return `#/case/${encodeURIComponent(route.id)}`;
    case "ctrace":
      return `#/case/${encodeURIComponent(route.id)}/trace/${encodeURIComponent(route.trace)}${
        route.lead !== undefined ? `?lead=${route.lead + 1}` : ""
      }`;
    case "trace": {
      const p = route.params;
      if (!p) return "#/trace";
      const q = new URLSearchParams({ txid: p.txid, dir: p.direction });
      if (p.vout !== undefined) q.set("vout", String(p.vout));
      if (p.to) q.set("to", p.to);
      const more = encodeMore(p.more);
      if (more) q.set("more", more);
      if (p.maxHops !== undefined) q.set("hops", String(p.maxHops));
      if (p.maxTxs !== undefined) q.set("txs", String(p.maxTxs));
      if (p.minBtc) q.set("min", p.minBtc);
      if (p.checkAddresses === false) q.set("check", "0");
      if (p.share !== undefined) q.set("share", String(p.share));
      if (p.mixed) q.set("mixed", p.mixed);
      if (p.from) q.set("from", p.from);
      if (p.asOf !== undefined) q.set("asof", String(p.asOf));
      if (p.look) q.set("look", "sweep");
      if (p.through) q.set("via", "service");
      else if (p.chained) q.set("via", "chain");
      else if (p.matched) q.set("via", "payout");
      if (p.pastStart) q.set("past", "1");
      if (p.own) q.set("own", "1");
      if (p.run) q.set("run", "1");
      return `#/trace?${queryText(q)}`;
    }
    case "atx":
      return `#/${encodeURIComponent(route.chain)}/tx/${encodeURIComponent(route.hash)}${route.own ? "?own=1" : ""}`;
    case "aaddress":
      return `#/${encodeURIComponent(route.chain)}/address/${encodeURIComponent(route.address)}${route.own ? "?own=1" : ""}`;
    case "atrace": {
      const p = route.params;
      if (!p) return `#/trace?chain=${encodeURIComponent(route.chain)}`;
      const q = new URLSearchParams({ chain: p.chain, hash: p.hash, to: p.to, dir: p.direction });
      if (p.token) q.set("token", p.token);
      const more = encodeAccountMore(p.more);
      if (more) q.set("more", more);
      if (p.rule && p.rule !== "pro_rata") q.set("rule", p.rule);
      if (p.maxHops !== undefined) q.set("hops", String(p.maxHops));
      if (p.maxAddresses !== undefined) q.set("addrs", String(p.maxAddresses));
      if (p.maxHistory !== undefined) q.set("hist", String(p.maxHistory));
      if (p.min) q.set("min", p.min);
      if (p.checkAddresses === false) q.set("check", "0");
      if (p.share) q.set("share", p.share);
      if (p.mixed) q.set("mixed", p.mixed);
      if (p.from) q.set("from", p.from);
      if (p.asOf !== undefined) q.set("asof", String(p.asOf));
      if (p.look) q.set("look", "sweep");
      if (p.through) q.set("via", "service");
      else if (p.chained) q.set("via", "chain");
      else if (p.matched) q.set("via", "payout");
      if (p.own) q.set("own", "1");
      if (p.run) q.set("run", "1");
      return `#/trace?${queryText(q)}`;
    }
  }
}

/** Account trace limits used when a link does not give them (the engine's defaults). */
export const DEFAULT_MAX_ADDRESSES = 60;
export const DEFAULT_MAX_HISTORY = 2_000;
/** Address histories more for each address paid after the first, where several payments are traced together (ADR-0178). */
export const ADDRESSES_PER_FURTHER_START = 15;

/** The address histories a trace from these payments reads at most, unless set: several payments to one address are one history. */
export function usualAddresses(paid: string[]): number {
  const different = new Set(paid.map((a) => a.trim()).filter(Boolean).map((a) => (/^0x/i.test(a) ? a.toLowerCase() : a)));
  return Math.min(2_000, DEFAULT_MAX_ADDRESSES + ADDRESSES_PER_FURTHER_START * Math.max(0, different.size - 1));
}

const paidBy = (p: AccountTraceParams) => [p.to, ...(p.more ?? []).map((m) => m.to)];

/** Two account trace links describe the same trace (ignoring order, case, defaults, `run`). */
export function sameAccountTrace(a: AccountTraceParams, b: AccountTraceParams): boolean {
  const key = (p: AccountTraceParams) =>
    [
      p.chain,
      p.hash.toLowerCase().replace(/^0x/, ""),
      isEvm(p.chain) ? p.to.toLowerCase() : p.to,
      isEvm(p.chain) ? (p.token ?? "").toLowerCase() : (p.token ?? ""),
      p.direction,
      p.rule ?? "pro_rata",
      p.maxHops ?? DEFAULT_MAX_HOPS,
      p.maxAddresses ?? usualAddresses(paidBy(p)),
      p.maxHistory ?? DEFAULT_MAX_HISTORY,
      p.min ?? "",
      p.checkAddresses === false ? "0" : "",
      p.share ?? "",
      p.mixed ?? "",
      p.asOf ?? "",
      (encodeAccountMore(p.more) ?? "").toLowerCase(),
    ].join("|");
  return key(a) === key(b);
}

/**
 * Account trace parameters that start over from a seed as the report writes it
 * ("hash → address (SYMBOL)"). The token contract is not in the text: it is taken from the
 * assets the caller knows by that symbol (none for the native coin's symbol); when two contracts
 * carry that symbol, none (no link).
 */
export function paramsForAccountSeed(
  seed: string,
  chain: AccountChain,
  direction: Direction,
  tokens: { symbol: string; contract: string | null }[],
): AccountTraceParams | null {
  // A trace from several starts: "N starts: hash → address; hash → address (SYMBOL)".
  const several = /^(\d+) starts: (.+)$/.exec(seed.trim());
  if (several) {
    const parts = several[2]!.split("; ");
    const symbol = /( \([^()]*\))$/.exec(parts[parts.length - 1]!)?.[1] ?? "";
    // A trail keeps the first start only ("…; …"): not enough to start over from.
    if (parts.length !== Number(several[1]) || parts.length < 2) return null;
    const starts = parts.map((x, i) => paramsForAccountSeed(i === parts.length - 1 ? x : `${x}${symbol}`, chain, direction, tokens));
    if (starts.some((x) => x === null)) return null;
    const [first, ...rest] = starts as AccountTraceParams[];
    return { ...first!, more: rest.map((x) => ({ hash: x.hash, to: x.to })) };
  }
  const m = /^(\S+) → (\S+)(?: \(([^()]*)\))?$/.exec(seed.trim());
  if (!m) return null;
  const [, hash = "", to = "", symbol] = m;
  if (!/^(0x)?[0-9a-fA-F]{64}$/.test(hash)) return null;
  const native = NATIVE[chain].symbol;
  let token: string | undefined;
  if (symbol && symbol !== native) {
    // Symbols are not unique (look-alike tokens): with two contracts under one symbol the
    // seed's own is not known, so no link is given.
    const contracts = new Set(tokens.filter((t) => t.symbol === symbol && t.contract).map((t) => (/^0x/i.test(t.contract!) ? t.contract!.toLowerCase() : t.contract!)));
    if (contracts.size !== 1) return null;
    token = tokens.find((t) => t.symbol === symbol && t.contract)!.contract!;
  }
  return { chain, hash, to, token, direction, run: true };
}

/**
 * The record a continuation carries: the chain of seeds from the first trace to the one it
 * continues ("first > … > previous").
 */
export function continuationTrail(report: { seed: string; config: { continued_from?: string | null } }): string {
  const seed = trailSeed(report.seed);
  return report.config.continued_from ? `${report.config.continued_from} > ${seed}` : seed;
}

/** What a trail says beside a seed: how the trace went on from there, in words a report prints as
 * they stand (the service checks them: `TRAIL_MARKS` in `requests.rs`). A saved trace, a followed
 * one and a case report know it from here, without the link that started the trace. */
export const TRAIL_MARKS = {
  service: " [through a service]",
  chain: " [past a possible payout chain]",
  sweep: " [one step past a sweep]",
} as const;
export type TrailMark = keyof typeof TRAIL_MARKS;

/** A trail with its last seed marked; one marked already keeps the stronger word. A look past a sweep says so in
 * place of "through a service": it is that too, and the page of the look goes by its own word. */
export function markTrail(trail: string | undefined, mark: TrailMark): string | undefined {
  if (!trail) return trail;
  const last = trailMark(trail.slice(trail.lastIndexOf(" > ") + 1));
  if (last === mark || (last === "service" && mark !== "sweep")) return trail;
  return bareSeed(trail) + TRAIL_MARKS[mark];
}

/** The mark that counts for a trace with this trail: a look past a sweep only where it is the last
 * step; else through a service anywhere on the way, else past a possible payout chain. */
export function trailMark(trail: string | null | undefined): TrailMark | null {
  if (!trail) return null;
  if (trail.endsWith(TRAIL_MARKS.sweep)) return "sweep";
  return trail.includes(TRAIL_MARKS.service) || trail.includes(TRAIL_MARKS.sweep) ? "service" : trail.includes(TRAIL_MARKS.chain) ? "chain" : null;
}

/** A trail's seed without its mark. */
export function bareSeed(seed: string): string {
  const m = Object.values(TRAIL_MARKS).find((x) => seed.endsWith(x));
  return m ? seed.slice(0, -m.length) : seed;
}

/** A seed as a trail keeps it: a trace from several starts by its count and its first start
 * ("3 starts: first; …"), as the service keeps it too, so a link stays short. */
export function trailSeed(seed: string): string {
  const m = /^(\d+) starts: ([^;]+); /.exec(seed);
  return m ? `${m[1]} starts: ${m[2]}; …` : seed;
}

/** Trace parameters that start over from a seed as the report writes it. */
export function paramsForSeed(seed: string, direction: Direction): TraceParams | null {
  // A trace from several starts: "N starts: txid:vout; txid → address" (forward only).
  const several = /^(\d+) starts: (.+)$/.exec(seed.trim());
  if (several) {
    const parts = several[2]!.split("; ");
    if (parts.length !== Number(several[1]) || parts.length < 2 || direction !== "forward") return null;
    const starts = parts.map((x) => paramsForSeed(x, direction));
    if (starts.some((x) => x === null || (x.vout === undefined && !x.to))) return null;
    const [first, ...rest] = starts as TraceParams[];
    return { ...first!, more: rest.map((x) => ({ txid: x.txid, ...(x.vout !== undefined ? { vout: x.vout } : {}), ...(x.to ? { to: x.to } : {}) })) };
  }
  const [tx = "", to] = seed.split(" → ");
  const [txid = "", vout] = tx.split(":");
  if (!/^[0-9a-f]{64}$/i.test(txid)) return null;
  return {
    txid,
    vout: vout !== undefined && /^\d+$/.test(vout) ? Number(vout) : undefined,
    to: to || undefined,
    direction,
    run: true,
  };
}

/** Trace limits used when a link does not give them; a Bitcoin trace forward has its own (ADR-0178). */
export const DEFAULT_MAX_HOPS = 8;
export const DEFAULT_MAX_TXS = 100;
export const FORWARD_MAX_HOPS = 12;
export const FORWARD_MAX_TXS = 150;
/** Transactions more for each payment after the first, where several are traced together (ADR-0178). */
export const TXS_PER_FURTHER_START = 50;

/** The steps a trace link follows at most, unless set. */
export const usualHops = (p: TraceParams | AccountTraceParams): number => ("txid" in p && p.direction === "forward" ? FORWARD_MAX_HOPS : DEFAULT_MAX_HOPS);

/** The transactions a Bitcoin trace from this many payments reads at most, unless set. */
export const usualTxs = (payments: number, direction: TraceParams["direction"]): number =>
  Math.min(5_000, (direction === "forward" ? FORWARD_MAX_TXS : DEFAULT_MAX_TXS) + TXS_PER_FURTHER_START * Math.max(0, payments - 1));

/** What a trace link's own number of payments makes usual: transactions, or address histories. */
export const usualReads = (p: TraceParams | AccountTraceParams): number => ("txid" in p ? usualTxs(1 + (p.more?.length ?? 0), p.direction) : usualAddresses(paidBy(p)));

/** Two trace links describe the same trace (ignoring parameter order, defaults and `run`). */
export function sameTrace(a: TraceParams, b: TraceParams): boolean {
  const key = (p: TraceParams) =>
    [
      p.txid.toLowerCase(),
      p.vout ?? "",
      p.to ?? "",
      p.direction,
      p.maxHops ?? usualHops(p),
      p.maxTxs ?? usualReads(p),
      p.minBtc ?? "",
      p.checkAddresses === false ? "0" : "",
      p.share ?? "",
      p.mixed ?? "",
      p.asOf ?? "",
      p.pastStart ? "past" : "",
      encodeMore(p.more) ?? "",
    ].join("|");
  return key(a) === key(b);
}

export function go(route: Route): void {
  // Asked for here, now (a button, the lookup): a trace link among them may start by itself.
  noteIntent(href(route));
  window.location.hash = href(route);
}

export function useRoute(): Route {
  const [route, setRoute] = useState(() => parseRoute(window.location.hash));
  useEffect(() => {
    const on = () => setRoute(parseRoute(window.location.hash));
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);
  return route;
}

/** The page's name for the window title and for the announcement after a page change.
 * No address, hash or case name: the title is what other programs may see. */
export function pageTitle(r: Route): string {
  const name = (() => {
    switch (r.page) {
      case "home":
        return null;
      case "address":
        return "Bitcoin address";
      case "tx":
        return "Bitcoin transaction";
      case "trace":
        return "Bitcoin trace";
      case "atx":
        return `${CHAIN_NAMES[r.chain]} transaction`;
      case "aaddress":
        return `${CHAIN_NAMES[r.chain]} address`;
      case "atrace":
        return `${CHAIN_NAMES[r.chain]} trace`;
      case "labels":
        return "Labels";
      case "settings":
        return "Settings";
      case "glossary":
        return "Glossary";
      case "accuracy":
        return "Accuracy";
      case "connect":
        return "Are these wallets connected?";
      case "cases":
        return "Cases";
      case "case":
        return "Case";
      case "ctrace":
        return "Saved trace";
    }
  })();
  return name ? `${name} · OpenChainTrail` : "OpenChainTrail";
}

/** What makes a route another page (focus moves and the page is announced): the page and what
 * it shows, not its parameters (a trace re-run with other settings, a tab, a glossary term). */
export function pageKey(r: Route): string {
  switch (r.page) {
    case "address":
      return `address:${r.address}`;
    case "tx":
      return `tx:${r.txid}`;
    case "atx":
      return `atx:${r.chain}:${r.hash}`;
    case "aaddress":
      return `aaddress:${r.chain}:${r.address}`;
    case "atrace":
      return `atrace:${r.chain}`;
    case "case":
      return `case:${r.id}`;
    case "ctrace":
      return `ctrace:${r.id}:${r.trace}`;
    default:
      return r.page;
  }
}
