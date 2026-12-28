// The first page of a report on a case with several payments (ADR-0167): what they come to, each payment's
// answer in an entry, whom to ask with what, and what to know before relying on it. Then a page for each
// payment, laid out as page one of its own short report. Every line is a shorter form of what the payment's own
// part says; nothing is added up that could count the same money twice.

import type { CaseTraceView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { exactAmount } from "./export";
import { formatInt, formatUtc, plural } from "./format";
import { type MAsset, type Trace, severalStarts } from "./model";
import { nameInTitle, shortLabel } from "./names";
import { pastByTrail } from "./nextSteps";
import { payoutMatchNotes } from "./payoutMatch";
import type { Block, TraceContext } from "./report";
import { answerBlock, askedPlaces, shortCautions, shortRequestBlocks } from "./reportShort";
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

/** What the payments come to in dollars, or null: where one is not a payment followed forward, has no price, or
 * may hold money another one holds too (a trace taken on from a transaction another trace followed). */
export function caseTotal(ps: readonly CasePayment[]): string | null {
  let cents = 0n;
  const starts = new Set<string>();
  const seen = ps.map((p) => new Set(p.t.flows.map((f) => f.txid)));
  for (const [k, { t }] of ps.entries()) {
    const w = worthOf(t);
    if (t.direction !== "forward" || !w || pastByTrail(t) !== null) return null;
    for (const s of t.starts) {
      if (starts.has(s.txid) || seen.some((x, i) => i !== k && x.has(s.txid))) return null;
      starts.add(s.txid);
    }
    cents += (t.seedAmount * BigInt(w.usd_micros)) / 10n ** BigInt(t.seedAsset.decimals) / 10_000n;
  }
  return dollars(cents, 3);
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
  addresses: number;
  payments: number[];
  sums: Map<string, { asset: MAsset; amount: bigint; t: Trace }>;
}

/** Each company a payment reached by name, with the amounts at it and which payment they are of. */
function companies(ps: readonly CasePayment[]): { named: Company[]; unnamed: number } {
  const by = new Map<string, Company>();
  let unnamed = 0;
  ps.forEach(({ t }, k) => {
    for (const a of askedPlaces(t, (l) => !l.pastChain)) {
      const { l, i } = a.leads[0]!;
      const asked = askedService(t, i).title;
      const name = asked === l.title ? nameInTitle(asked) : asked;
      if (!name) {
        unnamed += 1;
        continue;
      }
      const short = shortLabel(name);
      const c = by.get(short) ?? by.set(short, { name: short, addresses: 0, payments: [], sums: new Map() }).get(short)!;
      c.addresses += 1;
      if (!c.payments.includes(k + 1)) c.payments.push(k + 1);
      const key = `${t.chain}|${l.asset.contract ?? l.asset.symbol}`;
      const had = c.sums.get(key) ?? c.sums.set(key, { asset: l.asset, amount: 0n, t }).get(key)!;
      had.amount += a.leads.reduce((s, x) => s + x.l.amount, 0n);
    }
  });
  return { named: [...by.values()], unnamed };
}

/** Each company the payments reached, once, with what to ask it. */
function askedBlocks(ps: readonly CasePayment[]): Block[] {
  const { named, unnamed } = companies(ps);
  return [
    { kind: "heading", level: 2, text: "Who to ask" },
    ...(named.length > 0
      ? [
          {
            kind: "table",
            columns: [
              { title: "Company", width: 0.28, strong: true },
              { title: "What for", width: 0.44 },
              { title: "Traced amount there", width: 0.28, right: true },
            ],
            rows: named.map((c) => [
              c.name,
              `Who holds the account${c.addresses > 1 ? "s" : ""} behind ${plural(c.addresses, "address", "addresses")}, payment${c.payments.length > 1 ? "s" : ""} ${c.payments.join(", ")}`,
              [...c.sums.values()].map((s) => exactAmount(s.t, s.amount, s.asset)).join("\n"),
            ]),
          } as Block,
        ]
      : [{ kind: "text", text: "No payment reached a company known by name." } as Block]),
    ...(unnamed > 0 ? [{ kind: "text", style: "small", text: `${plural(unnamed, "address", "addresses")} more, likely of services nobody names here, ${unnamed === 1 ? "is" : "are"} on the pages of their payments: find out who runs them first.` } as Block] : []),
  ];
}

/** The first page: only where the case has several payments. */
export function caseGlance(ps: readonly CasePayment[], unread = 0, request = true): Block[] {
  if (ps.length < 2) return [];
  const total = caseTotal(ps);
  const cautions = new Map<string, string>();
  const facts: number[] = [];
  ps.forEach((p, k) => {
    for (const c of shortCautions(p.t, p.ctx, pastByTrail(p.t))) {
      if (c.line.startsWith("Were the facts checked?")) {
        if (!/\? Checked\.$/.test(c.line)) facts.push(k + 1);
        continue;
      }
      cautions.set(c.line, [cautions.get(c.line), formatInt(k + 1)].filter(Boolean).join(", "));
    }
  });
  const priced = ps.some((p) => worthOf(p.t));
  const backward = ps.filter((p) => p.t.direction === "backward").length;
  const all = NUMBERS[ps.length] ?? formatInt(ps.length);
  return [
    { kind: "heading", level: 2, text: GLANCE_HEADING },
    {
      kind: "answer",
      text: total ? `${all} payments, about ${total} in all.` : `${all} payments, each traced on its own.`,
      figure: total ? null : `${backward > 0 ? "" : "Their amounts are not added up: a price is missing, or two of them may hold the same money."}` || null,
      rows: [],
    },
    ...ps.map((p, k) => paymentEntry(p, k + 1)),
    ...(unread > 0 ? [{ kind: "text", style: "warn", text: `${plural(unread, "saved trace")} of this case could not be read and ${unread === 1 ? "is" : "are"} not counted here.` } as Block] : []),
    ...(request ? askedBlocks(ps) : []),
    { kind: "heading", level: 2, text: "What to know before relying on this" },
    {
      kind: "points",
      items: [
        ...(priced ? [{ line: "The dollar amounts are estimates", text: "at the price when each payment was made; a dollar coin is counted as a dollar." }] : []),
        ...[...cautions].map(([line, of]) => ({ line: `Payment ${of}: ${line}`, text: "" })),
        ...(facts.length > 0 ? [{ line: `The facts of payment ${facts.join(", ")} were not all checked.`, text: "Each payment's page says what was." }] : [{ line: "The facts of every payment were checked.", text: "Each payment's page says when." }]),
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
