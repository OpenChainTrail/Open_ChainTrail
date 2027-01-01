import { describe, expect, it } from "vitest";
import recorded from "../../fixtures/ots_calendar_answers.json";
import type { RequestList, TraceAnswersView } from "../api/types";
import { sha256, sha256Hex } from "./sha256";
import { bytesHex, commitment, hexBytes, readOtsFile } from "./ots";
import {
  ANSWERS_CSV,
  type BundleParts,
  OTS_NAME,
  SUMS_NAME,
  TIMESTAMP_NAME,
  bundleAnswers,
  bundleFiles,
  bundleReadme,
  groupedFingerprint,
  requestsCsv,
  timestampFiles,
} from "./bundle";

const dec = new TextDecoder();
const list: RequestList = {
  requests: [
    { at_ms: Date.UTC(2026, 11, 18, 20, 0, 0, 123), host: "mempool.space", method: "GET", status: 200, bytes: 3, sha256: "ab".repeat(32) },
    { at_ms: Date.UTC(2026, 11, 18, 20, 0, 1), host: "blockstream.info", method: "POST", status: 429, bytes: 0, sha256: null },
    { at_ms: Date.UTC(2026, 11, 18, 20, 0, 2), host: "mempool.space", method: "GET", status: 0, bytes: 0, sha256: null },
  ],
};
const parts = (over: Partial<BundleParts> = {}): BundleParts => ({
  app: "OpenChainTrail 0.1.0",
  subject: "forward from abc:0",
  made: new Date(Date.UTC(2026, 11, 18, 21, 0, 0)),
  pdf: new Uint8Array([37, 80, 68, 70]),
  html: "<!doctype html><title>report</title>",
  json: '{"a":1}',
  leads: "lead,kind\r\n1,endpoint\r\n",
  facts: '{"format":"chaintrail-evidence"}',
  traceRequests: list,
  check: { at: 1_797_000_000, requests: { requests: [], not_listed: 2 } },
  ...over,
});

describe("the evidence bundle", () => {
  it("lists requests by time, host and the answer's hash, never an address", () => {
    expect(requestsCsv(list).split("\r\n")).toEqual([
      "time_utc,host,method,http_status,answer_bytes,answer_sha256",
      `2026-12-18T20:00:00.123Z,mempool.space,GET,200,3,${"ab".repeat(32)}`,
      "2026-12-18T20:00:01.000Z,blockstream.info,POST,429,0,",
      "2026-12-18T20:00:02.000Z,mempool.space,GET,no answer,0,",
      "",
    ]);
  });

  it("gives every file a checksum sha256sum can check, and a fingerprint over them", () => {
    const { files, fingerprint } = bundleFiles(parts());
    expect(files.map(([n]) => n)).toEqual(["README.txt", "report.pdf", "report.html", "trace.json", "leads.csv", "facts.json", "requests-trace.csv", "requests-check.csv", SUMS_NAME]);
    const sums = files.at(-1)?.[1] ?? new Uint8Array();
    const lines = dec.decode(sums).trimEnd().split("\n");
    expect(lines).toHaveLength(files.length - 1);
    for (const [k, line] of lines.entries()) {
      const [name, data] = files[k] ?? ["", new Uint8Array()];
      expect(line).toBe(`${sha256Hex(data)}  ${name}`);
    }
    expect(fingerprint).toBe(sha256Hex(sums));
    // The same parts give the same bundle; a changed file gives another fingerprint.
    expect(bundleFiles(parts()).fingerprint).toBe(fingerprint);
    expect(bundleFiles(parts({ json: '{"a":2}' })).fingerprint).not.toBe(fingerprint);
    expect(groupedFingerprint(fingerprint).split(" ")).toHaveLength(8);
  });

  it("holds the report as a web page too, listed in the readme", () => {
    const { files } = bundleFiles(parts());
    const html = files.find(([n]) => n === "report.html")?.[1];
    expect(dec.decode(html)).toBe("<!doctype html><title>report</title>");
    expect(bundleReadme(parts())).toContain("The same report as a web page, readable by a screen reader.");
  });

  it("says what the checksums show and what they do not", () => {
    const text = bundleReadme(parts());
    expect(text).toContain("That the trace is right. A checksum says a file was not changed");
    expect(text).toContain("Leads are leads, not proof");
    expect(text).toContain("Nothing here is");
    expect(text).toContain("3 requests to blockstream.info, mempool.space");
    expect(text).toContain("2 further requests were sent after the list was full and are not listed");
    expect(text).not.toContain("Not in this bundle");
  });

  it("names what it could not include, and leaves those files out", () => {
    const p = parts({ facts: null, traceRequests: null, check: null });
    expect(bundleFiles(p).files.map(([n]) => n)).toEqual(["README.txt", "report.pdf", "report.html", "trace.json", "leads.csv", SUMS_NAME]);
    const text = bundleReadme(p);
    expect(text).toContain("Not in this bundle");
    expect(text).toContain("facts.json: the facts this trace read are no longer held");
    expect(text).toContain("requests-trace.csv: this trace was made before");
    expect(text).toContain('requests-check.csv: no "Check secondary source" check');
    expect(text).not.toContain("      Every fact the trace read");
  });
});

const enc = new TextEncoder();
const b64 = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes));

describe("the answers as received (ADR-0072)", () => {
  const tx = "ab".repeat(32);
  const body = enc.encode(`{"txid":"${tx}","vout":[]}`);
  const other = enc.encode("0100000001");
  const requests: RequestList = {
    requests: [
      { at_ms: 1, host: "mempool.space", method: "GET", status: 200, bytes: body.length, sha256: sha256Hex(body) },
      { at_ms: 2, host: "mempool.space", method: "GET", status: 200, bytes: other.length, sha256: sha256Hex(other) },
    ],
  };
  const view = (over: Partial<TraceAnswersView> = {}): TraceAnswersView => ({
    held: true,
    answers: [
      { sha256: sha256Hex(body), host: "mempool.space", base64: b64(body), names: [tx] },
      { sha256: sha256Hex(other), host: "mempool.space", base64: b64(other), names: [tx] },
      // Its bytes do not hash to its name, nor to a request of the list: left out.
      { sha256: sha256Hex(other), host: "x", base64: b64(enc.encode("changed")), names: [tx] },
    ],
    not_kept: 1,
    withheld: 2,
    ...over,
  });

  it("are files named by the SHA-256 their requests list, each in SHA256SUMS", () => {
    const answers = bundleAnswers(view(), [tx], requests);
    expect(answers.unmatched).toBe(1);
    const { files } = bundleFiles(parts({ traceRequests: requests, answers }));
    const names = files.map(([n]) => n);
    expect(names).toContain(`answers/${sha256Hex(body)}.json`);
    expect(names).toContain(`answers/${sha256Hex(other)}.txt`);
    expect(names.indexOf(ANSWERS_CSV)).toBe(names.length - 2);
    for (const [name, data] of files.filter(([n]) => n.startsWith("answers/"))) expect(name).toContain(sha256Hex(data));
    const sums = new TextDecoder().decode(files.at(-1)?.[1]).trimEnd().split("\n");
    expect(sums).toHaveLength(files.length - 1);
    expect(sums).toContain(`${sha256Hex(body)}  answers/${sha256Hex(body)}.json`);
    const csv = new TextDecoder().decode(files.find(([n]) => n === ANSWERS_CSV)?.[1]);
    expect(csv.split("\r\n")[1]).toBe(`${sha256Hex(body)},mempool.space,answers/${sha256Hex(body)}.json,${body.length},${tx}`);
    const text = bundleReadme(parts({ traceRequests: requests, answers }));
    expect(text).toContain("The answers as received for the main route's 1 transaction: 2 files from mempool.space.");
    expect(text).toContain("1 answer this trace read was too large");
    expect(text).toContain("2 answers were left out because they held an API key");
    expect(text).toContain("1 answer was left out because its bytes did not hash");
    expect(text).toContain("An answer shows what a");
    expect(text).not.toContain("The answers themselves are not");
  });

  it("say why there are none: not held any more, or none read over the network", () => {
    const gone = bundleAnswers(view({ held: false, answers: [], not_kept: 0, withheld: 0 }), [tx], requests);
    const text = bundleReadme(parts({ answers: gone }));
    expect(text).toContain("answers/: you chose to include the answers as received, but they are no longer held");
    expect(bundleFiles(parts({ answers: gone })).files.map(([n]) => n)).not.toContain(ANSWERS_CSV);
    const none = bundleAnswers(view({ answers: [], not_kept: 0, withheld: 0 }), [tx], requests);
    expect(bundleReadme(parts({ answers: none }))).toContain("no answer naming the main route's transactions was read over the network");
    // Not chosen: the README is as before.
    expect(bundleReadme(parts())).toContain("The answers themselves are not");
  });
});

describe("the timestamp of the fingerprint (ADR-0072)", () => {
  const fingerprint = sha256Hex(enc.encode("sums\n"));
  const nonce = hexBytes("00112233445566778899aabbccddeeff");
  const asked = new Date(Date.UTC(2026, 11, 19, 17, 16, 0));
  // The recorded answers are timestamps of another digest: they read the same way, which is
  // all a pending answer allows to check before the calendar's Bitcoin transaction.
  const calendars = Object.entries(recorded.answers).map(([calendar, answer]) => ({ calendar, answer, at: 1_797_700_000 }));

  it("is a standard .ots proof of SHA256SUMS and words of what the calendars answered", () => {
    const { files, answered, summary } = timestampFiles(fingerprint, nonce, [...calendars, { calendar: "https://c.example", error: "timed out", at: 1_797_700_001 }], asked);
    expect(files.map(([n]) => n)).toEqual([OTS_NAME, TIMESTAMP_NAME]);
    expect(answered).toEqual(Object.keys(recorded.answers));
    const proof = readOtsFile(files[0]![1]);
    expect(bytesHex(proof.digest)).toBe(fingerprint);
    const text = new TextDecoder().decode(files[1]![1]);
    expect(text).toContain(`Sent:        ${bytesHex(commitment(hexBytes(fingerprint), nonce))}`);
    expect(bytesHex(sha256(new Uint8Array([...hexBytes(fingerprint), ...nonce])))).toBe(bytesHex(commitment(hexBytes(fingerprint), nonce)));
    expect(text).toContain("pending at https://alice.btc.calendar.opentimestamps.org");
    expect(text).toContain("https://c.example: no answer (timed out)");
    expect(text).toContain(`ots upgrade ${OTS_NAME}`);
    expect(text).not.toContain("No timestamp");
    expect(summary).toContain("2 calendars");
  });

  it("holds no proof when no answer can be used, and says so", () => {
    const { files, summary } = timestampFiles(fingerprint, nonce, [{ calendar: "https://a.pool.opentimestamps.org", answer: b64(new Uint8Array([0x67, 1])), at: 1 }], asked);
    expect(files.map(([n]) => n)).toEqual([TIMESTAMP_NAME]);
    const text = new TextDecoder().decode(files[0]![1]);
    expect(text).toContain("not a timestamp of the digest sent");
    expect(text).toContain("No timestamp");
    expect(summary).toContain("no calendar's answer could be used");
    const failed = timestampFiles(fingerprint, nonce, null, asked, "no network");
    expect(new TextDecoder().decode(failed.files[0]![1])).toContain("none asked: no network");
  });

  it("is named in the README, outside the checksums", () => {
    const text = bundleReadme(parts({ timestamp: true }));
    expect(text).toContain(`${OTS_NAME}, ${TIMESTAMP_NAME}`);
    expect(text).toContain("so neither is listed in it");
    expect(text).toContain("Nothing here is signed");
    expect(text).not.toContain("time-stamped by a third party");
    expect(bundleFiles(parts({ timestamp: true })).files.map(([n]) => n)).not.toContain(OTS_NAME);
  });
});
