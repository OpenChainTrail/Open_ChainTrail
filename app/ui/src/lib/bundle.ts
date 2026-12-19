// The evidence bundle (ADR-0060): one ZIP holding a trace's report, its result, the facts it
// read, the log of every request sent for it, and a checksum of each file. This module says
// what is in it, as pure functions; `bundleExport.ts` gathers the parts and saves it.
//
// What the checksums show is stated in the bundle's own README, and nowhere more than this:
// that the files are the ones the bundle was made with. Never that the trace is right.

import type { RequestList } from "../api/types";
import { csvCell, formatInt } from "./format";
import { sha256Hex } from "./sha256";

/** The file whose SHA-256 is the bundle's fingerprint. */
export const SUMS_NAME = "SHA256SUMS";

/** The parts of a bundle; a part that is not held is `null` and the README says why. */
export interface BundleParts {
  /** "ChainTrail 0.5.0", as the trace's record or the app states it. */
  app: string;
  /** What was traced, in one line. */
  subject: string;
  made: Date;
  /** `report.pdf`: the report as "Save report (PDF)" makes it. */
  pdf: Uint8Array;
  /** `trace.json`: the result as "Save report (JSON)" writes it. */
  json: string;
  /** `leads.csv`: the leads as "Save leads (CSV)" writes them. */
  leads: string;
  /** `facts.json`: every fact the trace read (the evidence file's text). */
  facts: string | null;
  /** The requests the trace sent. */
  traceRequests: RequestList | null;
  /** The requests of the facts check included, and when it ran (Unix seconds). */
  check: { at: number; requests: RequestList | null } | null;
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
    `      Every request ChainTrail sent ${what}: ${formatInt(list.requests.length)} request${list.requests.length === 1 ? "" : "s"}${hosts.length > 0 ? ` to ${hosts.join(", ")}` : ""}.`,
    "      Each row: when the answer came (UTC, this computer's clock), the host, the method,",
    "      the HTTP status, and the size and SHA-256 of the answer as received.",
  ];
  if (list.not_listed)
    out.push(`      ${formatInt(list.not_listed)} further request${list.not_listed === 1 ? " was" : "s were"} sent after the list was full and ${list.not_listed === 1 ? "is" : "are"} not listed.`);
  return out;
}

/** The bundle's README: what each file is, what the checksums show and what they do not. */
export function bundleReadme(p: BundleParts): string {
  const iso = (d: Date) => d.toISOString().replace(/\.\d+Z$/, "Z");
  const lines = [
    "ChainTrail evidence bundle",
    "==========================",
    "",
    `Trace:   ${p.subject}`,
    `Made:    ${iso(p.made)} (this computer's clock) with ${p.app}`,
    "",
    "What is in this bundle",
    "----------------------",
    "  report.pdf",
    "      The report on this trace, as \"Save report (PDF)\" makes it.",
    "  trace.json",
    "      The trace's result and its record: every lead with its basis, the settings, the",
    "      data source and the label data used.",
    "  leads.csv",
    "      The leads as a table.",
  ];
  if (p.facts !== null)
    lines.push("  facts.json", "      Every fact the trace read from its data source (transactions, address histories,", "      address checks): the record that \"Verify facts\" checks against independent sources.");
  if (p.traceRequests) lines.push(...requestsLine("requests-trace.csv", "while the trace ran", p.traceRequests));
  if (p.check?.requests) lines.push(...requestsLine("requests-check.csv", `for the "Verify facts" check of ${iso(new Date(p.check.at * 1000))}`, p.check.requests));
  lines.push(`  ${SUMS_NAME}`, "      The SHA-256 of every file above.");
  const missing: string[] = [];
  if (p.facts === null)
    missing.push("facts.json: the facts this trace read are no longer held (a trace saved before ChainTrail kept them, or made in an earlier run of the app and not saved in a case).");
  if (!p.traceRequests) missing.push("requests-trace.csv: this trace was made before ChainTrail kept a list of its requests.");
  if (!p.check) missing.push("requests-check.csv: no \"Verify facts\" check of this trace was run in this session before the bundle was made. trace.json then holds no check either.");
  else if (!p.check.requests) missing.push("requests-check.csv: the facts check included did not keep a list of its requests.");
  if (missing.length > 0) lines.push("", "Not in this bundle", "------------------", ...missing.map((m) => `  ${m}`));
  lines.push(
    "",
    "What the checksums show",
    "-----------------------",
    "  That a file is byte for byte the one this bundle was made with. The bundle's fingerprint",
    `  is the SHA-256 of the file ${SUMS_NAME}. ChainTrail showed it when the bundle was saved, put`,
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
    "  - Who made the bundle, or when. The times are this computer's clock. Nothing here is",
    "    signed or time-stamped by a third party, and anyone can make a new bundle with new",
    "    checksums: the fingerprint proves something only against a note of it made elsewhere.",
    "  - What was asked. The request lists name the host and the answer's SHA-256, never the",
    "    address of a request (an API key can be part of one). The answers themselves are not",
    "    kept as received; what the trace took from them is in facts.json. An answer's SHA-256",
    "    can be compared with the same answer obtained again from that host, where the host",
    "    still gives the same bytes.",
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
    ["trace.json", enc.encode(p.json)],
    // A byte-order mark so spreadsheet programs read the file as UTF-8, as the CSV export does.
    ["leads.csv", enc.encode("\uFEFF" + p.leads)],
  ];
  if (p.facts !== null) files.push(["facts.json", enc.encode(p.facts)]);
  if (p.traceRequests) files.push(["requests-trace.csv", enc.encode(requestsCsv(p.traceRequests))]);
  if (p.check?.requests) files.push(["requests-check.csv", enc.encode(requestsCsv(p.check.requests))]);
  // The format `sha256sum -c` reads: the hash, two spaces, the name; one line per file.
  const sums = enc.encode(files.map(([name, data]) => `${sha256Hex(data)}  ${name}\n`).join(""));
  files.push([SUMS_NAME, sums]);
  return { files, fingerprint: sha256Hex(sums) };
}

/** A fingerprint in groups of eight, as it is shown and read aloud to compare. */
export function groupedFingerprint(fp: string): string {
  return fp.match(/.{1,8}/g)?.join(" ") ?? fp;
}
