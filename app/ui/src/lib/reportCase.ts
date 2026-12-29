// The first page of a report on a case with several payments (ADR-0167): what they come to, each payment's
// answer in an entry, whom to ask with what, and what to know before relying on it. Then a page for each
// payment, laid out as page one of its own short report. Every line is a shorter form of what the payment's own
// part says; nothing is added up that could count the same money twice.

import type { CaseTraceView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { exactAmount } from "./export";
import { formatInt, formatUtc, plural } from "./format";
import { type MAsset, type Trace, isAllocated, severalStarts } from "./model";
import { nameInTitle } from "./names";
import { pastByTrail } from "./nextSteps";
import { payoutMatchNotes } from "./payoutMatch";
import type { Block, TraceContext } from "./report";
import { answerBlock, askedPlaces, knownAs, shortCautions, shortFacts, shortRequestBlocks, shortTitle } from "./reportShort";
import { askedService } from "./reportParts";
import { swapNotes } from "./swaps";
import { aboutDollars, dollars, isDollar, worthOf } from "./worth";

/** A saved trace the report prints, and what its facts check came to. */
export interface CasePayment {
  entry: Pick<CaseTraceView["entry"], "id" | "title">;
  t: Trace;
  ctx: TraceContext;
}

export const GLANCE_HEADING = "The payments at a glance";

/** Whether two of the traces may hold the same money: one start twice, a trace taken on from where another
 * went, or a rule that counts each amount as the most it can be. Their amounts are then never added. */
export function mayOverlap(ps: readonly CasePayment[]): boolean {
  const starts = new Set<string>();
  const seen = ps.map(({ t }) => ({ txs: new Set(t.flows.map((f) => f.txid)), ends: new Set(t.leads.flatMap((l) => (l.address ? [l.address] : []))) }));
  for (const [k, { t }] of ps.entries()) {
    if (pastByTrail(t) !== null || (t.rule === "poison" && t.chain !== "bitcoin")) return true;
    for (const s of t.starts) {
      // On Bitcoin several addresses can pay one start.
      const paidBy = [...(s.from !== null ? [s.from] : []), ...(s.payers?.addresses ?? [])];
      if (starts.has(s.txid) || seen.some((x, i) => i !== k && (x.txs.has(s.txid) || paidBy.some((a) => x.ends.has(a))))) return true;
      starts.add(s.txid);
    }
  }
  return false;
}

/** What the payments come to in dollars, or why that is not said. */
export function caseTotal(ps: readonly CasePayment[]): { total: string } | { why: string } {
  const no = (why: string) => ({ why: `Their amounts are not added up: ${why}.` });
  const back = ps.flatMap((p, k) => (p.t.direction === "backward" ? [k + 1] : []));
  if (back.length > 0) return no(`payment ${back.join(", ")} was traced back to where it came from, not forward`);
  if (mayOverlap(ps)) return no("two of them may hold the same money");
  let cents = 0n;
  for (const { t } of ps) {
    const w = worthOf(t);
    if (!w) return no("the price of at least one is not known");
    cents += (t.seedAmount * BigInt(w.usd_micros)) / 10n ** BigInt(t.seedAsset.decimals) / 10_000n;
  }
  return { total: dollars(cents, 3) };
}

const NUMBERS = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];

/** A figure said in one line; the longer sentence of an answer without one is on the payment's own page. */
const moneyFigure = (x: string | null) => x !== null && / paid: /.test(x);

function paymentEntry({ entry, t, ctx }: CasePayment, n: number): Block {
  const answer = answerBlock(t, pastByTrail(t));
  const start = t.starts[0];
  const worth = worthOf(t);
  const said = worth && !isDollar(worth) ? aboutDollars(t, t.seedAmount) : null;
  const on = start?.time != null && !severalStarts(t) ? formatUtc(start.time) : severalStarts(t) ? plural(t.starts.length, "payment") : "time not known";
  const known = pastByTrail(t) === null || pastByTrail(t) === "chain";
  return {
    kind: "place",
    n: String(n),
    title: `${on}, ${CHAIN_NAMES[t.chain]}`,
    figure: `${exactAmount(t, t.seedAmount)}${said ? `, ${said}` : ""}`,
    address: start?.txid ?? null,
    meta: `Trace ${entry.id}: ${entry.title}${t.direction === "backward" ? " · followed back to its sources" : ""}`,
    lines: [
      ...(answer.kind === "answer" ? [{ label: "Answer", text: moneyFigure(answer.figure) ? `${answer.text} ${answer.figure}` : answer.text }] : []),
      ...(known ? [...swapNotes(t), ...payoutMatchNotes(t)].map((x) => ({ label: "Then", text: x.short })) : []),
      ...(ctx.imported !== undefined ? [{ label: "Caution", text: "imported from another file: its own page says what that means" }] : []),
    ],
  };
}

interface Company {
  name: string;
  /** How the name is known: labelled and inferred addresses of one company are rows of their own. */
  known: string;
  forward: boolean;
  addresses: Set<string>;
  payments: number[];
  /** By asset, and by payment where the payments may hold the same money. */
  sums: Map<string, { asset: MAsset; amount: bigint; t: Trace; share: boolean; payment: number | null }>;
}

/** Each company a payment reached by name, as it is known, with the amounts at it and which payment they are of. */
function companies(ps: readonly CasePayment[]): { named: Company[]; unnamed: number } {
  const by = new Map<string, Company>();
  const apart = mayOverlap(ps);
  const unnamed = new Set<string>();
  ps.forEach(({ t }, k) => {
    for (const a of askedPlaces(t, (l) => !l.pastChain)) {
      const first = a.leads[0]!;
      const { l, i } = first;
      const asked = askedService(t, i).title;
      if (asked === l.title && !nameInTitle(asked)) {
        unnamed.add(`${t.chain}|${l.address ?? `${k}:${i}`}`);
        continue;
      }
      const name = shortTitle(t, first);
      const known = knownAs(t, first).split("; ")[0]!;
      const forward = t.direction === "forward";
      const id = `${name}|${known}|${forward}`;
      const c = by.get(id) ?? by.set(id, { name, known, forward, addresses: new Set(), payments: [], sums: new Map() }).get(id)!;
      c.addresses.add(`${t.chain}|${l.address ?? `${k}:${i}`}`);
      if (!c.payments.includes(k + 1)) c.payments.push(k + 1);
      const key = `${t.chain}|${l.asset.contract ?? l.asset.symbol}|${apart ? k : ""}`;
      const had = c.sums.get(key) ?? c.sums.set(key, { asset: l.asset, amount: 0n, t, share: false, payment: apart ? k + 1 : null }).get(key)!;
      had.amount += a.leads.reduce((s, x) => s + x.l.amount, 0n);
      had.share ||= a.leads.some((x) => isAllocated(t, x.l));
    }
  });
  return { named: [...by.values()], unnamed: unnamed.size };
}

/** Each company the payments reached, with how it is known and what to ask it. */
function askedBlocks(ps: readonly CasePayment[]): Block[] {
  const { named, unnamed } = companies(ps);
  const shares = named.some((c) => [...c.sums.values()].some((s) => s.share));
  return [
    { kind: "heading", level: 2, text: "Who to ask" },
    ...(named.length > 0
      ? [
          {
            kind: "table",
            columns: [
              { title: "Company", width: 0.36, strong: true },
              { title: "Ask who holds the account behind", width: 0.34 },
              { title: "Traced amount there", width: 0.3, right: true },
            ],
            rows: named.map((c) => [
              `${c.name}\n${c.known}`,
              `${c.forward ? "" : "Who paid from: "}${plural(c.addresses.size, "address", "addresses")}, payment${c.payments.length > 1 ? "s" : ""} ${c.payments.join(", ")}`,
              [...c.sums.values()].map((s) => `${s.payment !== null && c.sums.size > 1 ? `Payment ${s.payment}: ` : ""}${exactAmount(s.t, s.amount, s.asset)}${s.share ? " (share)" : ""}`).join("\n"),
            ]),
          } as Block,
        ]
      : [{ kind: "text", text: "No payment reached a company known by name." } as Block]),
    ...(shares ? [{ kind: "text", style: "small", text: "(share): the money was mixed with other money on the way, so the amount is allocated, an estimate." } as Block] : []),
    ...(unnamed > 0 ? [{ kind: "text", style: "small", text: `${plural(unnamed, "address", "addresses")} more, likely of services nobody names here, ${unnamed === 1 ? "is" : "are"} on the pages of their payments: find out who runs them first.` } as Block] : []),
  ];
}

/** The first page: only where the case has several payments. */
export function caseGlance(ps: readonly CasePayment[], unread = 0, request = true): Block[] {
  if (ps.length < 2) return [];
  const total = caseTotal(ps);
  const cautions = new Map<string, string>();
  // By what a check came to: a payment nobody checked is never said as one checked in part.
  const unchecked: number[] = [];
  const partly: number[] = [];
  const unknown: number[] = [];
  const wrong = ps.flatMap((p, k) => (shortFacts(p.t, p.ctx).bad ? [k + 1] : []));
  ps.forEach((p, k) => {
    for (const c of shortCautions(p.t, p.ctx, pastByTrail(p.t))) {
      if (c.line.startsWith("Were the facts checked?")) {
        if (/\? Not checked\.$/.test(c.line)) unchecked.push(k + 1);
        else if (/\? Not (?:known|clear)\.$/.test(c.line)) unknown.push(k + 1);
        else if (!/\? Checked\.$/.test(c.line)) partly.push(k + 1);
        continue;
      }
      cautions.set(c.line, [cautions.get(c.line), formatInt(k + 1)].filter(Boolean).join(", "));
    }
  });
  const priced = ps.some((p) => worthOf(p.t));
  const all = NUMBERS[ps.length] ?? formatInt(ps.length);
  return [
    { kind: "heading", level: 2, text: GLANCE_HEADING },
    // Before anything is read off this page: which of its answers rests on facts a check contradicted.
    ...(wrong.length > 0
      ? [{ kind: "callout", tone: "bad", text: `A check found the facts of payment ${wrong.join(", ")} wrong, or its result different when made again. Do not rely on ${wrong.length > 1 ? "those answers" : "that answer"}: trace ${wrong.length > 1 ? "them" : "it"} again in OpenChainTrail first. ${wrong.length > 1 ? "Their pages say" : "Its page says"} what was found.` } as Block]
      : []),
    {
      kind: "answer",
      text: "total" in total ? `${all} payments, about ${total.total} in all.` : `${all} payments, each traced on its own.`,
      figure: "why" in total ? total.why : null,
      rows: [],
    },
    ...ps.map((p, k) => paymentEntry(p, k + 1)),
    ...(unread > 0 ? [{ kind: "text", style: "warn", text: `${plural(unread, "saved trace")} of this case could not be read and ${unread === 1 ? "is" : "are"} not counted here.` } as Block] : []),
    ...(request ? askedBlocks(ps) : []),
    { kind: "heading", level: 2, text: "What to know before relying on this" },
    {
      kind: "points",
      items: [
        ...(priced ? [{ line: "The dollar amounts are estimates, at the price when each payment was made.", text: "" }] : []),
        ...[...cautions].map(([line, of]) => ({ line: `Payment ${of}: ${line}`, text: "" })),
        ...(unchecked.length > 0 ? [{ line: unchecked.length === ps.length ? "The facts of these payments were not checked." : `The facts of payment ${unchecked.join(", ")} were not checked.`, text: `“Verify facts” in OpenChainTrail checks them against other sources.` }] : []),
        ...(partly.length > 0 ? [{ line: `The facts of payment ${partly.join(", ")} were not all checked: ${partly.length > 1 ? "their pages say" : "its page says"} what was.`, text: "" }] : []),
        ...(unknown.length > 0 ? [{ line: `Whether the facts of payment ${unknown.join(", ")} were checked is not known.`, text: "" }] : []),
        ...(unchecked.length + partly.length + unknown.length + wrong.length > 0 ? [] : [{ line: "The facts of every payment were checked.", text: "Each payment's page says when." }]),
      ],
    },
  ];
}

/** A payment's own page, after its fields and warnings: the answer, who to ask, and what to know. */
export function casePaymentBlocks({ t, ctx }: CasePayment, request: boolean): Block[] {
  const past = pastByTrail(t);
  const under = (b: Block): Block => (b.kind === "heading" ? { ...b, level: 3 } : b);
  return [
    ...(request && past !== "service" && past !== "chain" ? shortRequestBlocks(t, 5).map(under) : []),
    { kind: "heading", level: 3, text: "What to know before relying on this" },
    { kind: "points", items: shortCautions(t, ctx, past) },
  ];
}
