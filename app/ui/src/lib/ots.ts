// OpenTimestamps proofs (ADR-0072): the fingerprint of an evidence bundle anchored outside this
// computer. Written from the format's description (python-opentimestamps' `core/serialize.py`,
// `core/timestamp.py`, `core/op.py`, `core/notary.py`), not from its code, and tested on two
// calendars' recorded answers.
//
// A `.ots` file ("detached timestamp") is: the magic header, the major version (1), the hash
// operation that made the file's digest (SHA-256, 0x08), that digest, then the timestamp: a tree
// whose edges are operations on a message (append, prepend, SHA-256) and whose leaves are
// attestations. A calendar's answer to `POST /digest` is the timestamp of the digest it was sent,
// ending in a "pending" attestation that names the calendar; hours later the calendar can give
// the path on to a Bitcoin block (`ots upgrade`), which anyone can then check against the chain.
//
// What is sent: never the fingerprint itself. It is first joined with 16 random bytes and hashed
// (as the reference client does), so a calendar sees a number that tells it nothing and cannot be
// tied to the bundle without the file.

import { sha256 } from "./sha256";

/** "\x00OpenTimestamps\x00\x00Proof\x00" and 8 bytes that make the header unlikely by chance. */
export const OTS_MAGIC = new Uint8Array([
  0x00, 0x4f, 0x70, 0x65, 0x6e, 0x54, 0x69, 0x6d, 0x65, 0x73, 0x74, 0x61, 0x6d, 0x70, 0x73, 0x00, 0x00, 0x50, 0x72, 0x6f, 0x6f, 0x66, 0x00,
  0xbf, 0x89, 0xe2, 0xe8, 0x84, 0xe8, 0x92, 0x94,
]);
export const OTS_VERSION = 1;

/** Operation tags. Only these three occur in what this app writes or accepts. */
const OP_SHA256 = 0x08;
const OP_APPEND = 0xf0;
const OP_PREPEND = 0xf1;
/** Before each branch but the last of a fork. */
const FORK = 0xff;
/** Before an attestation. */
const ATTESTATION = 0x00;

const PENDING_TAG = [0x83, 0xdf, 0xe3, 0x0d, 0x2e, 0xf9, 0x0c, 0x8e];
const BITCOIN_TAG = [0x05, 0x88, 0x96, 0x0d, 0x73, 0xd7, 0x19, 0x01];

/** Limits of the format (the reference client's): a message, an operation's argument, the depth. */
const MAX_MSG = 4096;
const MAX_DEPTH = 256;
/** A pending attestation's address: at most this long, of these characters (the client's rule). */
const MAX_URI = 1000;
const URI_CHARS = /^[A-Za-z0-9._/:-]+$/;

export type Attestation = { kind: "pending"; uri: string } | { kind: "bitcoin"; height: number };

export interface Op {
  tag: typeof OP_SHA256 | typeof OP_APPEND | typeof OP_PREPEND;
  /** Append and prepend: the bytes joined to the message. */
  arg: Uint8Array | null;
}

/** A timestamp on one message: what attests it here, and the operations that lead on. */
export interface Stamp {
  msg: Uint8Array;
  attestations: Attestation[];
  ops: { op: Op; next: Stamp }[];
}

function concat(...parts: (Uint8Array | number[])[]): Uint8Array {
  const n = parts.reduce((s, p) => s + p.length, 0);
  const out = new Uint8Array(n);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

function equal(a: ArrayLike<number>, b: ArrayLike<number>): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

export function hexBytes(hex: string): Uint8Array {
  if (!/^(?:[0-9a-f]{2})*$/i.test(hex)) throw new Error("not hex");
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.slice(2 * i, 2 * i + 2), 16);
  return out;
}

export function bytesHex(b: Uint8Array): string {
  return [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
}

function varuint(n: number): number[] {
  const out: number[] = [];
  do {
    let b = n & 0x7f;
    n = Math.floor(n / 128);
    if (n > 0) b |= 0x80;
    out.push(b);
  } while (n > 0);
  return out;
}

function varbytes(b: Uint8Array): Uint8Array {
  return concat(varuint(b.length), b);
}

/** An operation applied to a message. */
export function applyOp(op: Op, msg: Uint8Array): Uint8Array {
  switch (op.tag) {
    case OP_SHA256:
      return sha256(msg);
    case OP_APPEND:
      return concat(msg, op.arg!);
    case OP_PREPEND:
      return concat(op.arg!, msg);
  }
}

function opBytes(op: Op): Uint8Array {
  return op.arg ? concat([op.tag], varbytes(op.arg)) : new Uint8Array([op.tag]);
}

function attestationBytes(a: Attestation): Uint8Array {
  const payload = a.kind === "pending" ? varbytes(new TextEncoder().encode(a.uri)) : new Uint8Array(varuint(a.height));
  return concat([ATTESTATION], a.kind === "pending" ? PENDING_TAG : BITCOIN_TAG, varbytes(payload));
}

/** A timestamp's bytes: each branch but the last after a fork mark, attestations first. */
export function serializeStamp(s: Stamp): Uint8Array {
  const branches = [...s.attestations.map(attestationBytes), ...s.ops.map((o) => concat(opBytes(o.op), serializeStamp(o.next)))];
  if (branches.length === 0) throw new Error("an empty timestamp cannot be written");
  return concat(...branches.map((b, i) => (i < branches.length - 1 ? concat([FORK], b) : b)));
}

/** Reads bytes in order; every read is checked against the end. */
class Reader {
  at = 0;
  constructor(private readonly b: Uint8Array) {}
  byte(): number {
    if (this.at >= this.b.length) throw new Error("the proof ends too soon");
    return this.b[this.at++]!;
  }
  bytes(n: number): Uint8Array {
    if (this.at + n > this.b.length) throw new Error("the proof ends too soon");
    const out = this.b.slice(this.at, this.at + n);
    this.at += n;
    return out;
  }
  varuint(): number {
    let n = 0;
    let shift = 1;
    for (let i = 0; ; i++) {
      const b = this.byte();
      n += (b & 0x7f) * shift;
      if (!(b & 0x80)) return n;
      shift *= 128;
      if (i >= 6) throw new Error("a number in the proof is too long");
    }
  }
  varbytes(max: number): Uint8Array {
    const n = this.varuint();
    if (n > max) throw new Error("a part of the proof is too long");
    return this.bytes(n);
  }
  get done(): boolean {
    return this.at === this.b.length;
  }
}

function readAttestation(r: Reader): Attestation {
  const tag = r.bytes(8);
  const payload = r.varbytes(8192);
  const p = new Reader(payload);
  if (equal(tag, PENDING_TAG)) {
    const uri = new TextDecoder().decode(p.varbytes(MAX_URI));
    if (!p.done || !URI_CHARS.test(uri) || !uri.startsWith("https://")) throw new Error("a calendar's address in the proof is not one");
    return { kind: "pending", uri };
  }
  if (equal(tag, BITCOIN_TAG)) {
    const height = p.varuint();
    if (!p.done) throw new Error("a Bitcoin attestation in the proof has extra bytes");
    return { kind: "bitcoin", height };
  }
  throw new Error("the proof holds an attestation this app does not know");
}

function readOp(r: Reader, tag: number): Op {
  if (tag === OP_SHA256) return { tag, arg: null };
  if (tag === OP_APPEND || tag === OP_PREPEND) {
    const arg = r.varbytes(MAX_MSG);
    if (arg.length === 0) throw new Error("an operation in the proof joins nothing");
    return { tag, arg };
  }
  throw new Error("the proof holds an operation this app does not check");
}

function readStamp(r: Reader, msg: Uint8Array, depth: number): Stamp {
  if (depth > MAX_DEPTH) throw new Error("the proof is nested too deeply");
  const s: Stamp = { msg, attestations: [], ops: [] };
  const branch = (tag: number) => {
    if (tag === ATTESTATION) s.attestations.push(readAttestation(r));
    else {
      const op = readOp(r, tag);
      const next = applyOp(op, msg);
      if (next.length > MAX_MSG) throw new Error("a message in the proof is too long");
      s.ops.push({ op, next: readStamp(r, next, depth + 1) });
    }
  };
  let tag = r.byte();
  while (tag === FORK) {
    branch(r.byte());
    tag = r.byte();
  }
  branch(tag);
  return s;
}

/** A calendar's answer to `POST /digest`, read as the timestamp of `digest`: refused unless it is
 * whole (no bytes left over), uses only append, prepend and SHA-256, and ends in attestations. */
export function readCalendarAnswer(answer: Uint8Array, digest: Uint8Array): Stamp {
  const r = new Reader(answer);
  const s = readStamp(r, digest, 0);
  if (!r.done) throw new Error("the calendar's answer has bytes after its proof");
  return s;
}

/** Two timestamps of one message as one: the same first operation is followed once. */
export function mergeStamps(a: Stamp, b: Stamp): Stamp {
  if (!equal(a.msg, b.msg)) throw new Error("timestamps of different messages cannot be joined");
  const ops = [...a.ops];
  for (const o of b.ops) {
    const i = ops.findIndex((x) => x.op.tag === o.op.tag && equal(x.op.arg ?? [], o.op.arg ?? []));
    if (i >= 0) ops[i] = { op: o.op, next: mergeStamps(ops[i]!.next, o.next) };
    else ops.push(o);
  }
  const attestations = [...a.attestations];
  for (const x of b.attestations) if (!attestations.some((y) => JSON.stringify(y) === JSON.stringify(x))) attestations.push(x);
  return { msg: a.msg, attestations, ops };
}

/** Every attestation of a timestamp with the message it attests (the calendars' commitments). */
export function attestations(s: Stamp): { attestation: Attestation; msg: Uint8Array }[] {
  return [...s.attestations.map((attestation) => ({ attestation, msg: s.msg })), ...s.ops.flatMap((o) => attestations(o.next))];
}

/** What is sent to the calendars for a fingerprint: SHA-256 of the fingerprint and the nonce. */
export function commitment(fingerprint: Uint8Array, nonce: Uint8Array): Uint8Array {
  return sha256(concat(fingerprint, nonce));
}

/** The `.ots` file for a file whose SHA-256 is `fingerprint`: the fingerprint, the nonce joined
 * to it and hashed, then each calendar's answer from there (refused if one does not read). */
export function otsFile(fingerprint: Uint8Array, nonce: Uint8Array, answers: Uint8Array[]): Uint8Array {
  if (fingerprint.length !== 32) throw new Error("a SHA-256 digest has 32 bytes");
  if (nonce.length < 16) throw new Error("the random part must have at least 16 bytes");
  if (answers.length === 0) throw new Error("no calendar answered");
  const sent = commitment(fingerprint, nonce);
  const stamp = answers.map((a) => readCalendarAnswer(a, sent)).reduce(mergeStamps);
  const joined = concat(fingerprint, nonce);
  const root: Stamp = {
    msg: fingerprint,
    attestations: [],
    ops: [{ op: { tag: OP_APPEND, arg: nonce }, next: { msg: joined, attestations: [], ops: [{ op: { tag: OP_SHA256, arg: null }, next: stamp }] } }],
  };
  return concat(OTS_MAGIC, varuint(OTS_VERSION), [OP_SHA256], fingerprint, serializeStamp(root));
}

/** A `.ots` file read back: the digest it is for and its timestamp. */
export function readOtsFile(file: Uint8Array): { digest: Uint8Array; stamp: Stamp } {
  const r = new Reader(file);
  if (!equal(r.bytes(OTS_MAGIC.length), OTS_MAGIC)) throw new Error("not an OpenTimestamps proof");
  if (r.varuint() !== OTS_VERSION) throw new Error("an OpenTimestamps proof of another version");
  if (r.byte() !== OP_SHA256) throw new Error("not a proof of a SHA-256 digest");
  const digest = r.bytes(32);
  const stamp = readStamp(r, digest, 0);
  if (!r.done) throw new Error("the proof has bytes after its end");
  return { digest, stamp };
}
