import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { describeClaim } from "./meaning";
import { toTrace } from "./model";
import { type Block, traceBlocks } from "./report";
import { Said, pastChainPlaces, pathLine, placesOf, txNames, withNumbers } from "./reportPlaces";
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

  it("points to an earlier place only for evidence it has whole, and still says what is this one's own", () => {
    const said = new Said();
    const [a, b, c] = ["the address paid 212 others in one transaction of 2024-11-30", "it was paid by 48 addresses within an hour", "a third thing"];
    expect(said.list([a!, b!], 1)).toBe(`${a}; ${b}`);
    expect(said.list([a!, b!], 2)).toBe("the same as at 1");
    expect(said.list([a!, b!, c!], 3)).toBe(`the same as at 1; and ${c}`);
    // It shares one of the two only: nothing at 1 is claimed for it, and all of its own is said.
    expect(said.list([a!, c!], 4)).toBe(`${a}; ${c}`);
  });

  it("loses no evidence of any place in any recorded trace", () => {
    for (const [file, { default: v }] of all) {
      const t = toTrace(v);
      const printed = place(traceBlocks(v, { sections: new Set([...ALL_SECTIONS].filter((x) => x !== "transfers")) }));
      const starts = t.starts.map((x) => x.txid);
      const evidence = (i: number): string => {
        const line = printed[i]!.lines.find((x) => x.label.toLowerCase().split(", ").includes("evidence"))?.text ?? "";
        const at = /^the same as at (\d+)/.exec(line)?.[1];
        return at ? `${line} ${evidence(Number(at) - 1)}` : line;
      };
      placesOf(t).forEach((p, i) => {
        if (!printed[i]!.lines.some((x) => /evidence/i.test(x.label))) return;
        const claim = p.first.claim;
        if (claim.kind !== "inference") return;
        for (const e of describeClaim(claim).evidence) if (!starts.some((x) => e.includes(x))) expect(evidence(i), `${file} ${i + 1}`).toContain(e);
      });
    }
  });

  it("says a way traced back is one, and tells several payments apart", () => {
    const find = (f: string) => toTrace(all.find(([x]) => x.endsWith(f))![1].default);
    const back = find("btc_trace_silkroad.json");
    const lead = back.leads.find((l) => l.path.length > 1)!;
    expect(pathLine(back, lead, () => null)).toMatch(/^back from [0-9a-f]{64}, then /);
    expect(pathLine(find("btc_trace_payout_chain.json"), find("btc_trace_payout_chain.json").leads[0]!, () => null)).not.toMatch(/back from/);
    const several = find("synthetic-eth_trace_several.json");
    const ids = [...new Set(several.starts.map((x) => x.txid))];
    expect(ids.length).toBeGreaterThan(1);
    expect(ids.map(txNames(several, true))).toEqual(ids.map((_, i) => `payment ${i + 1}`));
    const one = find("btc_trace_payout_chain.json");
    expect(txNames(one, true)(one.starts[0]!.txid)).toBe("the payment");
  });
});
