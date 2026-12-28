import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { toTrace } from "./model";
import { type Block, traceBlocks } from "./report";
import { pastChainPlaces, placesOf, withNumbers } from "./reportPlaces";
import { transferBlocks, transferNumbers } from "./reportParts";
import { ALL_SECTIONS } from "./reportSections";

const all = Object.entries(import.meta.glob<{ default: TraceView | AccountTraceView }>("../../fixtures/*trace*.json", { eager: true }));
const place = (blocks: Block[]) => blocks.flatMap((b) => (b.kind === "place" ? [b] : []));

describe("the numbered transfers (ADR-0167)", () => {
  it("prints a number's transaction in full, once a number, and every number a place names", () => {
    for (const [file, { default: v }] of all) {
      const t = toTrace(v);
      const numbers = transferNumbers(t);
      expect(new Set(numbers.values()).size, file).toBe(numbers.size);
      const table = transferBlocks(t).find((b) => b.kind === "table");
      const rows = table?.kind === "table" ? table.rows : [];
      for (const [id, n] of numbers) expect(rows.some((r) => r[0] === n && r[1]!.startsWith(`${id}\n`)), `${file} ${n}`).toBe(true);
      const printed = new Set(numbers.values());
      for (const p of place(traceBlocks(v))) for (const l of p.lines) for (const [n] of l.text.matchAll(/\bT\d+\b/g)) expect(printed.has(n), `${file} ${n}`).toBe(true);
    }
  });

  it("a row without a number is a payment of the transaction above it", () => {
    for (const [file, { default: v }] of all) {
      const t = toTrace(v);
      const byNumber = new Map([...transferNumbers(t)].map(([id, n]) => [n, id]));
      const table = transferBlocks(t).find((b) => b.kind === "table");
      let tx = "";
      for (const r of table?.kind === "table" ? table.rows : []) {
        if (r[0]) tx = byNumber.get(r[0])!;
        const to = r[1]!.split("→ ")[1]!;
        expect(t.flows.some((f) => f.txid === tx && (f.to ?? "(receiver not known)") === to), `${file} ${r[0]} ${to}`).toBe(true);
      }
    }
  });

  it("without the Transfers table every transaction of a way is printed in full", () => {
    const v = all.find(([f]) => f.endsWith("btc_trace_payout_chain.json"))![1].default;
    const t = toTrace(v);
    const said = JSON.stringify(place(traceBlocks(v, { sections: new Set([...ALL_SECTIONS].filter((x) => x !== "transfers")) })));
    expect(said).not.toMatch(/\bT\d+\b/);
    const starts = new Set(t.starts.map((s) => s.txid));
    for (const l of t.leads) for (const tx of l.path) if (!starts.has(tx)) expect(said).toContain(tx);
  });
});

describe("every place it went", () => {
  it("says a text once, and points to a place that has it", () => {
    let pointed = 0;
    for (const [file, { default: v }] of all) {
      const places = place(traceBlocks(v));
      places.forEach((p, i) => {
        expect(p.n).toBe(String(i + 1));
        for (const l of p.lines)
          for (const label of l.label.split(", ")) {
            const at = /^the same as at (\d+)/.exec(l.text)?.[1];
            if (!at) continue;
            pointed += 1;
            const first = places[Number(at) - 1]!.lines.find((x) => x.label.toLowerCase() === label.toLowerCase());
            expect(Number(at), file).toBeLessThan(i + 1);
            expect(first, `${file}: ${label} of ${p.n} at ${at}`).toBeDefined();
          }
      });
    }
    expect(pointed).toBeGreaterThan(20);
  });

  it("names the services past a payout chain by their numbers, where they stand", () => {
    const v = all.find(([f]) => f.endsWith("btc_trace_payout_chain.json"))![1].default;
    const t = toTrace(v);
    const at = pastChainPlaces(t);
    expect(at.length).toBeGreaterThan(5);
    const places = placesOf(t);
    for (const n of at) expect(places[Number(n) - 1]!.first.pastChain).toBe(true);
    expect(traceBlocks(v).some((b) => b.kind === "text" && b.text.startsWith(`They are numbers ${at.join(", ")} under “Every place it went”`))).toBe(true);
  });

  it("names a transaction by its number and the start by its word", () => {
    const [a, b] = ["a".repeat(64), `0x${"b".repeat(64)}`];
    const name = (x: string) => (x === a ? "the payment" : x === b ? "T3" : null);
    expect(withNumbers(`mixed in transaction ${a}; then in transaction ${b}, then ${"c".repeat(64)}`, name)).toBe(`mixed in the payment; then in transaction T3, then ${"c".repeat(64)}`);
  });
});
