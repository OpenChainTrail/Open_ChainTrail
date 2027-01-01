import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { exactAmount } from "./export";
import { describeClaim } from "./meaning";
import { toTrace } from "./model";
import { type Block, traceBlocks } from "./report";
import { pastChainPlaces, placesOf, txNames, withNumbers } from "./reportPlaces";
import { ranges, transferBlocks, transferNumbers } from "./reportParts";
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
      for (const p of place(traceBlocks(v, { sections: ALL_SECTIONS }))) for (const l of p.lines) for (const [n] of l.text.matchAll(/\bT\d+\b/g)) expect(printed.has(n), `${file} ${n}`).toBe(true);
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

});

describe("every place it went", () => {
  it("says a text once, and points to a place that has it", () => {
    let pointed = 0;
    for (const [file, { default: v }] of all) {
      const places = place(traceBlocks(v, { sections: ALL_SECTIONS }));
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
    expect(pointed).toBeGreaterThan(10);
  });

  it("names the services past a payout chain by their numbers, where they stand", () => {
    const v = all.find(([f]) => f.endsWith("btc_trace_payout_chain.json"))![1].default;
    const t = toTrace(v);
    const at = pastChainPlaces(t);
    expect(at.length).toBeGreaterThan(5);
    const places = placesOf(t);
    for (const n of at) expect(places[Number(n) - 1]!.first.pastChain).toBe(true);
    expect(traceBlocks(v, { sections: ALL_SECTIONS }).some((b) => b.kind === "text" && b.text.startsWith(`Ask last: ${at.length} more services, numbers ${ranges(at)} under “Every place it went”`))).toBe(true);
  });

  it("names a transaction by its number and the start by its word", () => {
    const [a, b] = ["a".repeat(64), `0x${"b".repeat(64)}`];
    const name = (x: string) => (x === a ? "the payment" : x === b ? "T3" : null);
    expect(withNumbers(`mixed in transaction ${a}; then in transaction ${b}, then ${"c".repeat(64)}`, name)).toBe(`mixed in the payment; then in transaction T3, then ${"c".repeat(64)}`);
  });

  it("says why an inferred end is taken for what it is, in one line of its evidence", () => {
    let said = 0;
    for (const [file, { default: v }] of all) {
      const t = toTrace(v);
      const printed = place(traceBlocks(v, { sections: ALL_SECTIONS }));
      placesOf(t).forEach((p, i) => {
        const why = printed[i]!.lines.filter((x) => x.label.startsWith("Why") && x.label !== "Why no share");
        expect(why.length, file).toBeLessThan(2);
        if (why.length === 0 || why[0]!.text.startsWith("the same as")) return;
        said += 1;
        const evidence = describeClaim(p.first.claim).evidence.map((e) => e.replace(/[0-9a-f]{64}/g, ""));
        if (!/\bT\d+\b|the payment/.test(why[0]!.text)) expect(evidence.some((e) => e === why[0]!.text.replace(/[0-9a-f]{64}/g, "")), file).toBe(true);
        // That the money was mixed is no reason for a name.
        expect(why[0]!.text).not.toContain("the traced funds were mixed");
      });
    }
    expect(said).toBeGreaterThan(20);
  });

  it("tells several payments apart", () => {
    const find = (f: string) => toTrace(all.find(([x]) => x.endsWith(f))![1].default);
    const several = find("synthetic-eth_trace_several.json");
    const ids = [...new Set(several.starts.map((x) => x.txid))];
    expect(ids.length).toBeGreaterThan(1);
    expect(ids.map(txNames(several, true))).toEqual(ids.map((_, i) => `payment ${i + 1}`));
    const one = find("btc_trace_payout_chain.json");
    expect(txNames(one, true)(one.starts[0]!.txid)).toBe("the payment");
  });
});

describe("a long report (ADR-0191)", () => {
  it("tells places without a name that are alike on one line each, and never one with a name", () => {
    let compact = 0;
    for (const [file, { default: view }] of all) {
      const t = toTrace(view);
      const places = placesOf(t);
      place(traceBlocks(view, { sections: ALL_SECTIONS })).forEach((p, i, printed) => {
        if (!p.compact) return;
        compact += 1;
        const l = places[i]!.first;
        const above = printed.map((x, k) => (k < i && !x.compact ? k : -1)).reduce((a, b) => Math.max(a, b));
        expect(l.category === null || l.category === "unknown_service", file).toBe(true);
        for (const like of places.slice(above, i)) {
          expect([like.first.claim.kind, like.first.confidence, like.first.kind.kind], `${file} ${p.n}`).toEqual([l.claim.kind, l.confidence, l.kind.kind]);
        }
        expect(p.figure, file).not.toBe("");
      });
    }
    expect(compact).toBeGreaterThan(20);
  });

  it("prints a gathering of many addresses as one transfer with their number, and its whole amount", () => {
    let gathered = 0;
    for (const [file, { default: view }] of all) {
      const t = toTrace(view);
      const byNumber = new Map([...transferNumbers(t)].map(([id, n]) => [n, id]));
      const table = transferBlocks(t).find((b) => b.kind === "table");
      for (const r of table?.kind === "table" ? table.rows : []) {
        const n = /from ([\d,]+) addresses\n→ (\S+)/.exec(r[1]!);
        if (!n || !r[0]) continue;
        gathered += 1;
        const into = t.flows.filter((f) => f.txid === byNumber.get(r[0]!) && f.to === n[2]);
        expect(new Set(into.map((f) => f.from)).size, file).toBe(Number(n[1]!.replace(/,/g, "")));
        expect(r[2]!.startsWith(exactAmount(t, into.reduce((s, f) => s + f.amount, 0n), into[0]!.asset)), `${file} ${r[0]}`).toBe(true);
      }
    }
    expect(gathered).toBeGreaterThan(3);
  });
});
