import { describe, expect, it } from "vitest";
import type { RequestList } from "../api/types";
import { sha256Hex } from "./sha256";
import { type BundleParts, SUMS_NAME, bundleFiles, bundleReadme, groupedFingerprint, requestsCsv } from "./bundle";

const dec = new TextDecoder();
const list: RequestList = {
  requests: [
    { at_ms: Date.UTC(2026, 11, 18, 20, 0, 0, 123), host: "mempool.space", method: "GET", status: 200, bytes: 3, sha256: "ab".repeat(32) },
    { at_ms: Date.UTC(2026, 11, 18, 20, 0, 1), host: "blockstream.info", method: "POST", status: 429, bytes: 0, sha256: null },
    { at_ms: Date.UTC(2026, 11, 18, 20, 0, 2), host: "mempool.space", method: "GET", status: 0, bytes: 0, sha256: null },
  ],
};
const parts = (over: Partial<BundleParts> = {}): BundleParts => ({
  app: "ChainTrail 0.5.0",
  subject: "forward from abc:0",
  made: new Date(Date.UTC(2026, 11, 18, 21, 0, 0)),
  pdf: new Uint8Array([37, 80, 68, 70]),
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
    expect(files.map(([n]) => n)).toEqual(["README.txt", "report.pdf", "trace.json", "leads.csv", "facts.json", "requests-trace.csv", "requests-check.csv", SUMS_NAME]);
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
    expect(bundleFiles(p).files.map(([n]) => n)).toEqual(["README.txt", "report.pdf", "trace.json", "leads.csv", SUMS_NAME]);
    const text = bundleReadme(p);
    expect(text).toContain("Not in this bundle");
    expect(text).toContain("facts.json: the facts this trace read are no longer held");
    expect(text).toContain("requests-trace.csv: this trace was made before");
    expect(text).toContain('requests-check.csv: no "Verify facts" check');
    expect(text).not.toContain("      Every fact the trace read");
  });
});
