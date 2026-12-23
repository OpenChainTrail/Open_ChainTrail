import { describe, expect, it } from "vitest";
import payout from "../../fixtures/btc_trace_payout_chain.json";
import exchange from "../../fixtures/eth_trace_exchange10.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { toTrace } from "./model";
import { groupedNamesNote, namedBy, namedByCell } from "./namedBy";
import { answerBlocks } from "./reportParts";
import { shortReport } from "./reportShort";

const t = toTrace(payout as unknown as TraceView);

describe("a name from a third party's grouping of addresses", () => {
  it("is said as that party's under the answer, in the Story and in both reports", () => {
    // Every lead at a WalletExplorer name, made the whole answer: the headline then names them.
    const leads = t.leads.filter((l) => namedBy(t, l));
    expect(leads.length).toBeGreaterThan(1);
    const total = leads.reduce((s, l) => s + l.equiv, 0n);
    const only = { ...t, leads, shareBase: total };
    const said = groupedNamesNote(only)!;
    expect(said).toMatch(/WalletExplorer\.com gives by grouping addresses, not the service's own word/);
    expect(said).toMatch(/Ask the service to confirm/);
    expect(answerBlocks(only).some((b) => b.kind === "text" && b.text === said)).toBe(true);
    const short = shortReport(only as never).blocks;
    expect(short.some((b) => b.kind === "text" && b.text === said)).toBe(true);
    const rows = short.flatMap((b) => (b.kind === "table" ? b.rows : []));
    expect(rows.some((r) => String(r[0]).includes("the name is WalletExplorer.com's, from grouping addresses"))).toBe(true);
  });

  it("is not said of a small part, nor of a name from any other source", () => {
    const small = t.leads.filter((l) => namedBy(t, l));
    expect(groupedNamesNote({ ...t, leads: small, shareBase: small.reduce((s, l) => s + l.equiv, 0n) * 1000n })).toBeNull();
    const e = toTrace(exchange as unknown as AccountTraceView);
    expect(groupedNamesNote(e)).toBeNull();
    for (const l of e.leads) expect(namedByCell(e, l)).toBe("");
  });
});
