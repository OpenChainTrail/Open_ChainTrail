import { describe, expect, it } from "vitest";
import type { RecordRef } from "../api/types";
import { drag, leadDragged, newFindingTitle, nodeDragged, parseDragged, transferDragged, withRecords } from "./findingDrop";
import type { MLead, MNode } from "./model";

const ADDR = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
const TX = "9f2c3b8a7d6e5f4a3b2c1d0e9f8a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a";

function node(over: Partial<MNode>): MNode {
  return {
    id: "n1",
    chain: "bitcoin",
    kind: "address",
    address: ADDR,
    txid: null,
    label: "",
    seed: false,
    hop: 1,
    entity: null,
    category: null,
    confidence: null,
    lead: null,
    asset: null,
    amountIn: 0n,
    amountOut: 0n,
    leadAmount: 0n,
    equivIn: 0n,
    equivOut: 0n,
    ...over,
  } as MNode;
}

describe("what a drag adds to a finding", () => {
  it("a point adds its address, and its lead only when the trace is saved in the case", () => {
    const lead = { index: 2, others: [] } as unknown as MNode["lead"];
    expect(nodeDragged(node({ lead }), null)?.records).toEqual([{ kind: "address", chain: "bitcoin", address: ADDR }]);
    expect(nodeDragged(node({ lead }), "t3")?.records).toEqual([
      { kind: "address", chain: "bitcoin", address: ADDR },
      { kind: "lead", trace: "t3", lead: 2 },
    ]);
  });

  it("a transaction point adds the transaction; a point on another chain adds nothing", () => {
    const d = nodeDragged(node({ kind: "transaction", address: null, txid: TX }), null);
    expect(d?.records).toEqual([{ kind: "transaction", chain: "bitcoin", txid: TX }]);
    expect(d?.name).toMatch(/^transaction /);
    expect(nodeDragged(node({ kind: "remote", address: null }), "t1")).toBeNull();
    expect(nodeDragged(node({ address: null, txid: null }), "t1")).toBeNull();
  });

  it("a lead adds itself (saved traces) and where it ends", () => {
    const lead = { address: ADDR, txid: TX } as MLead;
    expect(leadDragged("bitcoin", lead, 0, "t1")?.records).toEqual([
      { kind: "lead", trace: "t1", lead: 0 },
      { kind: "address", chain: "bitcoin", address: ADDR },
    ]);
    expect(leadDragged("tron", { address: null, txid: TX } as MLead, 4, null)).toEqual({
      records: [{ kind: "transaction", chain: "tron", txid: TX }],
      name: "lead 5",
    });
    expect(leadDragged("tron", { address: null, txid: null } as MLead, 4, null)).toBeNull();
  });

  it("a transfer adds its transaction", () => {
    expect(transferDragged("ethereum", TX).records).toEqual([{ kind: "transaction", chain: "ethereum", txid: TX }]);
  });

  it("adds each record once, after the ones already there", () => {
    const a: RecordRef = { kind: "address", chain: "bitcoin", address: ADDR };
    const t: RecordRef = { kind: "transaction", chain: "bitcoin", txid: TX };
    expect(withRecords([a], [t, a, t])).toEqual([a, t]);
  });

  it("titles a new finding after what was dropped", () => {
    expect(newFindingTitle(transferDragged("bitcoin", TX))).toMatch(/^About transaction /);
  });
});

describe("drag data read back", () => {
  it("takes whole records only", () => {
    const d = transferDragged("bitcoin", TX);
    expect(parseDragged(JSON.stringify(d))).toEqual(d);
    expect(parseDragged("nonsense")).toBeNull();
    expect(parseDragged(JSON.stringify({ name: "x", records: [] }))).toBeNull();
    expect(parseDragged(JSON.stringify({ name: "x", records: [{ kind: "lead", trace: "t1", lead: -1 }] }))).toBeNull();
    expect(parseDragged(JSON.stringify({ name: "x", records: [{ kind: "address", chain: "bitcoin" }] }))).toBeNull();
    expect(parseDragged(JSON.stringify({ name: "x", records: [{ kind: "script", src: "x" }] }))).toBeNull();
  });
});

describe("the drag under way", () => {
  it("tells listeners, hands a drop to the tray, and ends", () => {
    const seen: (string | null)[] = [];
    const off = drag.subscribe((s) => seen.push(s ? (s.over ?? "-") : null));
    const d = transferDragged("bitcoin", TX);
    // No tray: nothing takes the drop.
    expect(drag.drop("new", d)).toBe(false);
    const dropped: string[] = [];
    const untray = drag.onDrop((target, x) => dropped.push(`${target}:${x.name}`));
    drag.start(d);
    drag.over("F1");
    drag.over("F1");
    expect(drag.drop("F1")).toBe(true);
    drag.end();
    untray();
    off();
    expect(seen).toEqual(["-", "F1", null]);
    expect(dropped).toEqual([`F1:${d.name}`]);
    expect(drag.current()).toBeNull();
  });
});
