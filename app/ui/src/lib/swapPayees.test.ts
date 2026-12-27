import { describe, expect, it } from "vitest";
import inPart from "../../fixtures/tron_trace_in_part.json";
import type { AccountTraceView } from "../api/types";
import { fromAccount } from "./model";
import { traceBlocks } from "./report";
import { requestBlocks } from "./reportParts";
import { shortReport } from "./reportShort";
import { href, parseRoute } from "./route";
import { swapPayeeNotes } from "./swapPayees";

const view = inPart as unknown as AccountTraceView;
const t = fromAccount(view);

describe("who got the other coin of a swap that did not pay the sender back", () => {
  const notes = swapPayeeNotes(t);

  it("names each address with what it was paid, and says whose it is nowhere", () => {
    expect(notes).toHaveLength(view.swap_payees!.length);
    expect(notes.reduce((n, x) => n + x.found.paid.length, 0)).toBe(24);
    for (const n of notes) expect(n.text).toMatch(/^SunSwap \(DEX\) paid the other coin to T\S+: [\d.,]+[kM]? TRX in \d+ payments?\.$/);
  });

  it("goes on as a trace of exactly those payments, by their traced shares", () => {
    const n = notes.find((x) => x.found.paid.length > 1)!;
    const back = parseRoute(href(n.next));
    if (back.page !== "atrace") throw new Error(back.page);
    const p = back.params!;
    expect([{ hash: p.hash, share: p.share }, ...p.more!.map((m) => ({ hash: m.hash, share: m.share }))]).toEqual(n.found.paid.map((x) => ({ hash: x.tx_hash, share: x.share })));
    expect([p.to, p.token, p.direction]).toEqual([n.found.address, undefined, "forward"]);
    expect(p.more!.every((m) => m.to === n.found.address && m.mixed === m.hash)).toBe(true);
  });

  it("is in both reports, and the exchange contract is nobody to ask for records", () => {
    for (const blocks of [traceBlocks(view), shortReport(view, {}).blocks]) {
      const text = JSON.stringify(blocks);
      expect(text).toContain("Swapped, and the other coin sent on");
      for (const n of notes) expect(text).toContain(n.text);
    }
    expect(JSON.stringify(requestBlocks(t))).not.toContain("SunSwap");
  });

  it("says nothing backward or where none was found", () => {
    expect(swapPayeeNotes({ ...t, direction: "backward" })).toEqual([]);
    expect(swapPayeeNotes(fromAccount({ ...view, swap_payees: undefined }))).toEqual([]);
  });
});
