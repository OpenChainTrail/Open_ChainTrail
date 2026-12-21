import { describe, expect, it } from "vitest";
import chain from "../../fixtures/btc_trace_payout_chain.json";
import plain from "../../fixtures/btc_trace_forward.json";
import type { TraceView } from "../api/types";
import { fromBtc } from "./model";
import { behindPayoutChain, payoutChainNotes } from "./payoutChain";
import { payoutChainBlocks, traceBlocks } from "./report";
import { shortReport } from "./reportShort";

// The WannaCry cash-out of 3 August 2017 as traced on 2026-12-21: 1.8376 BTC paid to one
// address, then a run of four quick payments at one fee rate.
const t = fromBtc(chain as unknown as TraceView);

describe("possibly a service's payout chain (ADR-0098)", () => {
  it("is said once, as a possibility, with the share and the ends behind it", () => {
    const notes = payoutChainNotes(t);
    expect(notes).toHaveLength(1);
    const n = notes[0]!;
    expect(n.found.address).toBe("18hjgJRmafRkJmGNiNDy9sEsERLw53ZWv3");
    expect(n.short).toMatch(/^20\.25% of this \(1\.77 BTC\) went on from the address 18hjgJRm…53ZWv3 through what is possibly a service's payout chain \(inferred\)\. If it is one, the 17 ends after it are that service's payments to other people\.$/);
    expect(n.means.join(" ")).toContain("a run of 4 payments");
    expect(n.means.join(" ")).toContain("cannot tell which");
    expect(n.means.join(" ")).toContain("SpectroCoin");
    expect(n.found.claim.kind === "inference" && n.found.claim.confidence).toBe("low");
  });

  it("names the leads the engine reported, by their place in the list", () => {
    const n = payoutChainNotes(t)[0]!;
    // Each of them came through the run's first transaction; the largest end did not.
    for (const i of n.leads) expect(t.leads[i]!.path).toContain(n.found.first);
    expect(t.leads[0]!.path).not.toContain(n.found.first);
    expect(behindPayoutChain([n], 0)).toBeNull();
    expect(behindPayoutChain([n], n.leads[0]!)).toBe(n);
  });

  it("changes no lead and no amount", () => {
    const without = fromBtc({ ...(chain as unknown as TraceView), payout_chains: [] });
    expect(payoutChainNotes(without)).toEqual([]);
    expect(without.leads.map((l) => [l.title, l.amount])).toEqual(t.leads.map((l) => [l.title, l.amount]));
  });

  it("says nothing of a trace without one, or backward", () => {
    expect(payoutChainNotes(fromBtc(plain as unknown as TraceView))).toEqual([]);
    expect(payoutChainNotes({ ...t, direction: "backward" })).toEqual([]);
  });

  it("is printed in the full report with both readings, and in one sentence in the short one", () => {
    const blocks = payoutChainBlocks(t);
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "Possibly a service on the way" });
    const text = blocks.map((b) => (b.kind === "text" ? b.text : "")).join(" ");
    expect(text).toContain("If it is one holder");
    expect(text).toContain("confidence low");
    const full = JSON.stringify(traceBlocks(chain as unknown as TraceView));
    expect(full).toContain("Possibly a service on the way");
    const short = JSON.stringify(shortReport(chain as unknown as TraceView));
    expect(short).toContain("possibly a service's payout chain (inferred)");
    expect(short).not.toContain("If it is one holder");
  });
});

describe("the count of places leaves dust apart", () => {
  it("counts amounts under 0.01% beside the places, never as places", async () => {
    const { isDust, leadsCountText } = await import("./story");
    // The WannaCry trace ends at 19 coins, several of a few thousand satoshi.
    const dust = t.leads.filter((l) => isDust(t, l)).length;
    expect(dust).toBeGreaterThan(0);
    expect(leadsCountText(t, true)).toBe("19 leads");
    expect(leadsCountText(t, false)).toMatch(new RegExp(`^\\d+ places it went(?: \\(\\d+ coins\\))?, and ${dust} amounts? under 0\\.01%$`));
    // A trace whose every end is dust says its places as they are.
    const all = { ...t, shareBase: t.shareBase * 1_000_000n };
    expect(leadsCountText(all, false)).not.toContain("under 0.01%");
  });
});

describe("money sent from a labelled perpetrator's address is never \"your\" money", () => {
  it("reads the sender's label, and only the sender's", async () => {
    const { sentFromFlagged } = await import("./documented");
    const view = chain as unknown as TraceView;
    const label = (category: string) => ({
      address: { chain: "bitcoin", value: "12t9YDPgwueZ9NyMgw519p7AA8isjr6SMw" },
      entity: "WannaCry",
      category,
      claim: { kind: "attribution", source: "a-pack", confidence: "high", as_of: null, url: null },
    });
    const sentBy = (category: string | null) =>
      fromBtc({ ...view, label_notes: { ...view.label_notes!, senders: category ? [label(category)] : [] } } as unknown as TraceView);
    expect(sentFromFlagged(sentBy("ransomware"))).toBe(true);
    expect(sentFromFlagged(sentBy("sanctioned"))).toBe(true);
    // An exchange paying out is no perpetrator; no label says nothing.
    expect(sentFromFlagged(sentBy("exchange"))).toBe(false);
    expect(sentFromFlagged(sentBy(null))).toBe(false);
    expect(sentFromFlagged({ ...sentBy("ransomware"), direction: "backward" })).toBe(false);
    // A label on an address that was paid (a lead's) is not the sender's.
    expect(sentFromFlagged(t)).toBe(false);
  });
});
