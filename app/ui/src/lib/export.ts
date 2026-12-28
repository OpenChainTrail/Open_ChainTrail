// Exports: the full report (JSON), leads (CSV) and the graph (PNG).
//
// Every function takes any trace (Bitcoin or account view, or the model). Bitcoin exports
// are as before (BTC columns); Ethereum and Tron exports say the asset of every amount, its
// seed equivalent and the allocation rule.

import { bridgeExitText } from "./bridge";
import { busyStartNote } from "./busyStart";
import { call, isDesktop } from "../api/client";
import type { StatusView, Verification } from "../api/types";
import { DEMO_TEXT, isDemo } from "./demo";
import { type ImportedMark, importedFileText } from "./imported";
import { csvCell, formatShare, formatUnits, formatUtc, plainUnits } from "./format";
import type { AnyTrace } from "./graph";
import { categoryName, describeClaim, historyLimit } from "./meaning";
import { leadCategory } from "./leadNames";
import {
  type MAsset,
  type MBridgeExit,
  type Trace,
  RULE_HELP,
  RULE_NAMES,
  allocationTag,
  assetKey,
  certainPart,
  isAllocated,
  nameRecord,
  toTrace,
  fileSeed,
  isAtStart,
  saysConfidence,
  leadShare,
  leadKind,
  traceHops,
} from "./model";
import { labelCaution, labelStatement } from "./labelBasis";
import { leadPayment } from "./routeTable";
import { type FetchedPacks, fetchedPacks, fetchedPacksNote } from "./labelUpdate";

/** An exact amount in words: all 8 decimals for BTC (as before), every significant one else. */
function exact(t: Trace, amount: bigint, a: MAsset = t.seedAsset): string {
  return `${formatUnits(amount, a.decimals, t.chain === "bitcoin" ? 8 : 2)} ${a.symbol}`;
}

/**
 * Saves a file and says where it went. The desktop app asks where to save it (a save
 * dialog opening in Downloads); a browser downloads it.
 */
export async function download(name: string, data: BlobPart, type: string): Promise<string> {
  const blob = new Blob([data], { type });
  if (isDesktop) {
    const { invoke } = await import("@tauri-apps/api/core");
    const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
    const path = await invoke<string | null>("save_export", { req: { name, bytes } });
    return path ? `Saved to ${path}` : "Not saved (cancelled).";
  }
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return `Downloaded ${name} (see your browser's downloads).`;
}

/** The leads that stopped at a wallet with more movements than the trace reads. */
function tooBusyLeads(t: Trace): Trace["leads"] {
  return t.leads.filter((l) => l.kind.kind === "unexplored" && historyLimit(l.kind.stop) !== null);
}

/** Where the trace met its own limit at a wallet too busy to read through: a finished answer, not a
 * missing one (a retry gives the same), so it is said calmly, once, and never keeps a result from
 * being kept or opened again. */
export function limitNotes(view: AnyTrace): string[] {
  const t = toTrace(view);
  return limitText(t, tooBusyLeads(t));
}

/** The same where the busy address paid has its own notice (ADR-0066: the Story, the reports), which
 * says this already: only the other wallets. */
export function otherLimitNotes(t: Trace): string[] {
  const start = busyStartNote(t);
  return limitText(t, start?.stopped ? tooBusyLeads(t).filter((l) => l.address !== start.found.address) : tooBusyLeads(t));
}

function limitText(t: Trace, busy: Trace["leads"]): string[] {
  if (busy.length === 0) return [];
  const places = new Set(busy.map((l) => l.address)).size;
  const amount = exact(
    t,
    busy.reduce((a, l) => a + l.equiv, 0n),
  );
  const wallets = places === 1 ? "a wallet" : `${places} wallets`;
  return [
    `${amount} was not followed past ${wallets} with more movements than this trace reads. ${places === 1 ? "A wallet that busy can be" : "Wallets that busy can be"} an exchange's or another service's; nothing here says whose. Tracing again with the same settings gives the same result; a higher history limit may go further.`,
  ];
}

/** What makes a trace incomplete: stopped early, or branches lost to data errors. Tracing again can
 * complete it, so such a result is not kept for reopening. */
export function partialNotes(view: AnyTrace): string[] {
  const t = toTrace(view);
  const leads = t.leads;
  const open = (reason: string) => leads.filter((l) => l.kind.kind === "unexplored" && l.kind.stop.reason === reason);
  const sum = (ls: typeof leads) => ls.reduce((a, l) => a + l.equiv, 0n);
  const notes: string[] = [];
  const stopped = open("stopped");
  if (stopped.length > 0)
    notes.push(
      `PARTIAL RESULTS: the trace was stopped early; ${stopped.length} branch${stopped.length === 1 ? "" : "es"} (${exact(t, sum(stopped))}, ${formatShare(sum(stopped), t.shareBase)} of the traced amount) were still open.`,
    );
  // A wallet too busy to read through is a limit, not a failed read (`limitNotes`).
  const busy = tooBusyLeads(t);
  const errors = open("error").filter((l) => !busy.includes(l));
  if (errors.length > 0)
    notes.push(
      `INCOMPLETE: ${errors.length} branch${errors.length === 1 ? "" : "es"} (${exact(t, sum(errors))}) could not be followed because of data errors; trace again to retry them.`,
    );
  return notes;
}

/** `demo`: a file saved in the demo says so in its name, as the reports do (CSV, JSON, PNG, ZIP). */
export function baseName(t: Trace, demo: boolean = isDemo()): string {
  const parts = fileSeed(t).split(/[^0-9a-zA-Z]+/).filter(Boolean);
  const seed = [parts[0]?.slice(0, 16), ...parts.slice(1).map((p) => p.slice(0, 12))].filter(Boolean).join("-");
  return `${demo ? "DEMO-" : ""}${t.chain === "bitcoin" ? `OpenChainTrail-${t.direction}-${seed}` : `OpenChainTrail-${t.chain}-${t.direction}-${seed}`}`;
}

/**
 * What a lead's amount rests on, in words (the CSV's amount_basis and the PDF report): an
 * on-chain amount, or an allocation after mixing or a swap (with the part that is traced
 * funds whatever the rule, where known).
 */
export function amountBasis(t: Trace, l: Trace["leads"][number], /** A report's number, "3,641.4323"; a data file's has no commas. */ read = false): string {
  if (t.chain === "bitcoin") return l.mixed_in ? `pro-rata share (funds mixed in ${l.mixed_in})` : "on-chain (unmixed)";
  if (!isAllocated(t, l))
    return l.mixed_in
      ? `on-chain whatever the rule (other funds mixed in ${l.mixed_in} were too little to replace any of it)`
      : "on-chain (unmixed)";
  const part = certainPart(l);
  return `${allocationTag(t)}${l.mixed_in ? ` (funds mixed or swapped in ${l.mixed_in})` : ""}${part !== null ? `; at least ${read ? exact(t, part, l.asset) : `${plainUnits(part, l.asset.decimals)} ${l.asset.symbol}`} of it whatever the rule` : ""}`;
}

/** An exact amount with its symbol (all 8 decimals for BTC, every significant one else). */
export function exactAmount(t: Trace, amount: bigint, a: MAsset = t.seedAsset): string {
  return exact(t, amount, a);
}

/** Said inside a JSON or CSV file saved in the demo: its name can be changed. */
export const DEMO_FILE = `DEMO, not a real trace. ${DEMO_TEXT.replace("This report was", "This file was")}`;

/** Who made an export, when, from what data and with which settings. */
export interface Provenance {
  /** Only in a file saved in the demo: that it is not a real trace, as the reports say. */
  demo?: string;
  /** Only of a trace that came in with an imported case file: that this computer did not make it, and
   * whether its facts were checked here (ADR-0088), as the reports say. */
  imported?: string;
  generated_at: string;
  app: string;
  app_version: string | null;
  data_source: string | null;
  /** `digest`: SHA3-256 of the label data the trace used (from its record); `label_file`: the fetched
   * file some of its packs came with (ADR-0130). */
  label_data: { packs: number; labelled_addresses: number; digest?: string; label_file?: FetchedPacks } | null;
  /** When the trace itself ran (an export can be made later, from a saved trace). */
  traced_at: string | null;
  /** The chain tip when the trace finished: nothing it read is in a later block. */
  chain_tip: number | null;
  settings: string;
  notes: string[];
}

export async function status(): Promise<StatusView | null> {
  try {
    return await call("status", {});
  } catch {
    return null;
  }
}

/** Said with the step limit where the trace shows more steps than it: "at most 8 steps" beside a
 * lead 14 steps away read as a contradiction. */
function peelNote(t: Trace): string {
  return traceHops(t) > t.config.maxHops && t.flows.some((f) => f.peel) ? " (steps along a peel chain are not counted)" : "";
}

/** The trace's settings in words, e.g. "forward from …, at most 8 steps from the start, …". */
export function settingsText(view: AnyTrace): string {
  const t = toTrace(view);
  const c = t.config;
  let parts: string[];
  if (t.source.kind === "bitcoin") {
    const r = t.source.view.report;
    parts = [
      `${r.direction} from ${r.seed}`,
      `traced amount ${exact(t, t.seedAmount)}`,
      `at most ${r.config.max_hops} step${r.config.max_hops === 1 ? "" : "s"}${peelNote(t)} from the start`,
      `max transactions ${r.config.max_txs}`,
      `branches under ${exact(t, t.minAmount)} not followed`,
      `address checks ${r.config.check_addresses ? "on" : "off"}`,
      `allocation ${r.allocation}`,
    ];
  } else {
    const r = t.source.view.report;
    parts = [
      `${r.direction} on ${r.chain} from ${r.seed}`,
      `traced amount ${exact(t, t.seedAmount)}${t.seedAsset.contract ? ` (token contract ${t.seedAsset.contract})` : ""}`,
      `at most ${r.config.max_hops} step${r.config.max_hops === 1 ? "" : "s"}${peelNote(t)} from the start`,
      `max addresses ${r.config.max_addresses}`,
      `history limit ${r.config.max_history} movements per address`,
      `branches under ${exact(t, t.minAmount)} not followed`,
      `address checks ${r.config.check_addresses ? "on" : "off"}`,
      `allocation rule ${RULE_NAMES[t.rule]}${t.rule === "poison" ? " (amounts are upper bounds)" : ""}`,
    ];
  }
  if (c.seedShare !== null)
    parts.push(
      c.continuedFrom
        ? `continued from the trace of ${c.continuedFrom}, following only its share of the seed`
        : `continued from an earlier trace, following only its share of the seed`,
    );
  else if (c.continuedFrom) parts.push(`continued from the trace of ${c.continuedFrom}`);
  if (c.mixedIn) parts.push(`funds already mixed in ${c.mixedIn}`);
  const asOf = t.source.view.report.config.as_of_height;
  if (asOf !== null && asOf !== undefined)
    parts.push(`as of block ${asOf}: later transactions ignored (address activity, contract checks and labels current when run)`);
  return parts.join("; ");
}

export function provenance(view: AnyTrace, s: StatusView | null, generated = new Date(), demo: boolean = isDemo(), mark?: ImportedMark): Provenance {
  const t = toTrace(view);
  // The trace's own record says what it was made with; traces from before it existed fall
  // back to what the app uses now.
  const d = t.source.view.data;
  const at = t.source.view.generated_at;
  const fetched = d ? fetchedPacks(d.labels) : null;
  return {
    ...(demo ? { demo: DEMO_FILE } : {}),
    ...(mark ? { imported: importedFileText(mark) } : {}),
    generated_at: formatUtc(generated.getTime() / 1000),
    app: "OpenChainTrail",
    app_version: d?.app_version ?? s?.version ?? null,
    data_source:
      d?.source ??
      (t.chain === "bitcoin" ? s?.provider : s?.account_sources?.find((x) => x.chain === t.chain)?.name) ??
      null,
    label_data: d
      ? { packs: d.labels.packs.length, labelled_addresses: d.labels.labelled_addresses, digest: d.labels.digest, ...(fetched ? { label_file: fetched } : {}) }
      : s
        ? { packs: s.packs, labelled_addresses: s.labelled_addresses }
        : null,
    traced_at: at ? formatUtc(at) : null,
    chain_tip: d?.tip_height ?? null,
    settings: settingsText(t),
    notes: [
      ...partialNotes(t),
      ...limitNotes(t),
      "Leads are leads, not proof: anything inferred or taken from a label is marked as such.",
      t.chain === "bitcoin"
        ? "Where traced funds were mixed with other funds, amounts are pro-rata shares (see mixed_in on each lead)."
        : `Where traced funds were mixed with other funds or swapped, amounts are allocations under the ${RULE_NAMES[t.rule]} rule (see mixed_in on each lead): ${RULE_HELP[t.rule]} Every amount is in base units of its asset (a decimal string); seed_equivalent is the share of the traced amount a lead stands for, in the traced asset.`,
    ],
  };
}

export async function exportJson(view: AnyTrace, verification?: Verification | null, mark?: ImportedMark): Promise<string> {
  const t = toTrace(view);
  return download(`${baseName(t)}.json`, jsonExportText(t, verification, await status(), new Date(), mark), "application/json");
}

/** The JSON export's text: who made it and with what, the trace as found, and a facts check
 * of it when one is given. */
export function jsonExportText(view: AnyTrace, verification: Verification | null | undefined, s: StatusView | null, generated = new Date(), mark?: ImportedMark): string {
  const t = toTrace(view);
  const body = { chaintrail_export: provenance(t, s, generated, isDemo(), mark), ...t.source.view, ...(verification ? { verification } : {}) };
  return JSON.stringify(body, null, 2);
}

/** The start of an export's file name: the chain, the direction and the seed, shortened. */
export function exportBaseName(view: AnyTrace): string {
  return baseName(toTrace(view));
}

/** A share as a plain fraction with 6 decimals ("0.777100"), from integers only. */
export function plainShare(part: number | bigint, total: number | bigint): string {
  const p = typeof part === "bigint" ? part : BigInt(Math.trunc(part));
  const t = typeof total === "bigint" ? total : BigInt(Math.trunc(total));
  if (t <= 0n) return "0.000000";
  // A negative part (the "counted twice" row) keeps its sign; the size rounds half up.
  const neg = p < 0n;
  const a = neg ? -p : p;
  const millionths = (a * 2_000_000n + t) / (2n * t);
  const text = `${millionths / 1_000_000n}.${(millionths % 1_000_000n).toString().padStart(6, "0")}`;
  return neg && millionths > 0n ? `-${text}` : text;
}

/**
 * One row per lead, header on the first row, plain numbers (no digit grouping, shares as
 * fractions) so data tools and spreadsheets read it directly. With `meta`, every row also
 * says when, with what and how the trace was made. Bitcoin: amounts in BTC. Ethereum and
 * Tron: every row says its asset (and token contract), the amount in that asset, its seed
 * equivalent and the allocation rule.
 */
/** A lead's bridge deposits (ADR-0025) and withdrawals (ADR-0027), each as its headline and how it is known. */
function bridgeCell(exits: MBridgeExit[] | undefined): string {
  return (exits ?? [])
    .map((e) => {
      const x = bridgeExitText(e);
      return [`${x.kind} ${x.headline}`, ...x.details].join("; ");
    })
    .join(" | ");
}

/** A label's statement and caution as cells (ADR-0083); empty for no label or an older trace. */
function recordCells(record: ReturnType<typeof nameRecord>): string[] {
  if (!record) return ["", ""];
  const { label, from } = record;
  const says = `${from ? `On another address, ${from}: ` : ""}${labelStatement(label)}${label.named_by ? ` The name is ${label.named_by}'s.` : ""}`;
  return [says, labelCaution(label) ?? ""];
}

/** The leads as a table (the CSV's and the Excel export's "Leads" sheet): its header and rows,
 * every amount an exact plain decimal string. */
export function leadsTable(view: AnyTrace, meta?: Provenance): { header: string[]; rows: (string | number)[][] } {
  const t = toTrace(view);
  const account = t.chain !== "bitcoin";
  const header = [
    "lead",
    "kind",
    "category",
    "address",
    "transaction",
    "identified_by",
    ...(account ? ["asset", "asset_contract", "amount", "seed_equivalent", "seed_asset"] : ["amount_btc"]),
    "share_of_traced",
    "hops",
    "first_seen_utc",
    "confidence",
    "basis",
    "amount_basis",
    ...(account ? ["allocation_rule"] : ["coin"]),
    "path",
    "largest_transfer",
    "all_transactions",
    "evidence_or_source",
    "address_labels",
    "label_stated_by",
    "label_caution",
    ...(account ? ["bridge_deposits"] : []),
    ...(meta ? META_COLUMNS : []),
  ];
  const col = (name: string) => header.indexOf(name);
  // Labels on a lead's own address (a sanctioned person's deposit at an exchange, say), so
  // a records request built from the CSV does not lose them.
  const labelsOf = (l: (typeof t.leads)[number]) =>
    l.address
      ? t.labelsSeen
          .filter((s) => s.address === l.address)
          .map((s) => `${s.entity} (${categoryName(s.category)}${s.claim.kind === "attribution" ? `, ${s.claim.confidence} confidence, ${s.claim.source}` : ""})`)
          .join(" | ")
      : "";
  const status = [...partialNotes(t), ...limitNotes(t)].join(" ") || "complete within its limits";
  // Every transfer into an endpoint address (forward) or out of a source (backward), oldest
  // first: the lead's own transaction is on its shortest route, which can be a small test
  // payment before the main deposit.
  const forward = t.direction === "forward";
  const mine = (l: (typeof t.leads)[number], f: (typeof t.flows)[number]) =>
    (forward ? f.to : f.from) === l.address && (!account || assetKey(f.asset) === assetKey(l.asset));
  const transfers = (l: (typeof t.leads)[number]) => {
    if (l.kind.kind !== "endpoint" || !l.address) return "";
    const seen = new Map<string, number>();
    for (const f of t.flows) if (mine(l, f) && !seen.has(f.txid)) seen.set(f.txid, f.time ?? Infinity);
    return [...seen].sort((x, y) => x[1] - y[1]).map(([x]) => x).join(" ");
  };
  // The transfer that carried most of an endpoint's amount (the lead's own transaction is on
  // its shortest route, which may be a small test payment).
  const largest = (l: (typeof t.leads)[number]) => {
    if (l.kind.kind !== "endpoint" || !l.address) return "";
    const by = new Map<string, bigint>();
    for (const f of t.flows) if (mine(l, f)) by.set(f.txid, (by.get(f.txid) ?? 0n) + f.amount);
    return [...by].sort((x, y) => (y[1] > x[1] ? 1 : y[1] < x[1] ? -1 : 0))[0]?.[0] ?? "";
  };
  const basisOf = (l: (typeof t.leads)[number]) => amountBasis(t, l);
  const rows: (string | number)[][] = t.leads.map((l, i) => {
    const c = describeClaim(l.claim);
    const paid = leadPayment(t, i);
    return [
      l.title,
      leadKind(t, l),
      l.category ? leadCategory(l) : "",
      l.address ?? "",
      paid.txid ?? "",
      paid.identifiedBy ?? "",
      ...(account
        ? [l.asset.full ?? l.asset.symbol, l.asset.contract ?? "", plainUnits(l.amount, l.asset.decimals), plainUnits(l.equiv, t.seedAsset.decimals), t.seedAsset.symbol]
        : [plainUnits(l.amount, 8)]),
      // Money counted at another start is no share of anything (ADR-0095).
      isAtStart(l) ? "" : plainShare(l.equiv, t.shareBase),
      l.hops,
      paid.time !== null ? formatUtc(paid.time) : "",
      // Nothing at an end not followed: that the trace stopped is certain, not the end.
      saysConfidence(l) ? l.confidence : "",
      saysConfidence(l) ? c.kind : "",
      basisOf(l),
      ...(account ? [RULE_NAMES[t.rule]] : [l.txid && l.vout !== null && l.vout !== undefined ? `${l.txid}:${l.vout}` : ""]),
      l.path.join(" > "),
      largest(l),
      transfers(l),
      [...c.evidence, c.url ?? ""].filter(Boolean).join(" | "),
      labelsOf(l),
      // The lead's label as its own page states it, and what it does not establish (ADR-0083).
      ...recordCells(nameRecord(t, l)),
      ...(account ? [bridgeCell(l.bridgeExits)] : []),
      ...(meta ? metaCells(meta, status) : []),
    ];
  });
  // What is not a lead, so the amounts add up to the traced amount.
  const extra = (name: string, amount: bigint, why: string) => {
    const row: (string | number)[] = new Array(header.length).fill("");
    row[0] = name;
    row[1] = "not a lead";
    if (account) {
      row[col("asset")] = t.seedAsset.symbol;
      row[col("asset_contract")] = t.seedAsset.contract ?? "";
      row[col("amount")] = plainUnits(amount, t.seedAsset.decimals);
      row[col("seed_equivalent")] = plainUnits(amount, t.seedAsset.decimals);
      row[col("seed_asset")] = t.seedAsset.symbol;
      row[col("allocation_rule")] = RULE_NAMES[t.rule];
    } else row[col("amount_btc")] = plainUnits(amount, 8);
    row[col("share_of_traced")] = plainShare(amount, t.shareBase);
    row[col("evidence_or_source")] = why;
    if (meta) row.splice(header.length - META_COLUMNS.length, META_COLUMNS.length, ...metaCells(meta, status));
    return row;
  };
  if (t.belowThreshold > 0n)
    rows.push(
      extra(
        "Small branches not followed",
        t.belowThreshold,
        account
          ? `branches under ${plainUnits(t.minAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}; the largest are listed with their transactions in the JSON export (small_branches)`
          : `branches under ${plainUnits(t.minAmount, 8)} BTC; the largest are listed with their coins in the JSON export (small_branches)`,
      ),
    );
  if (t.fees > 0n) rows.push(extra("Fees", t.fees, "transaction fees paid from the traced funds (and rounding)"));
  if (t.overAllocated > 0n)
    rows.push(
      extra(
        "Counted twice (replay corrections)",
        -t.overAllocated,
        "a branch already followed got slightly less on a later replay of its address: counted twice above, taken off here",
      ),
    );
  return { header, rows };
}

export function leadsCsv(view: AnyTrace, meta?: Provenance): string {
  const { header, rows } = leadsTable(view, meta);
  return [header, ...rows].map((row) => row.map(csvCell).join(",")).join("\r\n") + "\r\n";
}

/** Provenance columns of the CSV (on every row). */
const META_COLUMNS = [
  "generated_utc",
  "traced_utc",
  "app_version",
  "data_source",
  "chain_tip_height",
  "label_data_sha3",
  "trace_settings",
  "trace_status",
];

function metaCells(meta: Provenance, status: string): string[] {
  const fetched = meta.label_data?.label_file;
  return [
    meta.generated_at,
    meta.traced_at ?? "",
    meta.app_version ?? "",
    `${meta.data_source ?? "unknown source"}${meta.label_data ? `; labels: ${meta.label_data.packs} packs, ${meta.label_data.labelled_addresses} addresses${fetched ? `, ${fetchedPacksNote(fetched)}` : ""}` : ""}`,
    meta.chain_tip !== null ? String(meta.chain_tip) : "",
    meta.label_data?.digest ?? "",
    meta.settings,
    [meta.demo, meta.imported, status].filter(Boolean).join(" "),
  ];
}

/** The CSV with provenance columns on every row. */
export function leadsCsvWithProvenance(view: AnyTrace, meta: Provenance): string {
  return leadsCsv(view, meta);
}

export async function exportCsv(view: AnyTrace, mark?: ImportedMark): Promise<string> {
  const t = toTrace(view);
  const s = await status();
  // A byte-order mark so spreadsheet programs read the file as UTF-8 ("Zürich").
  const csv = leadsCsvWithProvenance(t, provenance(t, s, new Date(), isDemo(), mark));
  return download(`${baseName(t)}-leads.csv`, "\uFEFF" + csv, "text/csv;charset=utf-8");
}

/** Leads listed under the graph in the PNG; the rest are in the CSV and JSON. */
const PNG_LEADS = 15;

/** A lead's line under a saved picture of the graph. Its time is that of the payment into the end, as every
 * report and the CSV give it: a deposit address is known by its sweep, and the sweep's hour stood here once. */
export function pngLeadLine(t: Trace, lead: number, place: number): string {
  const l = t.leads[lead]!;
  const account = t.chain !== "bitcoin";
  const { time } = leadPayment(t, lead);
  return `${place}. ${exact(t, l.amount, l.asset)}${account && assetKey(l.asset) !== assetKey(t.seedAsset) ? ` (= ${exact(t, l.equiv)} of the traced amount)` : ""} (${leadShare(t, l) ?? "counted at another start"}): ${l.title}${saysConfidence(l) ? `; ${l.confidence} confidence, ${describeClaim(l.claim).kind.toLowerCase()}` : ""}${isAllocated(t, l) && (account || l.mixed_in) ? `, ${allocationTag(t)}` : ""}${l.address ? `; ${l.address}` : ""}${time !== null ? `; ${formatUtc(time)}` : ""}`;
}

/** Saves the graph image with a header (what was traced, when, what is hidden, whether it
 * is complete) and the largest leads; `null` if there is nothing to save. */
export function exportPng(view: AnyTrace, dataUrl: string, drawnNote: string, mark?: ImportedMark): Promise<string> | null {
  const data = dataUrl.split(",")[1] ?? "";
  if (!data) return null;
  const t = toTrace(view);
  return (async () => {
    const meta = provenance(t, await status(), new Date(), isDemo(), mark);
    const img = new Image();
    img.src = dataUrl;
    await img.decode();
    const leads = t.leads
      .map((l, i) => ({ l, i }))
      .sort((a, b) => (b.l.equiv > a.l.equiv ? 1 : b.l.equiv < a.l.equiv ? -1 : 0))
      .slice(0, PNG_LEADS);
    const account = t.chain !== "bitcoin";
    const lines = [
      `OpenChainTrail trace${account ? ` (${t.chain})` : ""}: ${t.direction} from ${t.seed}`,
      `Traced amount ${exact(t, t.seedAmount)}. ${meta.traced_at ? `Traced ${meta.traced_at}` : `Generated ${meta.generated_at}`}${meta.app_version ? ` with OpenChainTrail ${meta.app_version}` : ""}${meta.data_source ? ` from ${meta.data_source}` : ""}${meta.chain_tip !== null ? `, chain tip block ${meta.chain_tip}` : ""}${meta.label_data?.digest ? `, label data SHA3 ${meta.label_data.digest.slice(0, 16)}…${meta.label_data.label_file ? ` (${fetchedPacksNote(meta.label_data.label_file, true)})` : ""}` : ""}. Settings: ${meta.settings}.`,
      meta.imported ?? "",
      ...partialNotes(t),
      ...limitNotes(t),
      drawnNote,
      account
        ? `Leads are leads, not proof. Amounts after mixing or a swap are allocations under the ${RULE_NAMES[t.rule]} rule${t.rule === "poison" ? " (upper bounds)" : ""}. Dashed outline: identified by inference. Outer ring: named from a third-party label.`
        : "Leads are leads, not proof. Amounts after mixing are pro-rata shares. Dashed outline: identified by inference. Outer ring: named from a third-party label.",
      ...(t.graph.edges.some((e) => e.role.role === "bridge")
        ? [
            "Dash-dot lines are cross-chain links from a bridge to who its record names on the other chain; the words on each say how far that is known (arrived, recorded, not delivered, not known).",
          ]
        : []),
      `Largest leads (${leads.length} of ${t.leads.length}; all are in the CSV and JSON exports):`,
      ...leads.map(({ i }, k) => pngLeadLine(t, i, k + 1)),
    ].filter(Boolean);
    const scale = Math.max(1, Math.min(2, img.width / 1200));
    const lineH = 22 * scale;
    const width = Math.max(img.width, Math.round(1200 * scale));
    const font = (bold: boolean) => `${bold ? "bold " : ""}${Math.round(15 * scale)}px "Atkinson Hyperlegible Next", sans-serif`;
    // Wrap each line to the image width.
    const measure = document.createElement("canvas").getContext("2d");
    if (!measure) return "The image could not be made in this window.";
    const wrapped: { text: string; bold: boolean }[] = [];
    const partial = new Set([...partialNotes(t), ...(meta.imported ? [meta.imported] : [])]);
    lines.forEach((t, k) => {
      const bold = k === 0 || partial.has(t);
      measure.font = font(bold);
      let row = "";
      for (const word of t.split(" ")) {
        const next = row ? `${row} ${word}` : word;
        if (row && measure.measureText(next).width > width - 32 * scale) {
          wrapped.push({ text: row, bold });
          row = word;
        } else row = next;
      }
      wrapped.push({ text: row, bold });
    });
    const head = Math.round((wrapped.length + 1) * lineH);
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = img.height + head;
    const ctx = canvas.getContext("2d");
    if (!ctx) return "The image could not be made in this window.";
    const css = getComputedStyle(document.documentElement);
    ctx.fillStyle = css.getPropertyValue("--surface").trim() || "#ffffff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = css.getPropertyValue("--ink").trim() || "#000000";
    wrapped.forEach((l, k) => {
      ctx.font = font(l.bold);
      ctx.fillText(l.text, 16 * scale, (k + 1) * lineH);
    });
    ctx.drawImage(img, 0, head);
    const blob = await new Promise<Blob | null>((ok) => canvas.toBlob(ok, "image/png"));
    if (!blob) return "The image could not be made (the graph may be too large); use the CSV or JSON export.";
    return download(`${baseName(t)}.png`, blob, "image/png");
  })();
}
