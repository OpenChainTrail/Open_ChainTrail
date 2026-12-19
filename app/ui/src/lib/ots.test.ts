import { describe, expect, it } from "vitest";
import recorded from "../../fixtures/ots_calendar_answers.json";
import {
  OTS_MAGIC,
  applyOp,
  attestations,
  bytesHex,
  commitment,
  hexBytes,
  mergeStamps,
  otsFile,
  readCalendarAnswer,
  readOtsFile,
  serializeStamp,
} from "./ots";
import { sha256Hex } from "./sha256";

const fromBase64 = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const digest = hexBytes(recorded.digest);
const answers = Object.values(recorded.answers).map(fromBase64);

describe("OpenTimestamps calendar answers (ADR-0072)", () => {
  it("reads both recorded answers whole, each ending in its calendar's pending attestation", () => {
    const uris = answers.map((a) => {
      const s = readCalendarAnswer(a, digest);
      // Written back byte for byte: the grammar read is the one the calendar wrote.
      expect(bytesHex(serializeStamp(s))).toBe(bytesHex(a));
      const leaves = attestations(s);
      expect(leaves.length).toBe(1);
      return leaves[0]!.attestation;
    });
    expect(uris).toEqual([
      { kind: "pending", uri: "https://alice.btc.calendar.opentimestamps.org" },
      { kind: "pending", uri: "https://bob.btc.calendar.opentimestamps.org" },
    ]);
  });

  it("refuses an answer that is cut short, has bytes left over, or holds what it does not check", () => {
    const a = answers[0]!;
    expect(() => readCalendarAnswer(a.slice(0, a.length - 5), digest)).toThrow(/ends too soon/);
    expect(() => readCalendarAnswer(new Uint8Array([...a, 0x00]), digest)).toThrow(/bytes after/);
    // Keccak-256 (0x67) is a valid operation in the format, but not one this app computes.
    expect(() => readCalendarAnswer(new Uint8Array([0x67, ...a]), digest)).toThrow(/does not check/);
    expect(() => readCalendarAnswer(new Uint8Array([0x00, 1, 2, 3, 4, 5, 6, 7, 8, 0]), digest)).toThrow(/does not know/);
    expect(() => readCalendarAnswer(new Uint8Array(), digest)).toThrow(/ends too soon/);
  });

  it("joins two calendars' answers as two branches of one timestamp", () => {
    const [a, b] = answers.map((x) => readCalendarAnswer(x, digest));
    const both = mergeStamps(a!, b!);
    expect(both.ops.length).toBe(2);
    expect(attestations(both).map((x) => (x.attestation.kind === "pending" ? x.attestation.uri : ""))).toEqual([
      "https://alice.btc.calendar.opentimestamps.org",
      "https://bob.btc.calendar.opentimestamps.org",
    ]);
    // A fork: the first branch after 0xff, the second as it is.
    expect(bytesHex(serializeStamp(both))).toBe(`ff${bytesHex(answers[0]!)}${bytesHex(answers[1]!)}`);
    // The same answer twice is one branch.
    expect(serializeStamp(mergeStamps(a!, a!))).toEqual(answers[0]);
  });
});

describe("the .ots file of a fingerprint (ADR-0072)", () => {
  const fingerprint = hexBytes(sha256Hex(new TextEncoder().encode("abc\n")));
  const nonce = hexBytes("00112233445566778899aabbccddeeff");

  it("is the header, version 1, SHA-256, the digest, then nonce, hash and the calendars' paths", () => {
    const file = otsFile(fingerprint, nonce, answers);
    expect(bytesHex(file.slice(0, 31))).toBe("004f70656e54696d657374616d7073000050726f6f6600bf89e2e884e89294");
    expect(bytesHex(file.slice(31, 33))).toBe("0108");
    expect(bytesHex(file.slice(33, 65))).toBe(bytesHex(fingerprint));
    // Append the 16 random bytes (0xf0, length 16), then SHA-256 (0x08): what was sent.
    expect(bytesHex(file.slice(65, 83))).toBe(`f010${bytesHex(nonce)}`);
    expect(file[83]).toBe(0x08);
    expect(bytesHex(file.slice(84))).toBe(`ff${bytesHex(answers[0]!)}${bytesHex(answers[1]!)}`);
    expect(file.slice(0, OTS_MAGIC.length)).toEqual(OTS_MAGIC);
  });

  it("reads back to the fingerprint, and its path reaches the message sent", () => {
    const file = otsFile(fingerprint, nonce, answers.slice(0, 1));
    const { digest: d, stamp } = readOtsFile(file);
    expect(d).toEqual(fingerprint);
    const append = stamp.ops[0]!;
    const hashed = append.next.ops[0]!;
    expect(applyOp(hashed.op, applyOp(append.op, fingerprint))).toEqual(commitment(fingerprint, nonce));
    expect(hashed.next.msg).toEqual(commitment(fingerprint, nonce));
    expect(attestations(stamp).length).toBe(1);
  });

  it("is refused without an answer, a whole digest or enough random bytes", () => {
    expect(() => otsFile(fingerprint, nonce, [])).toThrow(/no calendar/);
    expect(() => otsFile(fingerprint.slice(1), nonce, answers)).toThrow(/32 bytes/);
    expect(() => otsFile(fingerprint, nonce.slice(4), answers)).toThrow(/16 bytes/);
    expect(() => readOtsFile(new Uint8Array(40))).toThrow(/not an OpenTimestamps proof/);
  });
});
