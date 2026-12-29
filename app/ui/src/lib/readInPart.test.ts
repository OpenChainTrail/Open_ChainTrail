import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import inPart from "../../fixtures/tron_trace_in_part.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { busyStartNote, stoppedAtStart } from "./busyStart";
import { fromAccount } from "./model";
import { readInPart, readInPartLines } from "./readInPart";
import { traceBlocks } from "./report";
import { storyAnswer } from "./story";

// A real payment into a wallet of 2,634 transfers, more than a trace reads of one address.
const view = inPart as unknown as AccountTraceView;
const t = fromAccount(view);

describe("an address read in part", () => {
  it("is followed: the answer is where the money went, not that the trace stopped", () => {
    const note = busyStartNote(t)!;
    expect(note.stopped).toBe(false);
    expect(stoppedAtStart(t, note)).toBe(false);
    expect(storyAnswer(t).short).not.toMatch(/not followed|could not go/);
  });

  it("says what was read and why it is enough, in the note, the accounting and the report", () => {
    const line = readInPart(t, view.report.seed_to.value)!;
    expect(line).toBe(
      "It has more movements than this trace reads of one address, so its first 2,188 were read, up to 2026-12-23: the traced money had left again by then, all but a part smaller than any branch this trace follows, so what came later does not change where it went.",
    );
    expect(busyStartNote(t)!.means).toContain(line);
    expect(readInPartLines(t)).toHaveLength(1);
    expect(JSON.stringify(traceBlocks(view, {}), (_, v) => (typeof v === "bigint" ? String(v) : v))).toContain(line);
  });

  it("gives each coin read in part at one address its own count and date, and names it", () => {
    const two = structuredClone(view);
    const usdt = two.report.read_in_part![0]!;
    two.report.read_in_part!.push({ ...usdt, asset: { ...usdt.asset, symbol: "USDC" }, movements: 1500, last_time: usdt.last_time + 86_400, left: "0" });
    const [a, b] = readInPartLines(fromAccount(two));
    expect(a).toContain(`movements of ${usdt.asset.symbol} than`);
    expect(a).toContain("first 2,188 were read, up to 2026-12-23");
    expect(b).toContain("movements of USDC than");
    expect(b).toContain("first 1,500 were read, up to 2026-12-24");
    expect(b).not.toContain("all but a part");
    expect(readInPart(fromAccount(two), usdt.address.value)).toContain("1,500");
  });

  it("says nothing of an address read whole", () => {
    const other = fromAccount(sdny as unknown as AccountTraceView);
    expect(readInPartLines(other)).toEqual([]);
    expect(readInPart(t, "TELBscu83e2rfGofyZrp5P7MY7bnNjM3oj")).toBeNull();
  });
});
