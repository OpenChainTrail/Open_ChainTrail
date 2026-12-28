import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import btcFanin from "../../fixtures/btc_trace_fanin.json";
import btcChain from "../../fixtures/btc_trace_chain.json";
import btcSilkroad from "../../fixtures/btc_trace_silkroad.json";
import btcAllOutputs from "../../fixtures/btc_trace_alloutputs.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import ethWeth from "../../fixtures/eth_trace_weth.json";
import ethWethPoison from "../../fixtures/eth_trace_weth_poison.json";
import opWithdrawal from "../../fixtures/op_trace_withdrawal.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import ethForwardPoison from "../../fixtures/synthetic-eth_trace_forward_poison.json";
import tronBackward from "../../fixtures/synthetic-tron_trace_backward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import { buildDisplay, leadPath, nodeForLead } from "./graph";
import { type Trace, assetKey, fromAccount, fromBtc, isAllocated } from "./model";
import { shortReport } from "./reportShort";
import { LONG_GAP, days, leadPayment, paidFrom, routeLines, routeTable, rowWhat, serviceTransfers, skippedText } from "./routeTable";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const traces: [string, Trace][] = [
  ["Bitcoin forward", btc(btcForward)],
  ["Bitcoin backward", btc(btcBackward)],
  ["Bitcoin large fan-out", btc(btcLarge)],
  ["Bitcoin fan-in", btc(btcFanin)],
  ["Bitcoin long chain", btc(btcChain)],
  ["Bitcoin all outputs", btc(btcAllOutputs)],
  ["Ethereum bridges", account(ethBridge)],
  ["Ethereum exchange", account(ethExchange)],
  ["Ethereum WETH", account(ethWeth)],
  ["Ethereum WETH, Poison", account(ethWethPoison)],
  ["OP Mainnet withdrawal", account(opWithdrawal)],
  ["Ethereum backward (synthetic)", account(ethBackward)],
  ["Ethereum forward (synthetic)", account(ethForward)],
  ["Ethereum forward, Poison (synthetic)", account(ethForwardPoison)],
  ["Tron backward (synthetic)", account(tronBackward)],
  ["Tron forward (synthetic)", account(tronForward)],
  ["Tron Hamas", account(tronHamas)],
  ["Tron SDNY", account(tronSdny)],
];

describe.each(traces)("route table: %s", (_, t) => {
  const tables = t.leads.map((_, i) => routeTable(t, i)!);
  const forward = t.direction === "forward";

  it("has a table for every lead, and none for a lead that is not there", () => {
    expect(tables.every((x) => x !== null)).toBe(true);
    expect(routeTable(t, t.leads.length)).toBeNull();
    expect(routeTable(t, -1)).toBeNull();
  });

  it("lists the lines the graph highlights for the lead, one row a transfer, each once", () => {
    tables.forEach((table, i) => {
      const path = leadPath(t, i);
      const at = nodeForLead(t, i)!;
      const rows = new Set(table.rows.map((r) => r.edge));
      expect(rows.size).toBe(table.rows.length);
      for (const id of path.edges) expect(rows.has(id), id).toBe(true);
      for (const r of table.rows) {
        const e = t.graph.edges.find((x) => x.id === r.edge)!;
        // The only row that is not a highlighted line: the lead's own transfer back to its address.
        if (!path.edges.has(r.edge)) expect(e.source === e.target && e.target === at.id && e.txid === t.leads[i]!.txid).toBe(true);
        // Nothing is worked out: the row says what the transfer says.
        expect([r.hop, r.time, r.txid, r.amount, r.equiv, r.role, r.from.node, r.to.node]).toEqual([e.hop, e.time, e.txid, e.amount, e.equiv, e.role, e.source, e.target]);
        expect(r.asset).toEqual(e.asset);
      }
    });
  });

  it("is in the order the funds moved", () => {
    for (const table of tables) {
      const hops = table.rows.map((r) => r.hop);
      expect(hops).toEqual([...hops].sort((a, b) => (forward ? a - b : b - a)));
      table.rows.forEach((r, i) => {
        const next = table.rows[i + 1];
        if (next && next.hop === r.hop && r.time !== null && next.time !== null) expect(r.time).toBeLessThanOrEqual(next.time);
      });
      expect(table.branches).toBe(new Set(hops).size < hops.length);
      if (table.rows.length === 0) continue;
      // It starts where the trace starts and ends at the lead (traced back: the other way round).
      const starts = table.rows.filter((r) => (forward ? r.from.seed : r.to.seed));
      expect(starts.length).toBeGreaterThan(0);
      expect(forward ? table.rows[0]!.from.seed : table.rows[table.rows.length - 1]!.to.seed).toBe(true);
    }
  });

  it("says for every amount whether it is an on-chain fact or an allocation, as the rest of the app does", () => {
    tables.forEach((table, i) => {
      const lead = t.leads[i]!;
      for (const r of table.rows) {
        if (r.cross) {
          // The traced part of the lead's own transfer into the bridge: known as the lead's amount is.
          expect(r.basis === "allocation").toBe(isAllocated(t, lead));
          continue;
        }
        const part = { mixed_in: r.mixedIn, asset: r.asset, amount: r.amount, certain: t.graph.edges.find((e) => e.id === r.edge)!.certain };
        expect(r.basis === "allocation", r.edge).toBe(isAllocated(t, part));
        // A plain fact has no mixing behind it; "whatever the rule" is only said after mixing.
        if (r.basis === "fact") expect(r.mixedIn === null && assetKey(r.asset) === assetKey(t.seedAsset)).toBe(true);
        if (r.basis === "fact_any_rule") expect(t.chain !== "bitcoin" && r.mixedIn !== null).toBe(true);
        // The part that holds whatever the rule is less than the amount, and only said of an allocation.
        if (r.certain !== null) expect(r.basis === "allocation" && r.certain > 0n && r.certain < r.amount).toBe(true);
      }
      const first = table.rows.findIndex((r) => r.basis === "allocation");
      expect(table.allocatedFrom).toBe(first >= 0 ? first : null);
    });
  });

  it("dates the rows from the chain, and counts the time at each sender from an earlier row", () => {
    for (const table of tables) {
      const dated = table.rows.filter((r) => r.time !== null).map((r) => r.time!);
      expect(table.span).toBe(dated.length >= 2 ? Math.max(...dated) - Math.min(...dated) : null);
      for (const r of table.rows) {
        if (r.held === null) continue;
        expect(r.held).toBeGreaterThanOrEqual(0);
        expect(r.time).not.toBeNull();
        if (r.cross) continue;
        const since = r.time! - r.held;
        const arrivals = table.rows.filter((x) => !x.cross && x !== r && x.to.node === r.from.node && x.from.node !== x.to.node && x.time !== null);
        expect(arrivals.some((x) => x.time === since) || (forward && r.from.seed && since === table.startTime)).toBe(true);
        // The latest one: none of them falls between it and the transfer.
        expect(arrivals.some((x) => x.time! > since && x.time! <= r.time!)).toBe(false);
      }
    }
  });

  it("can show every row as a line of the graph, however small the flow", () => {
    tables.forEach((table, i) => {
      // Everything hidden but what the table asks for.
      const lines = routeLines(t, i);
      const d = buildDisplay(t, { minShareBp: 10_001, simplify: true, expanded: new Set(), keep: lines.nodes, keepEdges: lines.edges });
      for (const r of table.rows) expect(d.edgeOf.has(r.edge), r.edge).toBe(true);
    });
  });

  it("names every row", () => {
    for (const table of tables) for (const r of table.rows) expect(rowWhat(r).length).toBeGreaterThan(3);
  });
});

describe("route table: what the rows say", () => {
  it("follows a Bitcoin payment hop by hop, and ends at the lead", () => {
    const t = btc(btcForward);
    const table = routeTable(t, 0)!;
    expect(table.rows.map((r) => r.hop)).toEqual([1, 2, 3, 4]);
    expect(table.rows.map((r) => rowWhat(r))).toEqual(["Payment", "Payment", "Payment", "Payment"]);
    expect(table.rows[0]!.from).toMatchObject({ seed: true, kind: "address" });
    expect(table.rows[3]!.to.address).toBe(t.leads[0]!.address);
    expect(table.rows[3]!.amount).toBe(t.leads[0]!.amount);
    // Each transfer leaves the address the one before reached.
    for (let i = 1; i < table.rows.length; i++) expect(table.rows[i]!.from.node).toBe(table.rows[i - 1]!.to.node);
    // The first spend mixed the funds: every amount is a pro-rata share from the first row on.
    expect(table.allocatedFrom).toBe(0);
    expect(table.rows.every((r) => r.basis === "allocation" && r.mixedIn === t.leads[0]!.mixed_in)).toBe(true);
    expect(table.branches).toBe(false);
    // From the traced output to the first spend, then from each arrival to the next transfer.
    expect(table.startTime).toBe((btcForward as unknown as TraceView).report.seed_outputs[0]!.time);
    expect(table.rows[0]!.held).toBe(table.rows[0]!.time! - table.startTime!);
    expect(table.rows[2]!.held).toBe(table.rows[2]!.time! - table.rows[1]!.time!);
    expect(table.rows[1]!.held! < LONG_GAP && routeTable(t, 1)!.rows[2]!.held! >= LONG_GAP).toBe(true);
  });

  it("ends a change lead with its own transfer, which stays at the address and is an inference", () => {
    const t = btc(btcForward);
    const table = routeTable(t, 2)!;
    const last = table.rows[table.rows.length - 1]!;
    expect(last.from.node).toBe(last.to.node);
    expect(last.role.role).toBe("change");
    expect(last.txid).toBe(t.leads[2]!.txid);
    expect(last.amount).toBe(t.leads[2]!.amount);
    expect(rowWhat(last)).toBe("Likely change back to the sender (inferred, high confidence)");
    // The graph draws it as a loop no route passes through: it is added for this lead only.
    expect(leadPath(t, 2).edges.has(last.edge)).toBe(false);
    expect(routeTable(t, 0)!.rows.some((r) => r.edge === last.edge)).toBe(false);
    // A peel step is said in words.
    expect(rowWhat(routeTable(t, 3)!.rows[3]!)).toBe("Payment (a peel step)");
  });

  it("tells the payment into a swap before what the swap paid out, traced forward too", () => {
    const t = account(ethForward);
    const at = t.leads.findIndex((_, i) => routeTable(t, i)!.rows.some((r) => rowWhat(r) === "Given in a swap"));
    expect(at).toBeGreaterThanOrEqual(0);
    const what = routeTable(t, at)!.rows.map((r) => rowWhat(r));
    expect(what.indexOf("Given in a swap")).toBeLessThan(what.indexOf("Received from a swap"));
  });

  it("puts the sources first when traced back, and the traced payment last", () => {
    const t = account(ethBackward);
    const table = routeTable(t, 0)!;
    expect(table.rows.map((r) => r.hop)).toEqual([2, 1, 1, 0]);
    expect(table.rows.map((r) => rowWhat(r))).toEqual(["Source of the funds", "Given in a swap", "Received from a swap", "The payment traced back"]);
    const last = table.rows[3]!;
    expect(last.to.seed).toBe(true);
    // The payment itself is as on chain; what came before it is allocated among its sources.
    expect(last.basis).toBe("fact");
    expect(table.allocatedFrom).toBe(0);
    expect(table.rows[0]!.held).toBeNull();
    expect(table.rows[0]!.from.address).toBe(t.leads[0]!.address);
    // The swap's two sides are one transaction: nothing was held between them.
    expect(table.rows[1]!.txid).toBe(table.rows[2]!.txid);
    expect(table.rows[2]!.held).toBe(0);
    expect(table.rows[2]!.certain).toBe(120000000000n);
    expect(table.branches).toBe(true);
    expect(table.startTime).toBe((ethBackward as unknown as AccountTraceView).report.seed_time);
  });

  it("says where on the route amounts stop being on-chain facts", () => {
    const t = account(ethBridge);
    const swap = routeTable(t, 2)!;
    // Paid into the swap with dust mixed in: still all traced funds. What comes out is another asset.
    expect(swap.rows.map((r) => r.basis)).toEqual(["fact_any_rule", "allocation"]);
    expect(swap.allocatedFrom).toBe(1);
    expect(assetKey(swap.rows[1]!.asset)).not.toBe(assetKey(t.seedAsset));
    // A plain payment never mixed: a fact, and no row to point out.
    const plain = routeTable(t, 3)!;
    expect(plain.rows.map((r) => r.basis)).toEqual(["fact"]);
    expect(plain.allocatedFrom).toBeNull();
    // Funds still where the trace starts have no transfer to list.
    expect(routeTable(t, 0)!.rows).toEqual([]);
    expect(routeTable(t, 0)!.span).toBeNull();
  });

  it("counts every amount as an upper bound under Poison", () => {
    const pro = routeTable(account(ethWeth), 0)!;
    const poison = routeTable(account(ethWethPoison), 0)!;
    expect(pro.rows.some((r) => r.basis === "fact_any_rule")).toBe(true);
    expect(poison.rows.every((r) => r.basis === "allocation")).toBe(true);
    expect(poison.allocatedFrom).toBe(0);
  });

  it("ends a bridge lead's route with its cross-chain link, in the lead's own terms", () => {
    const t = account(ethBridge);
    const arrived = routeTable(t, 5)!;
    expect(arrived.rows.map((r) => rowWhat(r))).toEqual(["Payment", "Cross-chain link"]);
    const [deposit, link] = arrived.rows as [(typeof arrived.rows)[0], (typeof arrived.rows)[0]];
    expect(link.cross).toEqual({ lead: 5, exit: 0, status: "arrived" });
    expect(link.from.node).toBe(deposit.to.node);
    expect(link.to).toMatchObject({ kind: "remote", address: null, seed: false, name: "0x85b893…813222 on OP Mainnet" });
    // The link is the transfer into the bridge seen from the other side: same transaction, same traced amount.
    expect([link.txid, link.amount, link.basis, link.certain]).toEqual([deposit.txid, deposit.amount, "fact", null]);
    expect(link.hop).toBe(deposit.hop + 1);
    // Dated by the arrival, and timed from the deposit.
    expect(link.time! - deposit.time!).toBe(70);
    expect(link.held).toBe(70);
    expect(arrived.span).toBe(70);

    const recorded = routeTable(t, 1)!;
    const only = recorded.rows[1]!;
    expect(only.cross).toEqual({ lead: 1, exit: 0, status: "recorded" });
    // No arrival was read: no time, and nothing said about how long it took.
    expect([only.time, only.held]).toEqual([null, null]);
    expect(recorded.span).toBeNull();
    expect(only.to.name).toBe("0x85b893…813222 named by the bridge's record");
    // No other lead's route has a link.
    for (const i of [0, 2, 3, 4]) expect(routeTable(t, i)!.rows.some((r) => r.cross)).toBe(false);
  });

  it("keeps a withdrawal's link an allocation where the withdrawn funds were mixed", () => {
    const t = account(opWithdrawal);
    const table = routeTable(t, 0)!;
    const [paid, link] = table.rows as [(typeof table.rows)[0], (typeof table.rows)[0]];
    expect(paid.basis).toBe("allocation");
    expect(paid.certain).toBe(64354468703371777392n);
    expect(link.basis).toBe("allocation");
    expect(link.mixedIn).toBe(t.leads[0]!.mixed_in);
    expect(link.cross?.status).toBe("arrived");
    // A withdrawal waits out the challenge period before Ethereum pays it.
    expect(days(link.held!)).toBe("7 days");
  });

  it("writes a length of time in plain words", () => {
    expect(days(3600)).toBe("less than a day");
    expect(days(86_400)).toBe("1 day");
    expect(days(86_400 * 2.4)).toBe("2 days");
    expect(days(LONG_GAP)).toBe("30 days");
    expect(days(86_400 * 59)).toBe("59 days");
    expect(days(86_400 * 61)).toBe("2 months");
    expect(days(86_400 * 365)).toBe("12 months");
  });
});

describe("service transfers", () => {
  it("list a transfer with no time last, after the dated ones, oldest first", () => {
    let found = false;
    for (const [, t] of traces) {
      t.leads.forEach((_, i) => {
        if (found) return;
        const rows = serviceTransfers(t, i);
        if (rows.length < 2) return;
        const undatedEdge = rows[0]!.edge;
        const changed = { ...t, graph: { ...t.graph, edges: t.graph.edges.map((e) => (e.id === undatedEdge ? { ...e, time: null } : e)) } };
        const again = serviceTransfers(changed, i);
        expect(again.at(-1)!.time).toBeNull();
        const dated = again.slice(0, -1).map((r) => r.time!);
        expect([...dated].sort((a, b) => a - b)).toEqual(dated);
        found = true;
      });
    }
    expect(found).toBe(true);
  });
});

describe("the address a service's wallet was paid from", () => {
  it("is explained in the short report only where one is printed", () => {
    const when = new Date(0);
    const about = (v: unknown) => JSON.stringify(shortReport(v as never, {}, when).blocks);
    expect(about(btcAllOutputs)).toMatch(/"label":"Paid from","text":"[^"]+: the deposit address, if the service gathered it into the wallet above"/);
    // Every service here was paid by the start address itself: no such line, so no word about it.
    const direct = tronForward as unknown as AccountTraceView;
    const t = fromAccount(direct);
    expect(t.leads.every((_, i) => paidFrom(t, i) === null)).toBe(true);
    expect(about(direct)).not.toContain("Paid from");
  });
  it("is the address one step before the end, with the on-chain transfer into it", () => {
    // A deposit gathered with others into a wallet found to be an exchange's: the request needs
    // the address the payment went to, one step before, and the exact amount that reached it.
    const t = fromBtc(btcAllOutputs as unknown as TraceView);
    const i = t.leads.findIndex((l) => l.category === "exchange" && l.hops === 2);
    const p = paidFrom(t, i)!;
    expect(p.address).not.toBe(t.leads[i]!.address);
    expect(serviceTransfers(t, i).every((r) => r.from.address === p.address)).toBe(true);
    expect(p.into.length).toBeGreaterThan(0);
    expect(p.into.every((r) => r.to.address === p.address && r.basis === "fact")).toBe(true);
    // The amount into it is the on-chain one, not the share that went on.
    expect(p.into.reduce((x, r) => x + r.amount, 0n)).toBeGreaterThanOrEqual(serviceTransfers(t, i).reduce((x, r) => x + r.amount, 0n));
  });
  it("is never the sender's own wallet: who paid, or where the change went back to", () => {
    const t = fromBtc(btcAllOutputs as unknown as TraceView);
    const i = t.leads.findIndex((l) => l.category === "exchange" && l.hops === 2);
    const address = paidFrom(t, i)!.address;
    const at = t.graph.nodes.filter((n) => n.address === address).map((n) => n.id);
    const role = { role: "change" as const, confidence: "medium" as const };
    const change = { ...t, graph: { ...t.graph, edges: t.graph.edges.map((e) => (at.includes(e.target) ? { ...e, role } : e)) } };
    expect(paidFrom(change as Trace, i)).toBeNull();
    const payers = { tx: t.starts[0]!.txid, addresses: [address], count: 1, unnamed_inputs: 0, newly_mined: false };
    expect(paidFrom({ ...t, starts: [{ ...t.starts[0]!, payers }] } as Trace, i)).toBeNull();
  });
  it("is not said backward, or where the route shows no transfer into that address", () => {
    const back = fromBtc(btcBackward as unknown as TraceView);
    expect(back.leads.map((_, i) => paidFrom(back, i)).every((p) => p === null)).toBe(true);
    // The start address itself paid the exchange: the transfer into it is not on the route.
    const tron = fromAccount(tronForward as unknown as AccountTraceView);
    const ex = tron.leads.findIndex((l) => l.category === "exchange" && l.hops === 1);
    expect(paidFrom(tron, ex)).toBeNull();
  });
});

describe("the numbers of the rows", () => {
  it("are the workbook's and the reports' own, and every number left out is said", () => {
    const silk = routeTable(btc(btcSilkroad), 0)!;
    expect(silk.rows.map((r) => r.hop)).toEqual([3, 0]);
    expect(silk.rows.map((r) => r.step)).toEqual([4, 1]);
    expect(silk.skipped).toEqual([2, 3]);
    expect(skippedText(silk.skipped)).toBe("Hops 2 and 3 are not in this table: the trace counted moves there such as an address paying itself, named in the lead's path.");
    expect(skippedText([2, 4, 5, 6, 9])).toMatch(/^Hops 2, 4 to 6 and 9 are not in this table: /);
    expect(skippedText([2])).toMatch(/^Hop 2 is not in this table: the trace counted a move there/);
    for (const [, t] of traces)
      t.leads.forEach((_, i) => {
        const r = routeTable(t, i);
        if (!r || r.rows.length === 0) return;
        const all = new Set([0, ...r.rows.map((x) => x.hop), ...r.skipped.map((n) => (t.direction === "backward" ? n - 1 : n))]);
        for (let n = 0; n <= Math.max(...r.rows.map((x) => x.hop)); n++) expect(all.has(n)).toBe(true);
        for (const x of r.rows.filter((x) => !x.cross && x.hop > 0)) expect(t.flows.some((f) => f.txid === x.txid && f.hop === x.hop)).toBe(true);
      });
  });
});

describe("the transaction to quote for an end", () => {
  it("is the payment into the service, the same one the records table prints; the sweep that showed it is a service stands apart", () => {
    let swept = 0;
    for (const [name, t] of traces)
      t.leads.forEach((l, i) => {
        const into = serviceTransfers(t, i);
        if (l.kind.kind !== "endpoint" || into.length === 0) return;
        const paid = leadPayment(t, i);
        expect([paid.txid, paid.time], name).toEqual([into[0]!.txid, into[0]!.time]);
        if (paid.identifiedBy === null) return;
        swept++;
        expect(paid.identifiedBy, name).toBe(l.txid);
        expect(into.map((r) => r.txid), name).not.toContain(paid.identifiedBy);
      });
    expect(swept).toBeGreaterThan(0);
  });

  it("is a lead's own transaction where no service was paid", () => {
    for (const [, t] of traces)
      t.leads.forEach((l, i) => {
        if (l.kind.kind !== "endpoint") expect(leadPayment(t, i)).toEqual({ txid: l.txid ?? null, time: l.first_time, identifiedBy: null });
      });
  });
});
