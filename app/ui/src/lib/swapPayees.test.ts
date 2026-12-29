import { describe, expect, it } from "vitest";
import inPart from "../../fixtures/tron_trace_in_part.json";
import type { AccountTraceView } from "../api/types";
import { fromAccount } from "./model";
import { traceBlocks } from "./report";
import { requestBlocks } from "./reportParts";
import { shortReport } from "./reportShort";
import { href, parseRoute } from "./route";
import { swapPayeeNotes, swapPayeesLine } from "./swapPayees";

const view = inPart as unknown as AccountTraceView;
const t = fromAccount(view);

describe("who got the other coin of a swap that did not pay the sender back", () => {
  const notes = swapPayeeNotes(t);

  it("names each address with what it was paid, and says whose it is nowhere", () => {
    expect(notes).toHaveLength(view.swap_payees!.length);
    expect(notes.reduce((n, x) => n + x.found.paid.length, 0)).toBe(24);
    for (const n of notes) expect(n.text).toMatch(/^SunSwap \(DEX\) paid the other coin to T\S+: [\d.,]+[kM]? TRX for the traced money, out of [\d.,]+[kM]? TRX in \d+ payments?\.$/);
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

  it("is in full in the full report, in one line without its amounts in the short one, and the exchange contract is nobody to ask for records", () => {
    const text = JSON.stringify(traceBlocks(view));
    expect(text).toContain("Swapped, and the other coin sent on");
    for (const n of notes) expect(text).toContain(n.text);
    const short = shortReport(view, {}).blocks.filter((b) => JSON.stringify(b).includes("the other coin"));
    expect(short).toEqual([{ kind: "text", style: "small", text: "3.34% was swapped, and the other coin was paid to 4 other addresses in the same transactions. The full report names them." }]);
    // One address: the short report has it whole, the screen in short.
    const one = notes.slice(0, 1);
    expect(swapPayeesLine(t, one, true)).toContain(`to another address, ${one[0]!.found.address} in the same`);
    expect(swapPayeesLine(t, one)).not.toContain(one[0]!.found.address);
    expect(swapPayeesLine(t, [])).toBeNull();
    expect(JSON.stringify(requestBlocks(t))).not.toContain("SunSwap");
  });

  it("counts only the payments that were sent on, not all that ended at the same contract", () => {
    const part = structuredClone(view);
    part.swap_payees = [{ ...part.swap_payees![0]!, stands_for: String(t.shareBase / 10n) }];
    const p = fromAccount(part);
    expect(swapPayeesLine(p, swapPayeeNotes(p))).toMatch(/^10\.00% was swapped/);
    // A trace saved before it was counted: no figure is made up.
    delete part.swap_payees[0]!.stands_for;
    const old = fromAccount(part);
    expect(swapPayeesLine(old, swapPayeeNotes(old))).toMatch(/^Some of it was swapped/);
  });

  it("says nothing backward or where none was found", () => {
    expect(swapPayeeNotes({ ...t, direction: "backward" })).toEqual([]);
    expect(swapPayeeNotes(fromAccount({ ...view, swap_payees: undefined }))).toEqual([]);
  });
});
