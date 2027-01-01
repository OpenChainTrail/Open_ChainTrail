// The evidence bundle (ADR-0060): one ZIP holding a trace's report, its result, the facts it
// read, the log of every request sent for it, and a checksum of each file. This module says
// what is in it, as pure functions; `bundleExport.ts` gathers the parts and saves it.
//
// What the checksums show is stated in the bundle's own README, and nowhere more than this:
// that the files are the ones the bundle was made with. Never that the trace is right.

import type { CalendarAnswerView, CasePicture, RequestList, TraceAnswersView } from "../api/types";
import { csvCell, formatInt } from "./format";
import { DEMO_TEXT } from "./demo";
import { attestations, bytesHex, commitment, hexBytes, otsFile, readCalendarAnswer } from "./ots";
import { sha256Hex } from "./sha256";

/** The file whose SHA-256 is the bundle's fingerprint. */
export const SUMS_NAME = "SHA256SUMS";
/** The OpenTimestamps proof of [`SUMS_NAME`] (ADR-0072): `ots verify SHA256SUMS.ots`. */
export const OTS_NAME = `${SUMS_NAME}.ots`;
/** What the timestamp's calendars answered, in words. */
export const TIMESTAMP_NAME = "TIMESTAMP.txt";
/** The table of the answers as received. */
export const ANSWERS_CSV = "answers.csv";

/** One answer as received, as the bundle holds it (ADR-0072). */
export interface BundleAnswer {
  sha256: string;
  host: string;
  bytes: Uint8Array;
  /** The main route's transactions it names. */
  names: string[];
}

/** The answers as received for the main route's transactions, when the user chose them. */
export interface BundleAnswers {
  /** The trace's answers are still held (only the newest four traces of this app run). */
  held: boolean;
  answers: BundleAnswer[];
  /** The main route's transactions asked for. */
  txs: string[];
  /** Answers of the trace not kept: too large, or past the limit in all. */
  notKept: number;
  /** Answers of the trace not kept because they held a key or answered a token request. */
  withheld: number;
  /** Answers handed out whose bytes did not hash to a request of the list: left out. */
  unmatched: number;
}

/** The parts of a bundle; a part that is not held is `null` and the README says why. */
export interface BundleParts {
  /** "ChainTrail 0.1.0", as the trace's record or the app states it. */
  app: string;
  /** What was traced, in one line. */
  subject: string;
  /** Made in the demo, from recorded example data: the README says so first. */
  demo?: boolean;
  /** Of a trace from an imported case file: its mark in words (ADR-0088), first in the README. */
  imported?: string;
  made: Date;
  /** `report.pdf`: the report as "Save report (PDF)" makes it. */
  pdf: Uint8Array;
  /** `report.html`: the same report as one web page, readable by a screen reader. */
  html: string;
  /** `trace.json`: the result as "Save report (JSON)" writes it. */
  json: string;
  /** What `trace.json` says of a fetched label file, where the trace used one (ADR-0130). */
  labelFile?: string | null;
  /** `leads.csv`: the leads as "Save leads (CSV)" writes them. */
  leads: string;
  /** `facts.json`: every fact the trace read (the evidence file's text). */
  facts: string | null;
  /** The requests the trace sent. */
  traceRequests: RequestList | null;
  /** The requests of the facts check included, and when it ran (Unix seconds). */
  check: { at: number; requests: RequestList | null } | null;
  /** The answers as received, when chosen (ADR-0072); absent or null: not chosen. */
  answers?: BundleAnswers | null;
  /** A timestamp of the fingerprint was chosen: its files are added after the checksums, from
   * them ([`timestampFiles`]). */
  timestamp?: boolean;
  /** The investigator's pictures the report prints (ADR-0075), each file as it was taken. */
  pictures?: { p: CasePicture; bytes: Uint8Array }[];
}

/** The table of the bundle's pictures. */
export const PICTURES_CSV = "pictures.csv";

/** A picture's file in the bundle: `pictures/p3.png`. */
export function pictureFileName(p: CasePicture): string {
  return `pictures/${p.id}.${p.format === "jpeg" ? "jpg" : "png"}`;
}

/** Each picture's file, what it shows, when it was taken, the investigator's words, its crop and
 * its fingerprint. */
export function picturesCsv(list: { p: CasePicture }[]): string {
  const rows = [["file", "picture", "made", "what_it_shows", "taken_utc", "words_of_the_person_making_the_report", "crop_x_y_width_height", "sha256"]];
  for (const { p } of list)
    rows.push([
      pictureFileName(p),
      p.id,
      p.kind === "supplied" ? "supplied by the person making the report" : "taken in OpenChainTrail",
      p.kind === "supplied" ? "" : p.shows,
      p.kind === "supplied" ? "" : new Date(p.taken_at * 1000).toISOString().replace(/\.\d+Z$/, "Z"),
      p.words,
      p.crop ? `${p.crop.x} ${p.crop.y} ${p.crop.width} ${p.crop.height}` : "",
      p.sha256,
    ]);
  return rows.map((r) => r.map(csvCell).join(",")).join("\r\n") + "\r\n";
}

/** Base64 (RFC 4648) to bytes. */
export function fromBase64(text: string): Uint8Array {
  const bin = atob(text);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** The answers the service handed out, kept only where their bytes hash to the SHA-256 the
 * request list holds: so each file's name, its line in SHA256SUMS and its request agree. */
export function bundleAnswers(view: TraceAnswersView, txs: string[], requests: RequestList | null): BundleAnswers {
  const listed = new Set((requests?.requests ?? []).map((r) => r.sha256).filter((h): h is string => !!h));
  const answers: BundleAnswer[] = [];
  const seen = new Set<string>();
  let unmatched = 0;
  for (const a of view.answers) {
    const bytes = fromBase64(a.base64);
    const hash = sha256Hex(bytes);
    if (hash !== a.sha256 || !listed.has(hash)) {
      unmatched++;
      continue;
    }
    if (seen.has(hash)) continue;
    seen.add(hash);
    answers.push({ sha256: hash, host: a.host, bytes, names: a.names });
  }
  return { held: view.held, answers, txs, notKept: view.not_kept, withheld: view.withheld, unmatched };
}

/** What an answer's bytes are, by their first look: JSON, other text, or neither. */
function answerExt(bytes: Uint8Array): "json" | "txt" | "bin" {
  let text: string;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return "bin";
  }
  try {
    JSON.parse(text);
    return "json";
  } catch {
    return "txt";
  }
}

/** An answer's file in the bundle: named by its SHA-256. */
export function answerFileName(a: BundleAnswer): string {
  return `answers/${a.sha256}.${answerExt(a.bytes)}`;
}

/** The answers as a table: which host sent each file and which transactions it names. */
export function answersCsv(answers: BundleAnswer[]): string {
  const rows = answers.map((a) => [a.sha256, a.host, answerFileName(a), String(a.bytes.length), a.names.join(" ")].map(csvCell).join(","));
  return ["answer_sha256,host,file,answer_bytes,transactions_named", ...rows].join("\r\n") + "\r\n";
}

function answersLines(a: BundleAnswers): string[] {
  if (a.answers.length === 0) return [];
  const hosts = [...new Set(a.answers.map((x) => x.host))].sort();
  return [
    "  answers/",
    `      The answers as received for the main route's ${formatInt(a.txs.length)} transaction${a.txs.length === 1 ? "" : "s"}: ${formatInt(a.answers.length)} file${a.answers.length === 1 ? "" : "s"} from ${hosts.join(", ")}.`,
    "      Each file is the bytes a data source sent, as they came; its name is their SHA-256,",
    "      the hash requests-trace.csv lists for the request that brought it. Only answers that",
    "      name one of those transactions are here; the others are listed by their hash alone.",
    `  ${ANSWERS_CSV}`,
    "      One row per answer: its SHA-256, the host, the file and the transactions it names.",
  ];
}

function answersMissing(a: BundleAnswers): string[] {
  const out: string[] = [];
  if (!a.held)
    out.push(
      "answers/: you chose to include the answers as received, but they are no longer held for this trace. OpenChainTrail keeps them in memory only, for the newest four traces of this run of the app, never in a case file. Trace it again to include them.",
    );
  else if (a.answers.length === 0)
    out.push(
      "answers/: no answer naming the main route's transactions was read over the network for this trace (data the local cache already held sent no request).",
    );
  if (a.notKept > 0)
    out.push(
      `answers/: ${formatInt(a.notKept)} answer${a.notKept === 1 ? " this trace read was" : "s this trace read were"} too large to keep as received (over 4 MB, or past 64 MB for the trace); ${a.notKept === 1 ? "it is" : "they are"} listed by hash alone.`,
    );
  if (a.withheld > 0)
    out.push(
      `answers/: ${formatInt(a.withheld)} answer${a.withheld === 1 ? " was" : "s were"} left out because ${a.withheld === 1 ? "it" : "they"} held an API key or answered a key's request for a token; never kept.`,
    );
  if (a.unmatched > 0)
    out.push(`answers/: ${formatInt(a.unmatched)} answer${a.unmatched === 1 ? " was" : "s were"} left out because ${a.unmatched === 1 ? "its" : "their"} bytes did not hash to a request of the list.`);
  return out;
}

/** A request list as CSV: one row per request, in the order the answers came. */
export function requestsCsv(list: RequestList): string {
  const rows = list.requests.map((r) =>
    [new Date(r.at_ms).toISOString(), r.host, r.method, r.status === 0 ? "no answer" : String(r.status), String(r.bytes), r.sha256 ?? ""]
      .map(csvCell)
      .join(","),
  );
  return ["time_utc,host,method,http_status,answer_bytes,answer_sha256", ...rows].join("\r\n") + "\r\n";
}

function requestsLine(name: string, what: string, list: RequestList): string[] {
  const hosts = [...new Set(list.requests.map((r) => r.host))].sort();
  const out = [
    `  ${name}`,
    `      Every request OpenChainTrail sent ${what}: ${formatInt(list.requests.length)} request${list.requests.length === 1 ? "" : "s"}${hosts.length > 0 ? ` to ${hosts.join(", ")}` : ""}.`,
    "      Each row: when the answer came (UTC, this computer's clock), the host, the method,",
    "      the HTTP status, and the size and SHA-256 of the answer as received.",
  ];
  if (list.not_listed)
    out.push(`      ${formatInt(list.not_listed)} further request${list.not_listed === 1 ? " was" : "s were"} sent after the list was full and ${list.not_listed === 1 ? "is" : "are"} not listed.`);
  return out;
}

/** A sentence as lines under a file's name, broken between words at the README's width. */
function wrapped(text: string): string[] {
  const lines: string[] = [];
  for (const word of text.split(" ")) {
    const last = lines.at(-1);
    if (last !== undefined && last.length + word.length < 92) lines[lines.length - 1] = `${last} ${word}`;
    else lines.push(`      ${word}`);
  }
  return lines;
}

/** The bundle's README: what each file is, what the checksums show and what they do not. */
export function bundleReadme(p: BundleParts): string {
  const iso = (d: Date) => d.toISOString().replace(/\.\d+Z$/, "Z");
  const lines = [
    "OpenChainTrail evidence bundle",
    "==========================",
    "",
    ...(p.demo ? [`DEMO, not a real trace. ${DEMO_TEXT.replace("This report was", "This bundle was")}`, ""] : []),
    ...(p.imported ? [...wrapped(p.imported).map((l) => l.trim()), ""] : []),
    `Trace:   ${p.subject}`,
    `Made:    ${iso(p.made)} (this computer's clock) with ${p.app}`,
    "",
    "What is in this bundle",
    "----------------------",
    "  report.pdf",
    "      The report on this trace, as \"Save report (PDF)\" makes it.",
    "  report.html",
    "      The same report as a web page, readable by a screen reader.",
    "  trace.json",
    "      The trace's result and its record: every lead with its basis, the settings, the",
    "      data source and the label data used.",
    ...(p.labelFile ? wrapped(p.labelFile) : []),
    "  leads.csv",
    "      The leads as a table.",
  ];
  if (p.facts !== null)
    lines.push("  facts.json", "      Every fact the trace read from its data source (transactions, address histories,", "      address checks): the record that \"Check secondary source\" checks against independent sources.", "      A name in it is a label: how sure it is stands beside it, where it comes from does not.");
  if (p.traceRequests) lines.push(...requestsLine("requests-trace.csv", "while the trace ran", p.traceRequests));
  if (p.check?.requests) lines.push(...requestsLine("requests-check.csv", `for the "Check secondary source" check of ${iso(new Date(p.check.at * 1000))}`, p.check.requests));
  if (p.answers) lines.push(...answersLines(p.answers));
  if (p.pictures && p.pictures.length > 0)
    lines.push(
      `  pictures/, ${PICTURES_CSV}`,
      `      The ${p.pictures.length} picture${p.pictures.length === 1 ? "" : "s"} the report prints, each file as it was taken or added, named by its`,
      "      id; the table says what each shows (the app's caption, or the words of the person who",
      "      supplied it), when it was taken, the words of the person making the report, the part a",
      "      crop shows, and its SHA-256, the same as the report prints under it.",
    );
  lines.push(`  ${SUMS_NAME}`, "      The SHA-256 of every file above.");
  if (p.timestamp)
    lines.push(
      `  ${OTS_NAME}, ${TIMESTAMP_NAME}`,
      `      You chose to timestamp the fingerprint. ${TIMESTAMP_NAME} says what the OpenTimestamps`,
      `      calendars answered; ${OTS_NAME}, when one answered, is the standard OpenTimestamps proof`,
      `      of ${SUMS_NAME}. Both are made from ${SUMS_NAME}, after it, so neither is listed in it.`,
    );
  const missing: string[] = [];
  if (p.facts === null)
    missing.push("facts.json: the facts this trace read are no longer held (a trace saved before OpenChainTrail kept them, or made in an earlier run of the app and not saved in a case).");
  if (!p.traceRequests) missing.push("requests-trace.csv: this trace was made before OpenChainTrail kept a list of its requests.");
  if (!p.check) missing.push("requests-check.csv: no \"Check secondary source\" check of this trace was run in this session before the bundle was made. trace.json then holds no check either.");
  else if (!p.check.requests) missing.push("requests-check.csv: the facts check included did not keep a list of its requests.");
  if (p.answers) missing.push(...answersMissing(p.answers));
  if (missing.length > 0) lines.push("", "Not in this bundle", "------------------", ...missing.map((m) => `  ${m}`));
  lines.push(
    "",
    "What the checksums show",
    "-----------------------",
    "  That a file is byte for byte the one this bundle was made with. The bundle's fingerprint",
    `  is the SHA-256 of the file ${SUMS_NAME}. OpenChainTrail showed it when the bundle was saved, put`,
    "  its first 16 characters in the bundle's file name and, for a trace saved in a case, wrote",
    "  it into the case's activity log. A fingerprint noted somewhere else at the time (an",
    "  e-mail, a case note, a printed page) is what lets someone later see that nothing in the",
    "  bundle was changed after that note was made.",
    "",
    `  To check: sha256sum -c ${SUMS_NAME}  (Linux, macOS: shasum -a 256 -c ${SUMS_NAME};`,
    "  Windows: certutil -hashfile <file> SHA256, compared with the line for that file).",
    "",
    "What they do not show",
    "---------------------",
    "  - That the trace is right. A checksum says a file was not changed; it says nothing about",
    "    what the file states. Leads are leads, not proof: anything inferred or taken from a",
    "    label is marked as such in the report.",
    ...(p.timestamp
      ? [
          "  - Who made the bundle. The times are this computer's clock. Nothing here is signed,",
          `    and anyone can make a new bundle with new checksums. ${OTS_NAME}, once its calendar's`,
          "    Bitcoin transaction is in a block, shows that SHA256SUMS existed no later than that",
          "    block: not who made it, and nothing about what the files state. Until then it is a",
          `    calendar's promise; ${TIMESTAMP_NAME} says how to complete and check it.`,
        ]
      : [
          "  - Who made the bundle, or when. The times are this computer's clock. Nothing here is",
          "    signed or time-stamped by a third party, and anyone can make a new bundle with new",
          "    checksums: the fingerprint proves something only against a note of it made elsewhere.",
        ]),
    ...(p.answers && p.answers.answers.length > 0
      ? [
          "  - What was asked. The request lists name the host and the answer's SHA-256, never the",
          "    address of a request (an API key can be part of one). The answers in answers/ are the",
          "    bytes as received, for the main route's transactions only; what the trace took from",
          "    every answer is in facts.json. An answer shows what a host sent, not that it is true:",
          "    \"Check secondary source\" checks the facts against other sources. An answer's SHA-256 can be",
          "    compared with the same answer obtained again from that host, where the host still",
          "    gives the same bytes.",
        ]
      : [
          "  - What was asked. The request lists name the host and the answer's SHA-256, never the",
          "    address of a request (an API key can be part of one). The answers themselves are not",
          "    kept as received; what the trace took from them is in facts.json. An answer's SHA-256",
          "    can be compared with the same answer obtained again from that host, where the host",
          "    still gives the same bytes.",
        ]),
    "  - Requests that were never sent. Data the app already held in its local cache was read",
    "    from there and is not in the list of requests.",
    "",
  );
  return lines.join("\r\n");
}

/** The bundle's files in order, the checksum file last, and the fingerprint: the SHA-256 of
 * that checksum file. The same parts give the same bytes. */
export function bundleFiles(p: BundleParts): { files: [string, Uint8Array][]; fingerprint: string } {
  const enc = new TextEncoder();
  const files: [string, Uint8Array][] = [
    ["README.txt", enc.encode(bundleReadme(p))],
    ["report.pdf", p.pdf],
    ["report.html", enc.encode(p.html)],
    ["trace.json", enc.encode(p.json)],
    // A byte-order mark so spreadsheet programs read the file as UTF-8, as the CSV export does.
    ["leads.csv", enc.encode("\uFEFF" + p.leads)],
  ];
  if (p.facts !== null) files.push(["facts.json", enc.encode(p.facts)]);
  if (p.traceRequests) files.push(["requests-trace.csv", enc.encode(requestsCsv(p.traceRequests))]);
  if (p.check?.requests) files.push(["requests-check.csv", enc.encode(requestsCsv(p.check.requests))]);
  if (p.answers && p.answers.answers.length > 0) {
    for (const a of p.answers.answers) files.push([answerFileName(a), a.bytes]);
    files.push([ANSWERS_CSV, enc.encode(answersCsv(p.answers.answers))]);
  }
  if (p.pictures && p.pictures.length > 0) {
    for (const x of p.pictures) files.push([pictureFileName(x.p), x.bytes]);
    files.push([PICTURES_CSV, enc.encode("\uFEFF" + picturesCsv(p.pictures))]);
  }
  // The format `sha256sum -c` reads: the hash, two spaces, the name; one line per file.
  const sums = enc.encode(files.map(([name, data]) => `${sha256Hex(data)}  ${name}\n`).join(""));
  files.push([SUMS_NAME, sums]);
  return { files, fingerprint: sha256Hex(sums) };
}

/** A fingerprint in groups of eight, as it is shown and read aloud to compare. */
export function groupedFingerprint(fp: string): string {
  return fp.match(/.{1,8}/g)?.join(" ") ?? fp;
}

/** The timestamp's files, made from the fingerprint after the checksums (ADR-0072): the `.ots`
 * proof when a calendar's answer reads as a timestamp of the digest sent, and always the words
 * of what happened. `nonce`: the random bytes hashed with the fingerprint before sending. */
export function timestampFiles(
  fingerprint: string,
  nonce: Uint8Array,
  calendars: CalendarAnswerView[] | null,
  asked: Date,
  failure: string | null = null,
): { files: [string, Uint8Array][]; answered: string[]; summary: string } {
  const iso = (d: Date) => d.toISOString().replace(/\.\d+Z$/, "Z");
  const fp = hexBytes(fingerprint);
  const sent = commitment(fp, nonce);
  const good: Uint8Array[] = [];
  const answered: string[] = [];
  const rows: string[] = [];
  for (const c of calendars ?? []) {
    const when = iso(new Date(c.at * 1000));
    if (!c.answer) {
      rows.push(`  ${c.calendar}: no answer (${c.error ?? "none given"}), ${when}`);
      continue;
    }
    try {
      const bytes = fromBase64(c.answer);
      const stamp = readCalendarAnswer(bytes, sent);
      const pending = attestations(stamp)
        .map((a) => (a.attestation.kind === "pending" ? `pending at ${a.attestation.uri}` : `in Bitcoin block ${a.attestation.height}`))
        .join("; ");
      good.push(bytes);
      answered.push(c.calendar);
      rows.push(`  ${c.calendar}: answered ${when}, ${pending}`);
    } catch (e) {
      rows.push(`  ${c.calendar}: an answer that is not a timestamp of the digest sent (${e instanceof Error ? e.message : String(e)}): not used`);
    }
  }
  const files: [string, Uint8Array][] = [];
  if (good.length > 0) files.push([OTS_NAME, otsFile(fp, nonce, good)]);
  const lines = [
    "Timestamp of this bundle's fingerprint (OpenTimestamps)",
    "=======================================================",
    "",
    `Fingerprint: ${fingerprint}`,
    `             (the SHA-256 of ${SUMS_NAME})`,
    `Asked:       ${iso(asked)} (this computer's clock)`,
    `Sent:        ${bytesHex(sent)}`,
    "             the SHA-256 of the fingerprint followed by 16 random bytes, so the calendars",
    `             never saw the fingerprint; the random bytes are in ${OTS_NAME}.`,
    "",
    "Calendars",
    "---------",
    ...(rows.length > 0 ? rows : [`  none asked: ${failure ?? "the request did not go out"}`]),
    "",
  ];
  if (good.length > 0)
    lines.push(
      "What to do with it",
      "------------------",
      `  ${OTS_NAME} is a standard OpenTimestamps proof of ${SUMS_NAME}. A calendar's answer is`,
      "  pending at first: the calendar promises to put the digest into a Bitcoin transaction,",
      "  which it does within hours. After that, with the OpenTimestamps client",
      "  (https://opentimestamps.org), in this folder:",
      `    ots upgrade ${OTS_NAME}   asks the calendar named above for the rest of the proof`,
      `    ots verify ${OTS_NAME}    checks it against the Bitcoin block (needs a Bitcoin node,`,
      "                                or use the website's verifier)",
      `  Once verified, it shows that ${SUMS_NAME}, and so every file it lists with its SHA-256,`,
      "  existed no later than that block's time. It does not show who made the bundle, or",
      "  anything about what the files state: leads are leads, not proof.",
      "",
    );
  else
    lines.push(
      "No timestamp",
      "------------",
      "  No calendar's answer could be used, so this bundle holds no proof of time. The",
      "  fingerprint still shows, against a note of it made elsewhere, that the files were not",
      "  changed after that note.",
      "",
    );
  files.push([TIMESTAMP_NAME, new TextEncoder().encode(lines.join("\r\n"))]);
  const summary =
    good.length > 0
      ? `Timestamp asked of ${answered.length} calendar${answered.length === 1 ? "" : "s"}: pending, completed later with "ots upgrade ${OTS_NAME}".`
      : "Timestamp: no calendar's answer could be used; the bundle holds no proof of time.";
  return { files, answered, summary };
}
