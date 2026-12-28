// The PDF report's content (ADR-0014): one trace, or a whole case, as a list of blocks that
// `pdf.ts` lays out on pages. Kept apart from the layout so what the report says can be
// checked in tests.
//
// What it says comes from the same model and wording as the screen and the CSV (`model.ts`,
// `meaning.ts`, `export.ts`): every lead states the basis of its identification (on-chain
// fact, inferred, label) and of its amount (on-chain or an allocation), never more. The
// investigator's own notes are set apart and marked as theirs.
//
// A case report (ADR-0036 stage 5) can leave parts out by the investigator's choice
// (`REPORT_SECTIONS`). It then says which, and warnings are in no part: a trace's partial
// notice, its verification and its accounting are printed whatever is picked. The same blocks
// are laid out as a PDF (`pdf.ts`) or written as an HTML file (`html.ts`).

import { busyStartNote, busyStartReportLines } from "./busyStart";
import { payoutChainNotes } from "./payoutChain";
import { feePayerNotes } from "./feePayer";
import { SWAP_PAYEES_HEADING, SWAP_PAYEES_MEANS, swapPayeeNotes, swapPayeesLine } from "./swapPayees";
import { paysIntoNotes } from "./paysInto";
import { restoreWorth } from "./worth";
import { groupLeads } from "./leadGroups";
import { nameOutsideCheck } from "./nameOutsideCheck";
import { heldMeaning, swapNotes } from "./swaps";
import { MATCHED_START_TEXT, MATCHED_START_TITLE, payoutMatchNotes } from "./payoutMatch";
import { type FreezeReading, freezeRouteBlocks } from "./freezeRoute";
import { lookalikeReportLines } from "./lookalike";
import { FACT_CHECKS, NOT_A_PROMISE, TRIED, factCheckLine, itemsForRules, rateText } from "./accuracy";
import { bridgeExitText, cap } from "./bridge";
import type { Annotation, CaseAbout, CaseFile, CasePicture, CaseTraceView, PictureFormat, Verification } from "../api/types";
import { OWN_GUIDE, OWN_HEADING, SUPPLIED_GUIDE, SUPPLIED_HEADING, inOrder, pictureCaption, pictureTitle, placeInTrace } from "./snips";
import { DEMO_TEXT, DEMO_TITLE, isDemo } from "./demo";
import { depositCodeList } from "./depositCode";
import { keyPacks } from "./keyName";
import { aboutBlocks, traceAboutBlocks } from "./reportAbout";
import { CHAIN_NAMES } from "./assets";
import { ALWAYS_IN_REPORT, REPORT_SECTIONS, type ReportSection, routeLeads } from "./reportSections";
import { ANSWER_GUIDE, answerBlocks, graphBlocks, listingBlocks, requestBlocks, routeBlocks, statBlocks, transferBlocks } from "./reportParts";
import { startLabelText } from "./labelNotes";
import { type PastService, RECOVERY_SCAM, pastServiceNote, warnsOfRecovery, pastByTrail } from "./nextSteps";
import type { GraphPicture } from "./reportGraph";
import type { BarTone, Tone } from "./reportStyle";
import { savedLook } from "./autoLook";
import { type ImportedMark, importedMark, importedReportText } from "./imported";
import { type CaseCheck, type CaseVerifications, CHECKED, LEVEL_NAMES, type VerificationRecord, byLevel, checkLine, verificationText } from "./caseChecks";
import { amountBasis, exactAmount, otherLimitNotes, partialNotes, settingsText } from "./export";
import { formatInt, formatShare, formatUnits, formatUtc, formatUtcDate } from "./format";
import { AMBER, DANGER, MUTED, OK } from "./reportStyle";
import type { AnyTrace } from "./graph";
import { versionText } from "./madeWith";
import { AT_START_NAME, CONFIDENCE_MEANING, CONFIDENCE_NAMES, atStartText, categoryName, describeClaim, knownAtStop } from "./meaning";
import { leadCategory } from "./leadNames";
import { quoted, shortLabel } from "./names";
import { amountAbove, PAYMENTS_HEADING, paymentBlocks } from "./reportPayment";
import { leadPayment } from "./routeTable";
import { linksAt, linksText } from "./links";
import { nameFromText } from "./namedBy";
import { readInPartLines } from "./readInPart";
import { startsNote } from "./starts";
import {
  type MLead,
  type Trace,
  LABEL_PLACE_WORDS,
  RULE_HELP,
  RULE_NAMES,
  assetKey,
  certainPart,
  foundBySpend,
  isAllocated,
  itemsOf,
  labelPlace,
  labelRecord,
  nameRecord,
  saysConfidence,
  toTrace,
  traceLabels,
  countedTwice,
  isAtStart,
  leadShare,
  severalStarts,
  leadKind,
} from "./model";
import { basisTag, labelCaution, labelStatement } from "./labelBasis";
import { CONFIDENCE_NAMES as FINDING_CONFIDENCE, recordLine } from "./memory";
import { SIMPLE_REPORT_TITLE, writtenSimply } from "./findingForm";
import { type Rule, claimRule, edgeReasons, leadReasons, ruleById, rulesVersionNote, sectionText } from "./rules";
import { SEVERITY_NAMES, VERIFICATION_GUIDE, notRemadeText, tallies, verdict, whenAndWhere } from "./verification";
import { PACK_FILES, fetchedPacksText, packFrom } from "./labelUpdate";

export type TextStyle = "normal" | "bold" | "small" | "warn";

export type Block =
  | { kind: "title"; text: string }
  /** The report's first lines (ADR-0058): what it is, what it is about, and a few facts about
   * how it was made. */
  | { kind: "cover"; title: string; subtitle: string; meta: { label: string; value: string }[] }
  /** Key figures side by side, each with the words that say what it counts. */
  | { kind: "stats"; items: { label: string; value: string; detail: string; accent: string; /** The words are a list of names, said in full elsewhere: a tile may cut it. */ list?: boolean }[] }
  /** A sentence set apart in a panel: the answer, or something the reader must not miss. */
  /** `flow`: may go on over a page after four lines (the short report, where nothing else fits). */
  | { kind: "callout"; tone: Tone; text: string; flow?: boolean }
  /** The trace's graph as a picture (`reportGraph.ts`), with what it shows said under it. */
  | { kind: "graph"; title: string; picture: GraphPicture; caption: string[]; /** Drawn smaller, up to 1: the smallest size that still reads. The short report, where it then fits. */ small?: number }
  /** A picture made on this computer (the 3D scene, a snip) or supplied by the investigator, as
   * PNG bytes (`png`; JPEG where `format` says so). A snip or supplied picture carries its record
   * (`picture`), which the Excel workbook lists (ADR-0075). */
  | {
      kind: "image";
      title: string;
      png: Uint8Array;
      format?: PictureFormat;
      width: number;
      height: number;
      caption: string[];
      picture?: { id: string; part: string; shows: string; taken: string; words: string; sha256: string; supplied: boolean; cropped: boolean };
    }
  /** The report's parts with their pages: `ordinal` counts the report's headings from 0. */
  | { kind: "contents"; items: { text: string; level: 1 | 2; ordinal: number }[] }
  | { kind: "heading"; level: 1 | 2 | 3; text: string }
  | { kind: "text"; text: string; style?: TextStyle }
  | { kind: "fields"; rows: { label: string; value: string; mono?: boolean }[] }
  | { kind: "list"; items: string[]; mono?: boolean }
  | {
      kind: "table";
      /** `strong`: a cell's first line is its name, the lines under it say more about it. */
      /** `under` (the last column only): on paper its cell is a line under the row, across the page, not a
       * narrow column; the web page and the workbook have the room for a column. */
      columns: { title: string; width: number; mono?: boolean; right?: boolean; strong?: boolean; under?: boolean }[];
      rows: string[][];
    }
  /** The investigator's own words: boxed, and labelled as theirs. */
  | { kind: "note"; title: string; text: string }
  /** Share bars: one per outcome, its width in thousandths of the traced amount. */
  | {
      kind: "bars";
      rows: { label: string; share: string; permille: number; detail: string; tone?: BarTone }[];
      /** A PDF may end a page between two rows (the strip still with the first): only where the
       * short report would otherwise leave out steps of its route. */
      flow?: boolean;
    }
  /** A route as boxes and arrows, top to bottom (ADR-0047): one path, start to end; `notes`
   * say in a line each what else reached the lead and where that is. */
  | { kind: "route"; title: string; steps: RouteStep[]; notes: string[] }
  | { kind: "pagebreak" };

/** A point of a route and the transfer from it to the next point; a step without a link
 * that is not the last is a gap: `gap` says what is between (steps of the same path left out). */
export interface RouteStep {
  point: { name: string; address: string | null };
  /** Said in a gap after this point. */
  gap?: string;
  link: {
    amount: string;
    what: string;
    when: string;
    /** The transaction, or the first of several and how many more. */
    tx: string;
    /** Drawn dashed: an inferred step, a swap or cross-chain link, or an allocated amount. */
    inferred: boolean;
    basis: string;
  } | null;
}

export interface ReportDoc {
  /** The document title (also the PDF's title). */
  title: string;
  /** One line under every page: what this is and that leads are not proof. */
  footer: string;
  generatedAt: Date;
  appVersion: string | null;
  blocks: Block[];
  /** The PDF's small print a little smaller: the short report, where its two pages need it. */
  tight?: boolean;
}

/** The label on every note in the investigator's own words. */
/** Leads given in full (details and path) in a report; the others are in its Leads table and,
 * in full, in the Excel and JSON exports. */
export const DETAIL_LEADS = 12;
/** Steps of a lead's path printed in full; a longer path keeps its first and last steps. */
export const PATH_STEPS = 16;

/** A lead's path, numbered; a long one keeps its ends and says where the middle is. */
/** A label's basis in one cell of a table: its pack, confidence and date, who stands behind it
 * where that says more than "a label", and its caution (ADR-0083). */
export function labelBasisText(t: Trace, s: { address: string; claim: MLead["claim"] }): string {
  if (s.claim.kind !== "attribution") return describeClaim(s.claim).kind;
  const record = labelRecord(t, s.address, s.claim);
  const tag = record ? basisTag(record) : "Label";
  const caution = record ? labelCaution(record) : null;
  return (
    `Label from ${s.claim.source}, ${CONFIDENCE_NAMES[s.claim.confidence].toLowerCase()} confidence${s.claim.as_of ? `, as of ${s.claim.as_of}` : ""}` +
    (tag !== "Label" ? ` (${tag.toLowerCase()})` : "") +
    (caution ? `. Caution: ${caution}` : "")
  );
}

export function pathText(path: string[]): string {
  if (path.length === 0) return "(the start itself)";
  const line = (x: string, k: number) => `${k + 1}. ${x}`;
  if (path.length <= PATH_STEPS) return path.map(line).join("\n");
  const half = PATH_STEPS / 2;
  return [
    ...path.slice(0, half).map(line),
    `… ${formatInt(path.length - PATH_STEPS)} more steps: every one is in the Transfers table and the Excel workbook`,
    ...path.slice(-half).map((x, k) => line(x, path.length - half + k)),
  ].join("\n");
}

export const INVESTIGATOR_NOTE = "Note: the words of the person who made this report, not from the blockchain or a label source";

/** Shown at the start of every report. */
export const READING_GUIDE = [
  "Leads are leads, not proof. Each lead states how it is known: an on-chain fact (read from the blockchain), inferred (by a named heuristic, with its confidence and evidence) or a label (from a named third-party source). An inference or a label is never presented as a fact.",
  "Each amount states its basis too: on-chain where the traced funds were never mixed with other funds, otherwise an allocation under the trace's rule (a share, not an on-chain fact).",
  "Notes are the words of the person who made this report; they are not data and never changed the trace.",
];

const DIRECTION_TEXT = {
  forward: "Forward: where did the funds go?",
  backward: "Backward: where did the funds come from?",
} as const;

function byEquivDesc(a: { equiv: bigint }, b: { equiv: bigint }): number {
  return b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0;
}

/** The case's notes on addresses and transactions that this trace shows. */
export function notesFor(t: Trace, annotations: Annotation[]): Annotation[] {
  const items = itemsOf(t);
  return annotations.filter((a) => a.chain === t.chain && items.has(a.item));
}

function noteTitle(a: Annotation): string {
  return `${INVESTIGATOR_NOTE}. On ${a.target === "address" ? "address" : "transaction"} ${a.item} (written ${formatUtc(a.updated_at)})`;
}

/** The notes the person making the report wrote, on the case, the trace and its points; none: nothing. */
export function noteBlocks(t: Trace, ctx: TraceContext, items = true): Block[] {
  const notes: Block[] = [];
  if (ctx.caseNotes?.trim() && !ctx.inCase) notes.push({ kind: "note", title: `${INVESTIGATOR_NOTE}. On the case`, text: ctx.caseNotes });
  if (items) {
    if (ctx.traceNote?.trim()) notes.push({ kind: "note", title: `${INVESTIGATOR_NOTE}. On this trace`, text: ctx.traceNote });
    for (const a of notesFor(t, ctx.annotations ?? [])) notes.push({ kind: "note", title: noteTitle(a), text: a.note });
  }
  return notes.length > 0 ? [{ kind: "heading", level: 2, text: "Notes" }, ...notes] : [];
}

export interface TraceContext {
  /** Heading of the trace's section (default: direction and seed). */
  heading?: string;
  /** The case it is saved in, and the investigator's notes on the case. */
  caseTitle?: string;
  caseNotes?: string;
  /** When it was saved into the case, and the investigator's note on it. */
  savedAt?: number;
  traceNote?: string;
  /** The case's notes on addresses and transactions (those this trace shows are included). */
  annotations?: Annotation[];
  /** In a whole-case report the case's notes come once, at the start and the end. */
  inCase?: boolean;
  /** The result of "Verify facts" on this trace, if it was run (ADR-0016). */
  verification?: Verification;
  /** A saved trace whose check was not run just now (`verification`): its latest check as the
   * case's activity log records it (null: none recorded; "unknown": the log could not be read). */
  recorded?: VerificationRecord | null | "unknown";
  /** Lines of that log that could not be read: a check recorded there would be missing. */
  logDamaged?: number;
  /** The parts to print (a case report's choice); absent: all of them. */
  sections?: ReadonlySet<ReportSection>;
  /** Printed after the answer and the route: a one-trace report's reading guide. */
  guide?: Block[];
  /** The answer is already at the start of the report (a case report's summary). */
  answered?: boolean;
  /** The report's cover names the trace: no heading of its own. */
  covered?: boolean;
  /** A picture of the trace's 3D scene, made on this computer when the report is saved. */
  scene?: ScenePicture | null;
  /** The trace is past a service (ADR-0077): said first, and no records request goes to whoever
   * the service paid. */
  past?: PastService;
  /** The trace starts at a payment out only possibly made for the money traced before (ADR-0134):
   * said first. */
  matched?: boolean;
  /** The look one step past the deposit address, where one was made (ADR-0077 addendum): what it
   * found, a lead of its own beside the trace's result. */
  look?: (ReportLook & { others?: ReportLook[] }) | null;
  /** The details the person making the report gave for its first page (ADR-0068). */
  about?: CaseAbout | null;
  /** What the app read at the address the traced payment went to (ADR-0084, `lib/freezeRead.ts`):
   * the balance and freeze state with their time; "not_read": asked for and not got. */
  freeze?: FreezeReading | "not_read" | null;
  /** The traces the person followed on from points of this one on its board (ADR-0074), each
   * printed after it as a part of its own. */
  followed?: FollowedPart[];
  /** The investigator's pictures of this trace (ADR-0075), placed by what they show. */
  pictures?: ReportPicture[];
  /** The ChainTrail that makes this report, version and build (`madeWith`). */
  app?: string;
  /** It came in with an imported case file (ADR-0088 part B): printed first, in every report. */
  imported?: ImportedMark;
}

/** A picture as a report prints it: its record and its file as read (the part a crop keeps). */
export interface ReportPicture extends CasePicture {
  /** Null when the file is gone or no longer gives its fingerprint (`problem` says which). */
  image: { bytes: Uint8Array; format: PictureFormat; width: number; height: number } | null;
  /** The file as taken (the evidence bundle holds it); null with `image`. */
  original?: Uint8Array | null;
  problem: string | null;
}

/** A picture's blocks: the picture with its caption, or why it is left out. */
export function pictureBlocks(p: ReportPicture, part: string): Block[] {
  if (!p.image) return [{ kind: "text", style: "warn", text: `${pictureTitle(p)}: ${p.problem ?? "its file could not be read"}` }];
  return [
    {
      kind: "image",
      title: pictureTitle(p),
      png: p.image.bytes,
      format: p.image.format,
      width: p.image.width,
      height: p.image.height,
      caption: pictureCaption(p),
      picture: {
        id: p.id,
        part,
        shows: p.kind === "supplied" ? "Supplied by the person making this report" : p.shows,
        taken: p.kind === "supplied" ? "" : formatUtc(p.taken_at),
        words: p.words,
        sha256: p.sha256,
        supplied: p.kind === "supplied",
        cropped: Boolean(p.crop),
      },
    },
  ];
}

/** A trace followed on from a point of the trace a report is on (ADR-0074). */
export interface FollowedPart {
  /** Its number on the board (2 for the first followed). */
  n: number;
  /** The name of the point it was followed from. */
  from: string;
  trace: Trace;
  /** Its own "Verify facts", if it was run. */
  verification?: Verification;
  /** The investigator's pictures of its leads (ADR-0075). */
  pictures?: ReportPicture[];
}

/** The heading of a followed trace's part: whose step it was is never left for a reader to guess. */
export function followedHeading(f: Pick<FollowedPart, "n" | "from">): string {
  return `Trace ${f.n}: followed from ${f.from} by the person making this report`;
}

/** The cover's line on the traces followed on from the first. */
export function followedCover(followed: readonly FollowedPart[]): string {
  return `${formatInt(followed.length)} trace${followed.length === 1 ? "" : "s"} followed on from its points by the person making this report, each its own result, printed after this trace`;
}

/** The 3D scene as a picture: PNG bytes and their size in pixels. */
export interface ScenePicture {
  png: Uint8Array;
  width: number;
  height: number;
}

/** The heading of a trace: its direction, its chain and where it starts. */
export function traceHeading(t: Trace): string {
  return `${t.direction === "forward" ? "Forward" : "Backward"} trace${t.chain !== "bitcoin" ? ` on ${CHAIN_NAMES[t.chain]}` : ""} from ${severalStarts(t) ? `${formatInt(t.starts.length)} payments (${t.seedAsset.symbol})` : t.seed}`;
}

/** Whether the trace's facts were checked, in a few words for the key figures; the part
 * "Verification of the facts" says it in full. */
export function factsFigure(ctx: TraceContext): { value: string; detail: string; accent: string } {
  const figure = (kind: "passed" | "answer" | "payment" | "wrong" | "differs" | "incomplete" | "unverified" | "nothing" | "unclear" | "none" | "unknown", when: string) => {
    switch (kind) {
      // The check of the answer only (ADR-0093): never "Checked", which says every fact was.
      case "answer":
        return { value: "Answer's facts checked", detail: `The facts the answer rests on were checked against independent sources${when}: none was wrong. The other facts the trace read were not.`, accent: OK };
      case "payment":
        return { value: "Payment checked", detail: `The payment and the address paid were checked against independent sources${when}: neither was wrong. The way the money went from there was not checked.`, accent: AMBER };
      case "differs":
        return { value: "Result differs", detail: `Made again from its facts${when}, its result is not the one shown: do not rely on this trace.`, accent: DANGER };
      case "passed":
        return { value: "Checked", detail: `Every fact the trace read was checked against independent sources${when}: none was wrong.`, accent: OK };
      case "wrong":
        return { value: "Wrong facts", detail: `The check of its facts${when} found wrong ones: do not rely on this trace.`, accent: DANGER };
      case "incomplete":
      case "unverified":
        return { value: "Partly checked", detail: `No wrong fact was found${when}, but not everything could be checked.`, accent: AMBER };
      case "nothing":
        return { value: "Not checked", detail: `A check was started${when}, but no fact could be checked against an independent source.`, accent: MUTED };
      case "unclear":
        return { value: "Not clear", detail: "A check is recorded, but its outcome cannot be read by this version.", accent: AMBER };
      case "unknown":
        return { value: "Not known", detail: "The case's activity log, where a check is recorded, could not be read.", accent: AMBER };
      case "none":
        return { value: "Not checked", detail: "The facts were not checked against independent sources before this report was made.", accent: MUTED };
    }
  };
  if (ctx.verification) return figure(verdict(ctx.verification).kind, "");
  if (ctx.recorded === "unknown") return figure("unknown", "");
  if (ctx.recorded) return figure(ctx.recorded.outcome, ` on ${formatUtcDate(ctx.recorded.at)}`);
  return figure("none", "");
}

/** Beside a check that found no wrong fact: that it does not cover the name the answer rests on. */
export function nameNotChecked(t: Trace, ctx: TraceContext): string | null {
  if (!["Checked", "Answer's facts checked", "Payment checked"].includes(factsFigure(ctx).value)) return null;
  return nameOutsideCheck(t);
}

/** ADR-0088 part B: a trace that came in with an imported case file says so first, in every
 * report (full, short, HTML and the Excel report sheet all print these blocks). */
export function importedBlocks(mark: ImportedMark | undefined): Block[] {
  return mark ? [{ kind: "callout", tone: mark === "not_checked" ? "caution" : "info", text: importedReportText(mark) }] : [];
}

/** What one look past a deposit address found, as a report prints it. */
type ReportLook = { text: string; address: string | null; at?: { address: string; share: string } };

/** What the look one step past the deposit address found, said on screen under the answer: a lead
 * for whoever asks the service, with the address it was swept into in full. */
export function lookBlocks(look: TraceContext["look"]): Block[] {
  if (!look) return [];
  return [look, ...(look.others ?? [])].flatMap((x): Block[] => [
    { kind: "text", text: `One step further${x.at ? ` past the deposit address ${x.at.address}, which took ${x.at.share} of the traced amount` : ""}, a lead and not part of this trace's amounts or ends: ${x.text}` },
    ...(x.address ? [{ kind: "fields" as const, rows: [{ label: "Swept into", value: x.address, mono: true }] }] : []),
  ]);
}

/** ADR-0077: a trace past a service says so before its answer. */
export function pastServiceBlocks(t: Trace, past: PastService): Block[] {
  const n = pastServiceNote(t, past);
  return n ? [{ kind: "callout", tone: "caution", text: `${n.title} ${n.text}` }] : [];
}

/** The same for a trace "Follow it" started at a payment out possibly made for the money (ADR-0134). */
export function matchedStartBlocks(matched: boolean | undefined): Block[] {
  return matched ? [{ kind: "callout", tone: "caution", text: `${MATCHED_START_TITLE} ${MATCHED_START_TEXT}` }] : [];
}

/** ADR-0059: the address an account trace starts at looks like another address its payer dealt
 * with. The shared characters and the movements are facts; the reading is marked inferred. */
export function lookalikeBlocks(t: Trace): Block[] {
  const found = t.source.kind === "account" ? t.source.view.lookalike : null;
  if (!found) return [];
  const l = lookalikeReportLines(found);
  return [
    { kind: "heading", level: 2, text: "Look-alike address" },
    { kind: "text", text: l.fact },
    { kind: "fields", rows: l.addresses.map((r) => ({ ...r, mono: true })) },
    { kind: "text", text: l.reading, style: "warn" },
    { kind: "list", items: l.moves },
    { kind: "text", text: l.limits, style: "small" },
  ];
}

/** ADR-0066: the address a forward account trace starts at is itself a busy wallet. The
 * counts are the source's; the reading is marked inferred. Printed before the answer. */
export function busyStartBlocks(t: Trace): Block[] {
  const n = busyStartNote(t);
  if (!n) return [];
  const l = busyStartReportLines(n);
  return [
    { kind: "text", text: l.reading, style: "warn" },
    { kind: "text", text: l.means },
    // One payment has its address right above, in full.
    ...(severalStarts(t) ? [{ kind: "fields", rows: [{ label: "Address", value: n.found.address, mono: true }] } as Block] : []),
    { kind: "text", text: l.basis, style: "small" },
  ];
}

/** ADR-0098: the trace went on through what is possibly a service's payout chain. The run is
 * read from the transactions; whose it is, is not, and both readings are printed. After the
 * answer, whose ends it speaks of. */
export function payoutChainBlocks(t: Trace): Block[] {
  return payoutChainNotes(t).flatMap((n): Block[] => {
    const c = n.found.claim;
    return [
      { kind: "heading", level: 2, text: "Possibly a service on the way" },
      { kind: "text", text: n.short, style: "warn" },
      ...n.means.map((text): Block => ({ kind: "text", text })),
      {
        kind: "fields",
        rows: [
          { label: "Address paid", value: n.found.address, mono: true },
          { label: "Paid by transaction", value: n.found.paid_in, mono: true },
          { label: "Run starts at", value: n.found.first, mono: true },
        ],
      },
      {
        kind: "text",
        text: c.kind === "inference" ? `Inferred from the shape of the transactions (confidence ${c.confidence}); no label names this address here and this is not a finding about who owns it.` : "",
        style: "small",
      },
    ];
  });
}

/** ADR-0100: a busy end no label names is possibly an address at a named exchange. The payments
 * counted are read from the ledger; where the address is held is not, and both readings are
 * printed. After the answer, whose end it speaks of. */
export function paysIntoBlocks(t: Trace): Block[] {
  return paysIntoNotes(t).flatMap((n): Block[] => {
    const c = n.found.claim;
    return [
      { kind: "heading", level: 2, text: `Possibly at ${n.found.entity}: a busy wallet the trace ended at` },
      { kind: "text", text: n.short, style: "warn" },
      ...n.means.map((text): Block => ({ kind: "text", text })),
      { kind: "fields", rows: [{ label: "Busy wallet", value: n.found.address, mono: true }] },
      {
        kind: "text",
        text: c.kind === "inference" ? `Inferred from the wallet's own payments (confidence ${c.confidence}); no label names this address and this is not a finding about who owns it.` : "",
        style: "small",
      },
    ];
  });
}

/** ADR-0150: an unnamed end on Tron whose fees a wallet pays that serves one company only. The loan is
 * read from the ledger; whose address it is, is not. After the answer, whose end it speaks of. */
export function feePayerBlocks(t: Trace): Block[] {
  return feePayerNotes(t).flatMap((n): Block[] => [
    { kind: "heading", level: 2, text: n.title },
    { kind: "text", text: n.short, style: "warn" },
    ...n.means.map((text): Block => ({ kind: "text", text })),
    {
      kind: "fields",
      rows: [
        { label: "Address", value: n.found.address, mono: true },
        { label: "The lender", value: n.found.lender, mono: true },
        { label: "The loan", value: n.found.loan_tx, mono: true },
      ],
    },
    {
      kind: "text",
      text: n.found.claim.kind === "inference" ? `Inferred, confidence ${n.found.claim.confidence}: no label names this address, and this is not a finding about who owns it.` : "",
      style: "small",
    },
  ]);
}

/** Who got the other coin of the swaps the trace ends at, each address in full. */
export function swapPayeeBlocks(t: Trace): Block[] {
  const notes = swapPayeeNotes(t);
  if (notes.length === 0) return [];
  return [
    { kind: "heading", level: 2, text: SWAP_PAYEES_HEADING },
    { kind: "text", text: swapPayeesLine(t, notes) ?? "" },
    ...notes.map((n): Block => ({ kind: "text", text: n.text })),
    { kind: "fields", rows: notes.map((n) => ({ label: "Paid to", value: n.found.address, mono: true })) },
    { kind: "text", text: SWAP_PAYEES_MEANS, style: "small" },
  ];
}

/** ADR-0104, ADR-0125: a payment of the trace into a service that swaps coins across chains, the
 * record of what it paid out for it (its own, or NEAR's public ledger), and what the chain paid
 * out on shows. The record is the service's statement and is said as such; the trace's own ends and amounts are as they were. */
export function swapBlocks(t: Trace): Block[] {
  return swapNotes(t).flatMap((n): Block[] => [
    { kind: "heading", level: 2, text: `Swapped through ${n.found.service}: where ${n.basis} says the ${n.found.back ? "money came from" : "payment went"}` },
    { kind: "text", text: n.short, style: "warn" },
    ...n.outs.map((o): Block => ({ kind: "text", text: o.text })),
    ...n.means.map((text): Block => ({ kind: "text", text })),
    {
      kind: "fields",
      rows: [
        { label: n.found.back ? "Paid out from" : "Paid in at", value: n.found.address, mono: true },
        { label: n.found.back ? "Payment out" : "Payment in", value: n.found.deposit_tx, mono: true },
        ...n.outs.flatMap((o) => [
          ...(o.out.recipient ? [{ label: `${n.found.back ? "Paid in by" : "Paid to"} (${o.out.chain_name})`, value: o.out.recipient, mono: true }] : []),
          ...(o.out.tx ? [{ label: `${n.found.back ? "Payment in" : "Payment out"} (${o.out.chain_name})`, value: o.out.tx, mono: true }] : []),
        ]),
      ],
    },
  ]);
}

/** ADR-0134: a payment of the trace into FixedFloat or SideShift, and which of the service's own
 * payments out was possibly made for it: an inference by amount and time, never the trace's own
 * step. */
export function payoutMatchBlocks(t: Trace): Block[] {
  return payoutMatchNotes(t).flatMap((n): Block[] => {
    const o = n.paid;
    const where = o ? CHAIN_NAMES[o.chain] : "";
    return [
      { kind: "heading", level: 2, text: n.claim ? `Possibly paid out by ${n.found.service}` : `Swapped through ${n.found.service}` },
      { kind: "text", text: n.short, style: "warn" },
      ...n.means.map((text): Block => ({ kind: "text", text })),
      {
        kind: "fields",
        rows: [
          { label: "Paid in at", value: n.found.address, mono: true },
          { label: "Payment in", value: n.found.deposit_tx, mono: true },
          ...(o
            ? [
                { label: `Possibly paid to (${where})`, value: o.recipient, mono: true },
                { label: `Payment out (${where})`, value: o.tx, mono: true },
              ]
            : []),
        ],
      },
    ];
  });
}

/** One trace: what was traced, what it was made with, the accounting, every lead and its
 * path, and the investigator's notes. */
export function traceBlocks(view: AnyTrace, ctx: TraceContext = {}): Block[] {
  const t = toTrace(view);
  // A saved or followed trace knows it from the trail it carries (ADR-0098).
  const past = ctx.past ?? pastByTrail(t);
  const known = past === null || past === "chain";
  const account = t.chain !== "bitcoin";
  const out: Block[] = [];
  const has = (part: ReportSection) => !ctx.sections || ctx.sections.has(part);
  const amount = (a: bigint, asset = t.seedAsset) => exactAmount(t, a, asset);
  // The payment the trace is about, before anything said of it (a covered report has it right
  // under its cover).
  if (!ctx.covered) out.push({ kind: "heading", level: 1, text: ctx.heading ?? traceHeading(t) }, ...paymentBlocks(t));
  out.push(...importedBlocks(ctx.imported));
  for (const n of partialNotes(t)) out.push({ kind: "text", text: n, style: "warn" });
  for (const n of otherLimitNotes(t)) out.push({ kind: "text", text: n });
  out.push(...pastServiceBlocks(t, past));
  out.push(...matchedStartBlocks(ctx.matched));

  // The key figures, the answer, then the pictures: the route that carries most of the funds,
  // the whole graph and the scene (ADR-0047, ADR-0058).
  out.push(...statBlocks(t, factsFigure(ctx), !amountAbove(t)));
  const named = nameNotChecked(t, ctx);
  if (named) out.push({ kind: "text", style: "small", text: named });
  // The urgent part first, as in the Story: a token that can still be frozen (ADR-0084).
  // In a case report it stands beside the trace's answer, on the first pages.
  if (!ctx.answered) out.push(...freezeRouteBlocks(t, ctx.freeze));
  out.push(...busyStartBlocks(t));
  if (!ctx.answered) {
    // That a service may stand on the way is said with the answer, on its page: its own part, with the reasons,
    // can come a page later.
    const answer = answerBlocks(t, { level: 2, text: "The answer" }, true, past);
    const at = answer.findIndex((b) => b.kind === "callout") + 1;
    const onTheWay = payoutChainBlocks(t).filter((b) => b.kind === "text" && b.style === "warn");
    const rest = answer.slice(at).map((b): Block => (b.kind === "bars" && onTheWay.length > 0 ? { ...b, flow: true } : b));
    out.push(...answer.slice(0, at), ...onTheWay, ...rest);
  }
  // The look one step past a sweep is a lead beside the answer: after it, never before it.
  out.push(...lookBlocks(ctx.look));
  out.push(...payoutChainBlocks(t));
  if (known) out.push(...feePayerBlocks(t), ...paysIntoBlocks(t));
  if (past === null) out.push(...swapPayeeBlocks(t));
  out.push(...swapBlocks(t));
  if (known) out.push(...payoutMatchBlocks(t));
  out.push(...listingBlocks(t));
  // The investigator's pictures, by what they show (ADR-0075): a main route's after it, the 3D
  // view's after the scene, a lead's in its details, the rest under "Your pictures".
  const placed = placeInTrace(ctx.pictures ?? [], t, routeLeads(t), has("lead_details"));
  const partName = ctx.heading ?? traceHeading(t);
  out.push(...routeBlocks(t, (i) => (placed.main.get(i) ?? []).flatMap((p) => pictureBlocks(p, `${partName}: the main route`)), has("transfers")));
  out.push(...graphBlocks(t, ctx.scene ?? null, false, has("transfers")));
  out.push(...placed.space.flatMap((p) => pictureBlocks(p, `${partName}: the 3D view`)));
  out.push(...(ctx.guide ?? []));
  if (has("request") && past !== "service") out.push(...requestBlocks(t, past));
  if (warnsOfRecovery(t, past)) out.push({ kind: "text", text: RECOVERY_SCAM });

  out.push(...lookalikeBlocks(t));

  // What was traced.
  out.push({ kind: "heading", level: 2, text: "What was traced" });
  out.push({
    kind: "fields",
    rows: [
      ...(ctx.caseTitle && !ctx.inCase ? [{ label: "Case", value: ctx.caseTitle }] : []),
      { label: "Direction", value: DIRECTION_TEXT[t.direction] },
      { label: "Chain", value: CHAIN_NAMES[t.chain] },
      ...(startsNote(t) !== null
        ? [{ label: "Starts", value: `${startsNote(t)} Each is listed under “${PAYMENTS_HEADING}” at the start.` }]
        : [{ label: "Start", value: t.seed, mono: true }]),
      // The start's label where the record has none (a backward trace's start).
      ...(startLabelText(t) ? [{ label: "Start address", value: startLabelText(t)! }] : []),
      {
        label: "Traced amount",
        value: `${amount(t.seedAmount)}${severalStarts(t) ? " (the starts added up)" : ""}${t.seedAsset.contract ? ` (token contract ${t.seedAsset.contract})` : ""}`,
      },
      {
        label: "Allocation",
        value: account
          ? `${RULE_NAMES[t.rule]}: ${RULE_HELP[t.rule]}`
          : "pro-rata: where traced funds were mixed with other funds, each output carries the traced share of the inputs",
      },
      { label: "Settings", value: settingsText(t) },
    ],
  });

  // The record: what it was made with.
  out.push({ kind: "heading", level: 2, text: "Record: what this trace was made with" });
  const d = t.source.view.data;
  const at = t.source.view.generated_at;
  const fetched = d ? fetchedPacksText(d.labels) : null;
  if (!d) {
    out.push({
      kind: "text",
      text: `Traced ${at ? formatUtc(at) : "at a time that was not recorded"}, by a version of OpenChainTrail that did not yet record the data source, the chain height or the label data used.`,
    });
  } else {
    out.push({
      kind: "fields",
      rows: [
        { label: "Traced", value: at ? formatUtc(at) : "not recorded" },
        ...(ctx.savedAt ? [{ label: "Saved into the case", value: formatUtc(ctx.savedAt) }] : []),
        { label: "OpenChainTrail", value: `version ${versionText(d.app_version, d.build)}` },
        { label: "Data source", value: `${d.source}${d.cached ? " (through the local cache)" : ""}` },
        {
          label: "Chain tip",
          value:
            d.tip_height !== null
              ? `block ${formatInt(d.tip_height)} when the trace finished: nothing it read is in a later block${d.cached ? " (spend status served from the local cache can be up to its lifetime older)" : ""}`
              : "not known when the trace finished",
        },
        ...(d.as_of_height !== null && d.as_of_height !== undefined
          ? [
              {
                label: "As of",
                value: `block ${formatInt(d.as_of_height)}: transactions in later blocks were ignored; address activity counts, contract checks and labels were those current when the trace ran`,
              },
            ]
          : []),
        {
          label: "Label data",
          value: `${formatInt(d.labels.packs.length)} packs, ${formatInt(d.labels.labelled_addresses)} labelled addresses${d.labels.packs.length > 0 && has("packs") ? ` (each is named in the appendix at the end)` : ""}`,
        },
        { label: "Label data SHA3-256", value: d.labels.digest, mono: true },
        ...(fetched ? [{ label: "Label file", value: fetched }] : []),
      ],
    });
  }

  // Verification of the facts: its verdict as on screen, or that it was not run.
  out.push({ kind: "heading", level: 2, text: "Verification of the facts" });
  const v = ctx.verification;
  if (!v && ctx.recorded !== undefined) {
    // A saved trace: what the case's activity log records of its latest check.
    if (ctx.recorded === "unknown")
      out.push({
        kind: "text",
        style: "warn",
        text: "Not known: the case's activity log, where a check of this trace's facts is recorded, could not be read when this report was made.",
      });
    else {
      out.push({ kind: "text", text: verificationText(ctx.recorded), ...(["passed", "answer", "payment"].includes(ctx.recorded?.outcome ?? "") ? {} : { style: "warn" as const }) });
      // A damaged log can have lost a check, or a later one than the check named here.
      if (ctx.logDamaged)
        out.push({
          kind: "text",
          style: "warn",
          text: `The activity log has ${formatInt(ctx.logDamaged)} line${ctx.logDamaged === 1 ? "" : "s"} that could not be read: a check of this trace's facts recorded there${ctx.recorded ? ", later than the one above," : ""} would be missing here.`,
        });
      if (ctx.recorded)
        out.push({
          kind: "text",
          style: "small",
          text: 'From the case\'s activity log, which keeps the outcome of each check, not every fact checked ("Verify facts" on the saved trace in OpenChainTrail shows those). The check covers the on-chain facts the trace read, not its inferences or labels.',
        });
    }
  } else if (!v) {
    out.push({
      kind: "text",
      text: "Not verified: the facts this trace read were not checked against independent sources before this report was made (\"Verify facts\" in OpenChainTrail does this).",
    });
  } else {
    const d = verdict(v);
    out.push({ kind: "text", text: `${d.title}. ${d.text}`, ...(["passed", "answer", "payment"].includes(d.kind) ? {} : { style: "warn" as const }) });
    const notRemade = notRemadeText(v);
    if (notRemade) out.push({ kind: "text", style: "small", text: notRemade });
    out.push({ kind: "fields", rows: tallies(v).map((x) => ({ label: x.label, value: x.text })) });
    if (v.gaps.length > 0) out.push({ kind: "text", text: "Not checked yet:" }, { kind: "list", items: v.gaps });
    if (v.findings.length > 0)
      out.push({
        kind: "table",
        columns: [
          { title: "Finding", width: 0.14 },
          { title: "About", width: 0.3, mono: true },
          { title: "Detail", width: 0.56 },
        ],
        rows: v.findings.map((f) => [SEVERITY_NAMES[f.severity], f.subject, f.detail]),
      });
    out.push({ kind: "text", style: "small", text: `${whenAndWhere(v)} ${VERIFICATION_GUIDE}` });
  }

  // Accounting: leads + fees + small branches = the traced amount.
  out.push({ kind: "heading", level: 2, text: "Accounting" });
  // Money counted at another start is no end (ADR-0095): its own row, never a share.
  const atStart = t.leads.filter(isAtStart);
  const twice = countedTwice(t);
  const leadsTotal = t.leads.reduce((a, l) => (isAtStart(l) ? a : a + l.equiv), 0n);
  const total = leadsTotal + twice + t.fees + t.belowThreshold - t.overAllocated;
  out.push({
    kind: "fields",
    rows: [
      { label: `Leads (${formatInt(t.leads.length - atStart.length)})`, value: `${amount(leadsTotal)} (${formatShare(leadsTotal, t.shareBase)})` },
      ...(atStart.length > 0
        ? [{ label: AT_START_NAME, value: `${amount(twice)} in ${formatInt(atStart.length)} payment${atStart.length === 1 ? "" : "s"} from one start into another: followed from that start, so not counted or followed twice` }]
        : []),
      { label: "Fees", value: t.chain === "bitcoin" && t.fees > 0n ? `${amount(t.fees)} (transaction fees, and the few satoshis rounding leaves)` : amount(t.fees) },
      { label: "Small branches", value: `${amount(t.belowThreshold)} in branches under ${amount(t.minAmount)}, not followed` },
      ...readInPartLines(t).map((value) => ({ label: "Read in part", value })),
      ...(t.overAllocated > 0n
        ? [{ label: "Counted twice", value: `-${amount(t.overAllocated)} (replay corrections: a branch already followed got slightly less on a later replay)` }]
        : []),
      {
        label: "Total",
        value:
          total === t.seedAmount
            ? `${amount(total)}, the traced amount${severalStarts(t) ? " (the starts added up)" : ""}`
            : t.rule === "poison"
              ? `${amount(total)}: more than the traced amount ${amount(t.seedAmount)}, as the Poison rule counts every payment made while traced funds are held (upper bounds)`
              : `${amount(total)} (the traced amount is ${amount(t.seedAmount)})`,
      },
    ],
  });

  // Every lead, largest first.
  const leads = [...t.leads].sort(byEquivDesc);
  const amountText = (l: MLead) =>
    account && assetKey(l.asset) !== assetKey(t.seedAsset)
      ? `${amount(l.amount, l.asset)} (= ${amount(l.equiv)} of the traced amount)`
      : amount(l.amount, l.asset);
  // Coins of one wallet with the same outcome are one row, as in the results panel (before: 47 rows, six pages, for
  // two addresses). Each coin is in the Excel workbook and the JSON export.
  const places = groupLeads<bigint, MLead>(leads.map((lead, index) => ({ lead, index })))
    .map((g) => ({ ...g, equiv: g.members.reduce((s, x) => s + x.lead.equiv, 0n), first: g.members[0]!.lead }))
    .sort(byEquivDesc);
  const each = t.chain === "bitcoin" ? "coins" : "leads";
  const several = (g: (typeof places)[number]) => g.members.length > 1;
  const togetherText = (g: (typeof places)[number]) => amountText({ ...g.first, amount: g.amount, equiv: g.equiv });
  if (has("leads")) {
    out.push({
      kind: "heading",
      level: 2,
      text: places.length < leads.length ? `Leads (${formatInt(leads.length)} in ${formatInt(places.length)} row${places.length === 1 ? "" : "s"}, largest first)` : `Leads (${formatInt(leads.length)}, largest first)`,
    });
    if (leads.length === 0) out.push({ kind: "text", text: "No leads." });
    else {
      if (places.length < leads.length)
        out.push({
          kind: "text",
          style: "small",
          text: `${cap(each)} at one address with the same outcome are one row, their amounts added up. Each one is in the Excel workbook and the JSON export of this trace.`,
        });
      const said = new Set<string>();
      out.push({
        kind: "table",
        columns: [
          { title: "#", width: 0.05, right: true },
          { title: "Lead", width: 0.33, strong: true },
          { title: "Amount", width: 0.22 },
          { title: "Share", width: 0.09, right: true },
          { title: "Confidence", width: 0.11 },
          { title: "Basis", width: 0.2 },
        ],
        rows: places.map((g, i) => {
          const l = g.first;
          // A long name in full once; after that the name alone.
          const title = !said.has(l.title) || l.listed ? l.title : l.stopLabel ? `${quoted(shortLabel(l.stopLabel.entity))}, as in the row above that names it` : shortLabel(l.title);
          said.add(l.title);
          const shared = g.members.filter((x) => isAllocated(t, x.lead)).length;
          return [
            String(i + 1),
            `${title}\n${leadKind(t, l)}${l.category ? `, ${leadCategory(l)}` : ""}${l.address ? `\n${l.address}` : ""}`,
            several(g) ? `${togetherText(g)}\nin ${formatInt(g.members.length)} ${each}` : amountText(l),
            leadShare(t, { ...l, equiv: g.equiv }) ?? "not a share",
            saysConfidence(l) ? CONFIDENCE_NAMES[l.confidence] : "–",
            // At an end not followed only the amount has a basis: "On-chain fact" there read as if the end were known.
            `${saysConfidence(l) ? `${describeClaim(l.claim).kind}; amount` : "Amount"} ${shared === 0 ? "on-chain" : shared === g.members.length ? "allocated" : "partly allocated"}`,
          ];
        }),
      });
    }
  }
  if (has("transfers")) out.push(...transferBlocks(t));
  if (has("lead_details") && leads.length > 0) {
    out.push({ kind: "heading", level: 2, text: "Lead details and paths" });
    const notes = has("item_notes") ? (ctx.annotations ?? []) : [];
    // A report for one trace stays readable (before: 24 pages, most of them
    // paths of small leads): the largest leads in full, and any lead a note is on or that
    // reached an exchange; the rest are in the Leads table above, and in full in the Excel
    // workbook and the JSON export.
    const noted = (l: (typeof leads)[number]) => notes.some((a) => a.chain === t.chain && a.target === "address" && a.item === l.address);
    const pictures = (g: (typeof places)[number]) => g.members.flatMap((x) => placed.lead.get(t.leads.indexOf(x.lead)) ?? []);
    const inFull = (g: (typeof places)[number], i: number) => i < DETAIL_LEADS || noted(g.first) || g.first.category === "exchange" || pictures(g).length > 0;
    const left = places.filter((g, i) => !inFull(g, i)).length;
    if (left > 0)
      out.push({
        kind: "text",
        style: "small",
        text: `The ${formatInt(Math.min(DETAIL_LEADS, places.length))} largest leads, and any that reached an exchange or carry a note, are given in full below. The other ${formatInt(left)} are in the Leads table above; their full details and paths are in the Excel workbook and the JSON export of this trace.`,
      });
    places.forEach((g, i) => {
      if (!inFull(g, i)) return;
      const l = g.first;
      out.push({ kind: "heading", level: 3, text: `${i + 1}. ${l.title}` });
      const c = describeClaim(l.claim);
      const paid = leadPayment(t, t.leads.indexOf(l));
      const part = certainPart(l);
      // The label's own record (ADR-0083): who stands behind it and its caution, as on its page.
      const record = labelRecord(t, l.address, l.claim);
      const from = nameFromText(t, l);
      const caution = record ? labelCaution(record) : (from?.caution ?? null);
      out.push({
        kind: "fields",
        rows: [
          { label: "Kind", value: `${leadKind(t, l)}${l.category ? `, ${leadCategory(l)}` : ""}` },
          ...(l.address ? [{ label: "Address", value: l.address, mono: true }] : []),
          ...(several(g)
            ? [{ label: "In all", value: `${togetherText(g)}${isAtStart(l) ? "" : `, ${formatShare(g.equiv, t.shareBase)}`}, in ${formatInt(g.members.length)} ${each} at this address. The largest of them, from here on:` }]
            : []),
          { label: "Amount", value: amountText(l) },
          isAtStart(l)
            ? { label: "Why no share", value: atStartText(t.direction) }
            : { label: "Share", value: `${formatShare(l.equiv, t.shareBase)} of ${twice > 0n ? `the ${amount(t.shareBase)} the starts hold once` : "the traced amount"}` },
          { label: "Amount basis", value: amountBasis(t, l) },
          ...(part !== null && isAllocated(t, l)
            ? [{ label: "At least", value: `${amount(part, l.asset)} of it whatever the allocation rule` }]
            : []),
          ...(saysConfidence(l)
            ? [
                { label: "Confidence", value: `${CONFIDENCE_NAMES[l.confidence]}: ${CONFIDENCE_MEANING[l.confidence]}` },
                { label: "How it is known", value: `${c.kind}. ${c.headline}${record ? ` ${labelStatement(record)}` : ""}` },
              ]
            : [{ label: "What is known", value: heldMeaning(t, t.leads.indexOf(l)) ?? knownAtStop(l.kind, t.direction) }]),
          ...(from ? [{ label: "Where the name is from", value: from.says }] : []),
          ...(linksAt(t, l).length > 0 ? [{ label: "Linked company", value: linksText(linksAt(t, l)) }] : []),
          ...(caution ? [{ label: "Caution", value: caution }] : []),
          ...(c.evidence.length > 0 ? [{ label: "Evidence", value: c.evidence.map((e) => `- ${e}`).join("\n") }] : []),
          ...(c.url ? [{ label: "Source", value: `${c.url}${c.asOf ? ` (as of ${c.asOf})` : ""}` }] : []),
          ...leadWhen(t, l),
          { label: "Steps from the start", value: String(l.hops) },
          ...(paid.txid && paid.txid !== l.txid
            ? [{ label: "Transaction", value: paid.txid, mono: true }]
            : l.txid
              ? [{ label: "Transaction", value: l.vout !== null && l.vout !== undefined ? `${l.txid}:${l.vout}` : l.txid, mono: true }]
              : []),
          ...(l.mixed_in ? [{ label: "Mixed in", value: l.mixed_in, mono: true }] : []),
          ...(l.bridgeExits ?? []).map((e) => {
            const x = bridgeExitText(e);
            return { label: x.kind, value: [cap(x.headline), ...x.details.map((d) => `- ${d}`)].join("\n") };
          }),
          {
            label: "Path",
            value: pathText(l.path),
            mono: true,
          },
        ],
      });
      for (const a of notes.filter((a) => a.chain === t.chain && a.target === "address" && a.item === l.address))
        out.push({ kind: "note", title: noteTitle(a), text: a.note });
      for (const p of pictures(g)) out.push(...pictureBlocks(p, `${partName}: lead ${i + 1}`));
    });
  }

  // Labels the trace met: on the way, at its ends and at its start (ADR-0083).
  const met = traceLabels(t);
  if (has("labels") && met.length > 0) {
    out.push({ kind: "heading", level: 2, text: "Labelled addresses the trace met" });
    out.push({
      kind: "text",
      style: "small",
      text: "Statements by third-party sources about who an address belongs to. A label is a lead, not proof of ownership.",
    });
    out.push({
      kind: "table",
      columns: [
        { title: "Entity", width: 0.21 },
        { title: "Category", width: 0.12 },
        { title: "Address", width: 0.33, mono: true },
        { title: "Where", width: 0.12 },
        // A label's caution is sentences: under its row, not fourteen lines of a narrow column.
        { title: "Basis", width: 0.22, under: true },
      ],
      // Where the trace met each one (ADR-0080): an end is not "passed through".
      rows: met.map((s) => [
        s.entity || "(not named)",
        categoryName(s.category),
        s.address,
        LABEL_PLACE_WORDS[labelPlace(t, s.address)],
        labelBasisText(t, s),
      ]),
    });
  }

  if (placed.own.length > 0) {
    out.push({ kind: "heading", level: 2, text: OWN_HEADING });
    out.push({ kind: "text", style: "small", text: OWN_GUIDE });
    out.push(...placed.own.flatMap((p) => pictureBlocks(p, `${partName}: ${OWN_HEADING}`)));
  }

  if (has("request") && past !== "service") out.push(...requestBlocks(t, past, "past_chain"));
  out.push(...noteBlocks(t, ctx, has("item_notes")));

  // The label packs. A one-trace report says them in one line here (before: half a page of
  // digests meant nothing to its reader); each pack's id and the start of its digest are a
  // table in the report's appendix (`packAppendix`), the one place a case report
  // lists them. The record above has their combined digest, and only the labels that matched
  // (above) bear on the trace.
  if (has("packs") && d && d.labels.packs.length > 0 && !ctx.inCase) {
    const used = d.labels.packs.filter((p) => usedPacks(t).has(p.id)).length;
    out.push({ kind: "heading", level: 2, text: "Label packs" });
    out.push({
      kind: "text",
      style: "small",
      text: `Made with ${formatInt(d.labels.packs.length)} label pack${d.labels.packs.length === 1 ? "" : "s"}; ${used === 0 ? "none names an address this trace shows" : `the appendix lists the ${used === 1 ? "one" : formatInt(used)} that name${used === 1 ? "s" : ""} an address this trace shows, with the start of ${used === 1 ? "its" : "each one's"} SHA3-256 digest`}. Every pack's full digest is in the trace's JSON export and its evidence bundle; the label data digest in the record above is over every pack's id and digest.`,
    });
  }
  return out;
}

/** Characters of a pack's digest printed in the appendix. */
export const PACK_DIGEST_CHARS = 16;

/** The label packs that name an address a trace shows: of the packs it was made with, the only
 * ones that bear on what it says (ADR-0089). The list a contract was known by (its code,
 * ADR-0127), or an address (a key in its script, ADR-0132), labels no address itself, but the
 * end's name rests on it. */
export function usedPacks(view: AnyTrace): Set<string> {
  const t = toTrace(view);
  const out = new Set<string>();
  for (const l of traceLabels(t)) if (l.claim.kind === "attribution") out.add(l.claim.source);
  for (const l of t.leads) {
    const list = depositCodeList(l.claim);
    if (list) out.add(list);
    for (const p of keyPacks(l.claim)) out.add(p);
    // A name worked out from the label on another address rests on that label's list.
    const from = nameRecord(t, l);
    if (from) out.add(from.label.pack);
  }
  for (const r of t.labelRecords ?? []) out.add(r.label.pack);
  // Who sent the payment is said by its label too (`senderText`).
  for (const l of t.source.view.label_notes?.senders ?? []) if (l.claim.kind === "attribution") out.add(l.claim.source);
  return out;
}

/** The label packs the traces were made with, as a table at the report's end (before: it
 * was a paragraph of ids and digests after each trace). One row a pack and digest; in a case
 * report, the traces made with it. Only the packs whose labels a trace shows have a row
 * (ADR-0089: over a hundred rows printed pages that bore on nothing); the others are counted,
 * and every one is in the trace's export and under the label data digest. Where a pack came with a
 * fetched label file (ADR-0130), a column says which file each is from. */
export function packAppendix(traces: { id: string; view: AnyTrace }[], single: boolean): Block[] {
  const rows = new Map<string, { id: string; digest: string; from: string; traces: string[] }>();
  let fetched = false;
  const others = new Set<string>();
  for (const x of traces) {
    const d = toTrace(x.view).source.view.data;
    const used = usedPacks(x.view);
    for (const p of d?.labels.packs ?? []) {
      const key = `${p.id} ${p.digest}`;
      if (!used.has(p.id)) {
        others.add(key);
        continue;
      }
      // The same text can be one trace's built-in pack and come with another's label file: a row each.
      // Without one there is no column to tell two rows apart by.
      const from = d ? packFrom(p, d.labels) : "";
      if (p.origin === "label file") fetched = true;
      const rowKey = p.origin === "label file" ? `${key} ${from}` : key;
      const row = rows.get(rowKey) ?? { id: p.id, digest: p.digest, from, traces: [] };
      if (!row.traces.includes(x.id)) row.traces.push(x.id);
      rows.set(rowKey, row);
    }
  }
  for (const r of rows.values()) others.delete(`${r.id} ${r.digest}`);
  if (rows.size === 0 && others.size === 0) return [];
  const sorted = [...rows.values()].sort((a, b) => a.id.localeCompare(b.id) || a.digest.localeCompare(b.digest) || a.from.localeCompare(b.from));
  const all = traces.length;
  const made = single ? "the trace was" : "the traces were";
  const shows = single ? "the trace shows" : "a trace shows";
  const rest =
    others.size === 0
      ? ""
      : ` The other ${formatInt(others.size)} pack${others.size === 1 ? "" : "s"} ${made} made with name${others.size === 1 ? "s" : ""} no address ${single ? "it" : "they"} show${single ? "s" : ""}.`;
  const lead =
    sorted.length === 0
      ? others.size === 1
        ? `The one label pack ${made} made with names no address ${shows}.`
        : `None of the ${formatInt(others.size)} label packs ${made} made with names an address ${shows}.`
      : `${sorted.length === 1 ? "The label pack that names" : `The ${formatInt(sorted.length)} label packs that name`} an address ${shows}: each pack's id and the first ${PACK_DIGEST_CHARS} characters of its file's SHA3-256.${rest}`;
  return [
    { kind: "heading", level: 1, text: "Appendix: label pack digests" },
    {
      kind: "text",
      style: "small",
      text: `${lead} ${single ? "Every pack's full digest is in the trace's JSON export and its evidence bundle" : "Every pack's full digest is in the case file and each trace's export"}; the label data digest in each trace's record is over every pack's id and digest. Only the labels that matched, listed with each trace, bear on it.${fetched ? ` A pack from a label file was fetched after OpenChainTrail was built: its text is the file of its name in ${PACK_FILES} at the commit given.` : ""}`,
    },
    ...(sorted.length === 0 ? [] : [{
      kind: "table",
      columns: fetched
        ? [
            { title: "Label pack", width: single ? 0.32 : 0.28, mono: true },
            { title: "SHA3-256 (start)", width: single ? 0.26 : 0.24, mono: true },
            { title: "From", width: single ? 0.42 : 0.32 },
            ...(single ? [] : [{ title: "Traces", width: 0.16 }]),
          ]
        : single
        ? [
            { title: "Label pack", width: 0.55, mono: true },
            { title: "SHA3-256 (start)", width: 0.45, mono: true },
          ]
        : [
            { title: "Label pack", width: 0.42, mono: true },
            { title: "SHA3-256 (start)", width: 0.33, mono: true },
            { title: "Traces", width: 0.25 },
          ],
      rows: sorted.map((r) => [
        r.id,
        r.digest.slice(0, PACK_DIGEST_CHARS),
        ...(fetched ? [r.from] : []),
        ...(single ? [] : [r.traces.length === all ? "all" : r.traces.join(", ")]),
      ]),
    } satisfies Block]),
  ];
}

function withBreak(blocks: Block[]): Block[] {
  return blocks.length > 0 ? [{ kind: "pagebreak" }, ...blocks] : [];
}

/** The cover's line on the ChainTrail that made the report, where it is known. */
export function madeWithMeta(app: string | undefined): { label: string; value: string }[] {
  return app ? [{ label: "Made with", value: `OpenChainTrail ${app}` }] : [];
}

export function footerText(title: string, generatedAt: Date): string {
  return `OpenChainTrail · ${title} · made ${formatUtc(generatedAt.getTime() / 1000)} · Leads are leads, not proof: inferences and labels are marked as such`;
}

/** Every report is finished here: one made in the demo says so in its title (the cover, every
 * page, the file's title), its footer and right under its cover, whatever it is saved as. */
export function finishReport(title: string, generatedAt: Date, appVersion: string | null, blocks: Block[], demo = isDemo()): ReportDoc {
  if (!demo) return { title, footer: footerText(title, generatedAt), generatedAt, appVersion, blocks };
  const named = `${DEMO_TITLE}${title}`;
  return {
    title: named,
    // One line: that it is a demo matters more than how to read it, and its first page says both.
    footer: `OpenChainTrail · ${named} · made ${formatUtc(generatedAt.getTime() / 1000)} · Not to be handed over`,
    generatedAt,
    appVersion,
    blocks: blocks.flatMap((b): Block[] => (b.kind === "cover" ? [{ ...b, title: `${DEMO_TITLE}${b.title}` }, { kind: "callout", tone: "bad", text: DEMO_TEXT }] : [b])),
  };
}

/** A report on one trace (live, or saved in a case with its notes). */
export function traceReport(view: AnyTrace, ctx: TraceContext = {}, generatedAt = new Date()): ReportDoc {
  const t = toTrace(view);
  const title = "Trace report";
  const followed = ctx.followed ?? [];
  const all = [{ id: "1", view }, ...followed.map((f) => ({ id: String(f.n), view: f.trace }))];
  return finishReport(
    title,
    generatedAt,
    ctx.app ?? t.source.view.data?.app_version ?? null,
    [
      {
        kind: "cover",
        title: "Trace report",
        // The payment's address and transaction stand in full right under the cover.
        subtitle: ctx.heading ?? (severalStarts(t) ? traceHeading(t) : `${t.direction === "forward" ? "Forward" : "Backward"} trace on ${CHAIN_NAMES[t.chain]}`),
        meta: [
          ...(ctx.caseTitle ? [{ label: "Case", value: ctx.caseTitle }] : []),
          { label: "Chain", value: CHAIN_NAMES[t.chain] },
          { label: "Direction", value: t.direction === "forward" ? "Forward" : "Backward" },
          { label: "Traced", value: t.source.view.generated_at ? formatUtc(t.source.view.generated_at) : "not recorded" },
          ...(followed.length > 0 ? [{ label: "And", value: followedCover(followed) }] : []),
          { label: "Report made", value: formatUtc(generatedAt.getTime() / 1000) },
          ...madeWithMeta(ctx.app),
        ],
      },
      ...paymentBlocks(t),
      ...aboutBlocks(ctx.about),
      ...traceBlocks(t, { ...ctx, covered: true, guide: READING_GUIDE.map((text): Block => ({ kind: "text", text, style: "small" })) }),
      // The traces followed on from it (ADR-0074): each a part of its own, with its own answer,
      // route, leads, accounting and facts check; the case's notes are said once, above.
      ...followed.flatMap((f): Block[] => [
        { kind: "pagebreak" },
        ...traceBlocks(f.trace, {
          heading: followedHeading(f),
          caseTitle: ctx.caseTitle,
          annotations: ctx.annotations,
          sections: ctx.sections,
          verification: f.verification,
          inCase: ctx.inCase,
          pictures: f.pictures,
        }),
      ]),
      ...withBreak(accuracyBlocks(all)),
      ...(!ctx.sections || ctx.sections.has("packs") ? withBreak(packAppendix(all, followed.length === 0)) : []),
    ],
  );
}

/** Said before the findings of a case report. */
export const FINDINGS_GUIDE =
  "Findings are written by the person who made this report: the observation is their summary of the records listed under it (which a reader can check), the assessment is their conclusion, and the confidence is theirs. OpenChainTrail did not write, score or check them.";

/** The case's findings (ADR-0036): observation and records apart from the assessment, all
 * marked as the investigator's. Records no longer in the case are listed as such. */
export function findingBlocks(file: CaseFile): Block[] {
  const findings = file.findings ?? [];
  if (findings.length === 0) return [];
  const out: Block[] = [
    { kind: "heading", level: 2, text: "Findings" },
    { kind: "text", style: "small", text: FINDINGS_GUIDE },
  ];
  for (const f of findings) {
    out.push(
      { kind: "heading", level: 3, text: `Finding ${f.id}: ${f.title}` },
      {
        kind: "fields",
        rows: [
          {
            label: "How sure the writer is",
            value: f.confidence ? `${FINDING_CONFIDENCE[f.confidence]} (their own judgement, not computed)` : "Not stated",
          },
          { label: "Last changed", value: formatUtc(f.updated_at) },
        ],
      },
    );
    if (f.observation.trim())
      out.push({
        kind: "note",
        title: writtenSimply(f) ? SIMPLE_REPORT_TITLE : "Observation: the writer's summary of the records below",
        text: f.observation,
      });
    out.push({ kind: "text", style: "bold", text: "Records it rests on" });
    out.push(
      f.records.length === 0
        ? { kind: "text", style: "warn", text: "No records are linked to this finding." }
        : {
            kind: "list",
            items: f.records.map((r) => `${recordLine(file, r)}${recordId(r)}`),
          },
    );
    if (f.assessment.trim())
      out.push({ kind: "note", title: "Assessment: the writer's conclusion, not a fact established by OpenChainTrail", text: f.assessment });
    if (f.limitations.trim()) out.push({ kind: "note", title: "Limitations, as the writer states them", text: f.limitations });
    if (f.questions.trim()) out.push({ kind: "note", title: "Open questions, as the writer lists them", text: f.questions });
  }
  return out;
}

/** The full id of an address or transaction record (the list text shortens it). */
function recordId(r: CaseFile["findings"][number]["records"][number]): string {
  if (r.kind === "address") return `\n${r.address}`;
  if (r.kind === "transaction") return `\n${r.txid}`;
  return "";
}

/** What the check before the report pointed out (`caseChecks`), for its readers. */
export function limitBlocks(checks: CaseCheck[]): Block[] {
  const out: Block[] = [
    { kind: "heading", level: 2, text: "Limits of this report" },
    {
      kind: "text",
      style: "small",
      text: "What OpenChainTrail's check of the case pointed out when this report was made. It lists; it changed nothing and left nothing out.",
    },
  ];
  if (checks.length === 0) out.push({ kind: "text", text: "The check pointed nothing out." });
  for (const g of byLevel(checks)) {
    out.push({ kind: "text", style: g.level === "note" ? "bold" : "warn", text: `${LEVEL_NAMES[g.level]} (${formatInt(g.checks.length)})` });
    out.push({ kind: "list", items: g.checks.map(checkLine) });
  }
  out.push({ kind: "text", style: "small", text: CHECKED });
  return out;
}

/** The rules that decided something in these traces, each with the saved traces it is used in. */
export function rulesUsed(traces: { id: string; view: AnyTrace }[]): { rule: Rule; traces: string[] }[] {
  const used = new Map<string, { rule: Rule; traces: string[] }>();
  const add = (rule: Rule | undefined, id: string) => {
    if (!rule) return;
    const u = used.get(rule.id) ?? { rule, traces: [] };
    if (!u.traces.includes(id)) u.traces.push(id);
    used.set(rule.id, u);
  };
  for (const { id, view } of traces) {
    const t = toTrace(view);
    // Every trace reads the chain, whatever its leads go on to say.
    add(ruleById("fact"), id);
    for (const l of t.leads) for (const r of leadReasons(t, l)) add(r.rule, id);
    // A cross-chain link is no transfer of the trace: the lead at its bridge says how its amount is known.
    for (const e of t.graph.edges) if (!e.cross) for (const r of edgeReasons(t, e)) add(r.rule, id);
    for (const s of t.labelsSeen) add(claimRule(s.claim), id);
  }
  return [...used.values()];
}

/** The method behind the report's verdicts: the engine's own rules (the list behind "Why am
 * I seeing this?"), only those these traces used. `appVersion`: the ChainTrail that makes the
 * report, whose rules these are (null: not known). A trace made by another version is named,
 * because it keeps that version's verdicts and a threshold can have changed since. */
export function methodBlocks(traces: { id: string; view: AnyTrace }[], appVersion: string | null = null): Block[] {
  const used = rulesUsed(traces);
  if (used.length === 0) return [];
  const out: Block[] = [
    { kind: "heading", level: 1, text: "Method: the rules behind this report's verdicts" },
    {
      kind: "text",
      style: "small",
      text: `Each rule below decided something in a trace of this report. They are the trace engine's own list, with the thresholds its code holds, printed as ${appVersion ? `OpenChainTrail ${appVersion}` : "the version of OpenChainTrail"} that made this report applies them; the full method is in docs/TRACING.md of the OpenChainTrail source, at the section named. A rule says how a verdict was reached and what it does not establish: it adds no evidence to what a lead lists.`,
    },
  ];
  const versionOf = (view: AnyTrace) => toTrace(view).source.view.data?.app_version ?? null;
  const others = traces.filter((x) => rulesVersionNote(versionOf(x.view), appVersion) !== null);
  if (others.length > 0)
    out.push({
      kind: "text",
      style: "bold",
      text: `${appVersion ? "Not made by that version" : "This report's own version could not be read, so it cannot be compared with the traces'"}: ${others
        .map((x) => `Trace ${x.id} (${versionOf(x.view) ? `OpenChainTrail ${versionOf(x.view)}` : "version not recorded"})`)
        .join("; ")}. A saved trace keeps the verdicts of the version that made it, so a threshold below can have been different when ${others.length === 1 ? "that trace was" : "those traces were"} made.`,
    });
  for (const { rule, traces: ids } of used) {
    out.push({ kind: "heading", level: 3, text: rule.name });
    out.push({
      kind: "fields",
      rows: [
        { label: "What it is", value: rule.detects },
        { label: "How it decides", value: rule.thresholds.map((x) => `- ${x}`).join("\n") },
        { label: "What it does not establish", value: rule.limits },
        { label: "Method", value: sectionText(rule) },
        { label: "Used in", value: ids.map((id) => `Trace ${id}`).join(", ") },
      ],
    });
  }
  return out;
}

/** How accurate the method is (ADR-0040): how ChainTrail's facts are checked, and for each rule
 * these traces used, how it did where it was tested, or that it was not measured. Every count
 * comes from the generated measurement files (lib/accuracy.ts); nothing is said about this
 * report's own leads beyond what each lead states. */
function accuracyBlocks(traces: { id: string; view: AnyTrace }[]): Block[] {
  const used = rulesUsed(traces).map((u) => u.rule);
  if (used.length === 0) return [];
  const items = itemsForRules(used.map((r) => r.id));
  const measured = new Set(items.flatMap((x) => x.plain.rules));
  // Facts are checked, not measured; every other rule used either has a test below or is named as untested.
  const tried = used.filter((r) => !measured.has(r.id) && TRIED[r.id]);
  const untested = used.filter((r) => r.id !== "fact" && !measured.has(r.id) && !TRIED[r.id]);
  const total = FACT_CHECKS.reduce((a, x) => a + x.traces, 0);
  const out: Block[] = [
    { kind: "heading", level: 1, text: "How accurate the method is" },
    { kind: "heading", level: 2, text: "How the facts are checked" },
    {
      kind: "text",
      text: `On-chain facts are read from the blockchain. OpenChainTrail checks how it reads them: ${total} recorded traces were checked fact by fact against independent sources by a checker with its own request and reading code, and every release is checked again live and does not ship with a wrong fact. Whether the facts of each trace in this report were checked is stated under that trace.`,
    },
    { kind: "list", items: FACT_CHECKS.map(factCheckLine) },
    { kind: "heading", level: 2, text: "How the inferences did where they were tested" },
    { kind: "text", style: "small", text: NOT_A_PROMISE },
  ];
  if (items.length === 0 && tried.length === 0)
    out.push({ kind: "text", text: "None of the rules this report used has a measured result yet." });
  for (const x of items) {
    out.push({ kind: "heading", level: 3, text: x.plain.ask });
    out.push({
      kind: "fields",
      rows: [
        { label: "Tested on", value: x.plain.cases },
        { label: "Result", value: x.outcome },
        { label: "If it gets this wrong", value: x.plain.ifWrong },
        { label: "What the test does not show", value: x.plain.caveat },
        { label: "Percentage", value: rateText(x.row) },
      ],
    });
  }
  for (const r of tried) {
    out.push({ kind: "heading", level: 3, text: r.name });
    out.push({ kind: "text", text: TRIED[r.id]! });
  }
  if (untested.length > 0)
    out.push({
      kind: "text",
      text: `Not measured: ${untested.map((r) => r.name).join(", ")}. No result is known for ${untested.length === 1 ? "this rule" : "these rules"} beyond what the Method part says ${untested.length === 1 ? "it does" : "they do"} not establish.`,
    });
  out.push({
    kind: "text",
    style: "small",
    text: 'Every measurement, with its cases and sources, is in docs/tracing/ERROR_RATES.md of the OpenChainTrail source and on the app\'s Accuracy page.',
  });
  return out;
}

export interface CaseReportOptions {
  /** The parts to print; absent: all of them. */
  sections?: ReadonlySet<ReportSection>;
  /** What the check before the report pointed out (the "Limits" part); absent: it was not run. */
  checks?: CaseCheck[];
  /** The checks of the saved traces' facts, as the activity log records them (null or absent:
   * the log could not be read, and each trace says so). */
  verifications?: CaseVerifications | null;
  /** The ChainTrail that makes the report (its rules are the Method part's); null: not known. */
  appVersion?: string | null;
  /** The same with its build, as the cover prints it (`madeWith`). */
  app?: string;
  /** Pictures of the saved traces' 3D scenes, by trace id (those this computer could draw). */
  scenes?: ReadonlyMap<string, ScenePicture>;
  /** The balance and freeze state read at the address each traced payment went to, by trace id. */
  freezes?: ReadonlyMap<string, FreezeReading | "not_read">;
  /** The case's pictures (ADR-0075): snips, each printed in its trace's part, and the supplied
   * ones, in a part of their own. Left-out ones are not given. */
  pictures?: ReportPicture[];
}

/** The case report's part with the pictures the investigator supplied, in their order. */
export function suppliedBlocks(pictures: readonly ReportPicture[]): Block[] {
  const supplied = inOrder(
    pictures.filter((p) => p.kind === "supplied" && !p.left_out),
    null,
  );
  if (supplied.length === 0) return [];
  return [
    { kind: "pagebreak" },
    { kind: "heading", level: 1, text: SUPPLIED_HEADING },
    { kind: "text", style: "small", text: SUPPLIED_GUIDE },
    ...supplied.flatMap((p) => pictureBlocks(p, SUPPLIED_HEADING)),
  ];
}

/** A report on a whole case: its notes, the investigator's findings, every saved trace as it
 * was found, and the notes on addresses and transactions. */
export function caseReport(file: CaseFile, traces: CaseTraceView[], generatedAt = new Date(), options: CaseReportOptions = {}): ReportDoc {
  const title = `Case report: ${file.title}`;
  const has = (part: ReportSection) => !options.sections || options.sections.has(part);
  const left = REPORT_SECTIONS.filter((x) => !has(x.id));
  const blocks: Block[] = [
    {
      kind: "cover",
      title: "Case report",
      subtitle: file.title,
      meta: [
        { label: "Saved traces", value: formatInt(file.traces.length) },
        { label: "Findings", value: formatInt(file.findings?.length ?? 0) },
        { label: "Case started", value: formatUtc(file.created_at) },
        { label: "Report made", value: formatUtc(generatedAt.getTime() / 1000) },
        ...madeWithMeta(options.app),
      ],
    },
  ];
  // What was left out is said first: a reader must not take a shorter report for the whole.
  if (left.length > 0)
    blocks.push({
      kind: "text",
      style: "bold",
      text: `Left out of this report: ${left.map((x) => x.name).join("; ")}. ${ALWAYS_IN_REPORT}`,
    });
  // The details the person making the report gave (ADR-0068): on its first page.
  blocks.push(...aboutBlocks(file.about));
  // The answer of every saved trace first, before the case's details (ADR-0047).
  const answers: Block[] = [];
  for (const e of file.traces) {
    const saved = traces.find((x) => x.entry.id === e.id);
    if (!saved) continue;
    const t = toTrace(saved.view);
    restoreWorth(saved);
    answers.push(
      { kind: "heading", level: 3, text: `Trace ${e.id}: ${e.title}` },
      ...paymentBlocks(t, { heading: false, short: true }),
      ...pastServiceBlocks(t, pastByTrail(t)),
      ...answerBlocks(t, null, false, pastByTrail(t)),
      // The look past a sweep kept with the saved trace, as its own report prints it.
      ...(importedMark(e) === undefined ? lookBlocks(savedLook(saved.view_state)) : []),
      // The urgent part of a case, on its first pages as on a trace's own report (ADR-0084).
      ...freezeRouteBlocks(t, options.freezes?.get(e.id)),
      ...traceAboutBlocks(e.about),
    );
  }
  if (answers.length > 0)
    blocks.push({ kind: "heading", level: 2, text: file.traces.length === 1 ? "The answer" : "The answers, trace by trace" }, ...answers, {
      kind: "text",
      style: "small",
      text: ANSWER_GUIDE,
    }, { kind: "heading", level: 2, text: "The case" });
  blocks.push(
    {
      kind: "fields",
      rows: [
        { label: "Case", value: file.id, mono: true },
        { label: "Started", value: formatUtc(file.created_at) },
        { label: "Last changed", value: formatUtc(file.updated_at) },
        { label: "Report made", value: formatUtc(generatedAt.getTime() / 1000) },
        { label: "Saved traces", value: formatInt(file.traces.length) },
        { label: "Notes on addresses and transactions", value: formatInt(file.annotations.length) },
        { label: "Findings", value: formatInt(file.findings?.length ?? 0) },
      ],
    },
    ...READING_GUIDE.map((text): Block => ({ kind: "text", text, style: "small" })),
    {
      kind: "text",
      style: "small",
      text: "Every trace is shown as it was found when it was saved, with what it was made with (data source, chain tip, label data). Funds may have moved and labels may have changed since.",
    },
  );
  if (has("limits") && options.checks) blocks.push(...limitBlocks(options.checks));
  if (has("notes") && file.notes.trim())
    blocks.push({ kind: "heading", level: 2, text: "Case notes" }, { kind: "note", title: `${INVESTIGATOR_NOTE}. On the case`, text: file.notes });
  if (has("findings")) blocks.push(...findingBlocks(file));
  blocks.push({ kind: "heading", level: 2, text: "Saved traces" });
  if (file.traces.length === 0) blocks.push({ kind: "text", text: "This case has no saved traces." });
  else
    blocks.push({
      kind: "table",
      columns: [
        { title: "Trace", width: 0.07 },
        { title: "Title", width: 0.3 },
        { title: "Traced", width: 0.17 },
        { title: "Amount", width: 0.2 },
        { title: "Leads", width: 0.08, right: true },
        { title: "Chain tip", width: 0.18 },
      ],
      rows: file.traces.map((e) => [
        e.id,
        `${e.title}${e.partial ? "\n(partial results)" : ""}`,
        `${e.direction}, ${CHAIN_NAMES[e.chain]}\n${formatUtc(e.generated_at)}`,
        `${formatUnits(e.seed_amount, e.decimals, e.chain === "bitcoin" ? 8 : 2)} ${e.symbol}`,
        formatInt(e.leads),
        e.tip_height !== null ? `block ${formatInt(e.tip_height)}` : "not recorded",
      ]),
    });
  for (const e of file.traces) {
    const saved = traces.find((x) => x.entry.id === e.id);
    blocks.push({ kind: "pagebreak" });
    if (!saved) {
      blocks.push(
        { kind: "heading", level: 1, text: `Trace ${e.id}: ${e.title}` },
        { kind: "text", style: "warn", text: "This saved trace could not be read, so it is not in this report." },
      );
      continue;
    }
    blocks.push(
      ...traceBlocks(saved.view, {
        heading: `Trace ${e.id}: ${e.title}`,
        savedAt: e.saved_at,
        traceNote: e.note,
        annotations: file.annotations,
        imported: importedMark(e),
        inCase: true,
        answered: true,
        scene: options.scenes?.get(e.id) ?? null,
        sections: options.sections,
        recorded: options.verifications?.byTrace.has(e.id) ? (options.verifications.byTrace.get(e.id) ?? null) : "unknown",
        logDamaged: options.verifications?.damaged,
        pictures: (options.pictures ?? []).filter((p) => p.trace === e.id),
      }),
    );
  }
  blocks.push(...suppliedBlocks(options.pictures ?? []));
  if (has("item_notes") && file.annotations.length > 0) {
    blocks.push({ kind: "pagebreak" }, { kind: "heading", level: 1, text: "Notes on addresses and transactions" });
    for (const a of file.annotations)
      blocks.push({ kind: "note", title: `${noteTitle(a)} (${CHAIN_NAMES[a.chain]})`, text: a.note });
  }
  if (has("method")) {
    const method = methodBlocks(
      traces.filter((x) => file.traces.some((e) => e.id === x.entry.id)).map((x) => ({ id: x.entry.id, view: x.view })),
      options.appVersion ?? null,
    );
    if (method.length > 0) blocks.push({ kind: "pagebreak" }, ...method);
  }
  if (has("accuracy")) {
    const accuracy = accuracyBlocks(traces.filter((x) => file.traces.some((e) => e.id === x.entry.id)).map((x) => ({ id: x.entry.id, view: x.view })));
    if (accuracy.length > 0) blocks.push({ kind: "pagebreak" }, ...accuracy);
  }
  if (has("packs"))
    blocks.push(...withBreak(packAppendix(traces.filter((x) => file.traces.some((e) => e.id === x.entry.id)).map((x) => ({ id: x.entry.id, view: x.view })), false)));
  return finishReport(title, generatedAt, options.app ?? options.appVersion ?? null, withContents(blocks));
}

/** The blocks with a contents list before "The case" (or at the end of the opening when there
 * is no such heading): the report's parts, and the parts of its opening. A heading's place in
 * the list is its count among the headings, which a graph's title is one of. */
export function withContents(blocks: Block[]): Block[] {
  const items: { text: string; level: 1 | 2; ordinal: number }[] = [];
  let ordinal = 0;
  let opening = true;
  for (const b of blocks) {
    if (b.kind === "graph") ordinal += 1;
    if (b.kind !== "heading") continue;
    if (b.level === 1) {
      opening = false;
      items.push({ text: b.text, level: 1, ordinal });
    } else if (b.level === 2 && opening) items.push({ text: b.text, level: 1, ordinal });
    else if (b.level === 2 && CONTENTS_PARTS.some((p) => b.text.startsWith(p))) items.push({ text: b.text, level: 2, ordinal });
    ordinal += 1;
  }
  if (items.length < 4) return blocks;
  const at = blocks.findIndex((b) => b.kind === "heading" && b.text === "The case");
  const i = at >= 0 ? at : blocks.findIndex((b) => b.kind === "pagebreak");
  if (i < 0) return blocks;
  return [...blocks.slice(0, i), { kind: "contents", items }, ...blocks.slice(i)];
}

/** The parts of a trace the contents list names under it. */
const CONTENTS_PARTS = ["The main route", "For a records request", "Leads (", "Transfers (", "Lead details and paths"];

/** When a lead was reached, in the report's fields. A Bitcoin service found by the transaction
 * that moved the funds on from its address says both: when the funds arrived, and that
 * transaction with its time (ADR-0068: "First seen" was the sweep's time, hours after the
 * deposit). */
function leadWhen(t: Trace, l: MLead): { label: string; value: string }[] {
  const spend = foundBySpend(t, l);
  if (spend)
    return [
      ...(spend.arrived !== null ? [{ label: "Funds arrived", value: formatUtc(spend.arrived) }] : []),
      {
        label: "Found by",
        value: `transaction ${spend.txid}${spend.time !== null ? ` (${formatUtc(spend.time)})` : ""}, which moved the funds on from the address and shows it is a service; it is the last of the steps below`,
      },
    ];
  return l.first_time !== null ? [{ label: "First seen", value: formatUtc(l.first_time) }] : [];
}
