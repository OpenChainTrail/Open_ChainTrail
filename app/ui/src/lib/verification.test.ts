import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import {
  STOPPED_AFTER,
  STOPPED_GAP,
  laterCheck,
  REMADE_SAME,
  checkingText,
  keysAskedFor,
  notRemadeText,
  tallies,
  verdict,
  verifyLeftText,
  bandText,
  beforeCheck,
  sinceReport,
  shortCheck,
  whyThisLong,
  findingGroups,
  verifyProgressText,
  verifySpoken,
} from "./verification";

const zero = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
const base: Verification = {
  chain: "bitcoin",
  sources: ["mempool.space", "blockstream.info"],
  verified_at: 1_796_000_000,
  trace_tip: 978_248,
  transactions: { ...zero, checked: 27, proved: 27 },
  spends: zero,
  addresses: { ...zero, checked: 1, agreed: 1 },
  findings: [],
  gaps: [],
};

describe("the verdict of a verification", () => {
  it("passes only with nothing wrong, unverified or unchecked", () => {
    expect(verdict(base).kind).toBe("passed");
    expect(verdict({ ...base, findings: [{ severity: "note", subject: "x:0", detail: "spent since" }] }).kind).toBe("passed");
    expect(verdict({ ...base, gaps: ["activity counts"] }).kind).toBe("incomplete");
    expect(verdict({ ...base, gaps: ["g"], findings: [{ severity: "unverified", subject: "t", detail: "d" }] }).kind).toBe("unverified");
    const wrong = verdict({
      ...base,
      gaps: ["g"],
      findings: [
        { severity: "unverified", subject: "t", detail: "d" },
        { severity: "mismatch", subject: "t", detail: "d" },
      ],
    });
    expect(wrong.kind).toBe("wrong");
    expect(wrong.text).toContain("Do not rely on this trace");
  });

  it("says a pass of the answer's check as the facts behind the answer, never as the full check (ADR-0093)", () => {
    const quick: Verification = { ...base, chain: "tron", scope: "answer" };
    const v = verdict(quick);
    expect(v.kind).toBe("answer");
    expect(v.title).toBe("Two sources agree on the facts behind the answer");
    expect(v.text).toContain("The other facts the trace read were not compared.");
    expect(v.title).not.toMatch(/every fact|verified/i);
    // Its wrong fact, its unverified fact and its gap say they come from that check.
    const wrong = verdict({ ...quick, findings: [{ severity: "mismatch", subject: "t", detail: "d" }] });
    expect(wrong.kind).toBe("wrong");
    expect(wrong.title).toBe("The sources differ on 1 fact behind the answer");
    expect(verdict({ ...quick, gaps: ["g"] }).text).toContain("The other facts the trace read were not compared.");
    expect(verdict({ ...quick, findings: [{ severity: "unverified", subject: "t", detail: "d" }] }).text).toContain("The other facts the trace read were not compared.");
    // The full check is never said as the answer's.
    expect(verdict({ ...base, scope: "all" }).kind).toBe("passed");
  });

  it("never passes a saved result its facts do not give, and says where it differs (ADR-0088 part B)", () => {
    const differs = verdict({ ...base, remade: { outcome: "differs", at: "its leads (the 1st: amount)" } });
    expect(differs.kind).toBe("differs");
    expect(differs.title).toBe("Its result is not the one its facts give");
    expect(differs.text).toContain("(first in its leads (the 1st: amount))");
    expect(differs.text).toContain("do not rely on it");
    expect(verifySpoken({ ...base, remade: { outcome: "differs", at: "x" } })).toContain("Do not rely on this trace.");
    // A wrong fact is said first.
    expect(verdict({ ...base, remade: { outcome: "differs", at: "x" }, findings: [{ severity: "mismatch", subject: "t", detail: "d" }] }).kind).toBe("wrong");
    // Made again and the same: a pass that says so; not made again: a pass, and why not.
    const same = verdict({ ...base, remade: { outcome: "same" } });
    expect(same.kind).toBe("passed");
    expect(same.text).toContain(REMADE_SAME);
    const not = { ...base, remade: { outcome: "not_remade" as const, why: "it was made by OpenChainTrail 0.4.0" } };
    expect(verdict(not).kind).toBe("passed");
    expect(notRemadeText(not)).toBe("Its result was not made again from these facts: it was made by OpenChainTrail 0.4.0. The result shown is the saved one.");
    expect(notRemadeText(base)).toBeNull();
  });

  it("passes a trace whose address received a payment after it was read, and says so (ADR-0088)", () => {
    const later = {
      ...base,
      findings: [
        {
          severity: "note" as const,
          subject: "THQ",
          detail:
            "A movement arrived after the trace read this address: its history of TR7 holds every movement up to block 89020560, and Tronscan lists this one later: token X → THQ 3000000000 in c5e9 (block 89020582). It is not part of what the trace used, so not a wrong fact; a new trace would include it",
        },
      ],
    };
    const d = verdict(later);
    expect(d.kind).toBe("passed");
    expect(d.text).toContain("arrived after the trace read their address");
    expect(d.text).not.toMatch(/Do not rely/);
    expect(verdict(base).text).not.toContain("arrived after");
  });

  it("says how each kind of fact was checked, leaving out kinds the trace did not read", () => {
    const t = tallies(base);
    expect(t.map((x) => x.label)).toEqual(["Transactions", "Addresses (activity, contract or not)"]);
    expect(t[0]!.text).toBe("27 compared: 27 proved from the chain's own data");
  });
});

describe("a check the person stopped", () => {
  it("is said as stopped, never as a check that found nothing wrong", () => {
    const v = verdict({ ...base, gaps: ["stopped by the user after 12 of 664 transactions, spend lists and addresses"] });
    expect(v.kind).toBe("incomplete");
    expect(v.title).toBe("The check was stopped before it finished");
    expect(v.title).not.toContain("No wrong fact");
  });
});

describe("which check stands when another ends", () => {
  const right = (over: Partial<Verification> = {}): Verification => ({ ...base, addresses: zero, transactions: { checked: 3, proved: 3, agreed: 0, mismatched: 0, unverified: 0 }, findings: [], gaps: [], ...over });
  const stopped = right({ gaps: [`${STOPPED_GAP} after 3 of 40 transactions`] });
  const wrong = { severity: "mismatch", subject: "x", detail: "y" } as Verification["findings"][number];

  it("the later one, but never a stopped one that found nothing wrong", () => {
    const quick = right({ scope: "answer" });
    const full = right({ verified_at: 2 });
    expect(laterCheck(null, stopped)).toBe(stopped);
    expect(laterCheck(quick, full)).toBe(full);
    expect(laterCheck(full, quick)).toBe(full);
    const kept = laterCheck(quick, stopped);
    expect(verdict(kept).kind).toBe("answer");
    expect(kept.notes).toEqual([STOPPED_AFTER]);
    expect(laterCheck(kept, stopped)).toBe(kept);
    expect(laterCheck(stopped, quick)).toBe(quick);
    // The payment alone says less than either, and is never said as either.
    const payment = right({ scope: "payment" });
    expect(verdict(payment)).toMatchObject({ kind: "payment", title: "Two sources agree on the payment and the address paid" });
    expect(verdict(payment).text).toContain("The way the money went from there was not compared");
    expect([laterCheck(quick, payment), laterCheck(full, payment), laterCheck(payment, quick)]).toEqual([quick, full, quick]);
    expect(sinceReport(payment)).toBeNull();
    // A wrong fact found before the stop is always shown.
    const found = right({ gaps: stopped.gaps, findings: [wrong] });
    expect(laterCheck(full, found)).toBe(found);
    // An earlier check that confirmed nothing is no result to keep.
    expect(laterCheck(right({ transactions: { ...full.transactions, proved: 0 } }), stopped)).toBe(stopped);
  });
});

describe("the keys a verification's gaps ask for", () => {
  const eth: Verification = { ...base, chain: "ethereum", sources: ["ethereum-rpc.publicnode.com"] };
  it("offers Infura when an Ethereum check ran without it (the server's own gap text)", () => {
    const gap =
      "Ethereum facts are checked against Infura, which needs your free Infura key (add it in Settings): without it only the free public node checks them, which keeps receipts for about a week and sees no internal transfers or whole histories";
    expect(keysAskedFor({ ...eth, gaps: [gap] })).toEqual(["Infura"]);
  });

  it("offers Alchemy for traces read before it became Ethereum's reader, and both when both are asked for", () => {
    const alchemy = "activity counts: not checked (needs an Alchemy key: the free public node cannot list or count them)";
    expect(keysAskedFor({ ...eth, gaps: [alchemy] })).toEqual(["Alchemy"]);
    const arrivals = "bridge arrivals on Base: not checked (needs your Infura key, which checks them on Infura's node for that chain)";
    expect(keysAskedFor({ ...eth, gaps: [alchemy, arrivals] })).toEqual(["Infura", "Alchemy"]);
  });

  it("offers nothing no gap asks for, and nothing off the EVM chains", () => {
    expect(keysAskedFor({ ...eth, gaps: ["whole histories not checked (no other source could list them)"] })).toEqual([]);
    expect(keysAskedFor({ ...base, gaps: ["needs an Alchemy key"] })).toEqual([]);
  });
});

describe("the progress of a facts check", () => {
  it("counts facts and says what it checks now", () => {
    expect(verifyProgressText({ txs_examined: 12, pending: 28, leads: 0 })).toBe("12 of 40 checked");
    expect(verifyProgressText({ txs_examined: 1, pending: 1, leads: 0, checking: "addresses" })).toBe(
      "1 of 2 checked; checking an address",
    );
    expect(verifyProgressText({ txs_examined: 1_200, pending: 3, leads: 0, checking: "histories" })).toBe(
      "1,200 of 1,203 checked; checking whole address histories",
    );
  });
  it("says how many facts there are before the first is checked", () => {
    expect(verifyProgressText({ txs_examined: 0, pending: 8, leads: 0, checking: "transactions" })).toBe(
      "8 facts to check; checking transactions",
    );
    expect(verifyProgressText({ txs_examined: 0, pending: 1, leads: 0 })).toBe("1 fact to check");
  });
  it("estimates the time left from the check's own pace, and only then", () => {
    // 3 facts in 30 s, 6 left: about a minute.
    expect(verifyLeftText({ txs_examined: 3, pending: 6, leads: 0 }, 30_000)).toBe("about a minute left");
    expect(verifyLeftText({ txs_examined: 2, pending: 7, leads: 0 }, 20_000)).toBe("about a minute left");
    expect(verifyLeftText({ txs_examined: 1, pending: 1, leads: 0 }, 2_000)).toBe("a few seconds left");
    expect(verifyLeftText({ txs_examined: 4, pending: 4, leads: 0 }, 40_000)).toBe("about 40 seconds left");
    expect(verifyLeftText({ txs_examined: 10, pending: 90, leads: 0 }, 60_000)).toBe("5 to 15 minutes left");
    expect(verifyLeftText({ txs_examined: 1, pending: 500, leads: 0 }, 60_000)).toBe("more than 45 minutes left");
    // No pace yet, or nothing left: no estimate.
    expect(verifyLeftText({ txs_examined: 0, pending: 8, leads: 0 }, 5_000)).toBeNull();
    expect(verifyLeftText({ txs_examined: 8, pending: 0, leads: 0 }, 5_000)).toBeNull();
    // The service's own reckoning wins (ADR-0093): a long count weighs as its requests.
    expect(verifyLeftText({ txs_examined: 40, pending: 10, leads: 0, seconds_left: 300 }, 10_000)).toBe("5 to 15 minutes left");
    expect(verifyLeftText({ txs_examined: 40, pending: 0, leads: 0, seconds_left: 3 }, 10_000)).toBeNull();
    expect(verifyLeftText({ txs_examined: 3, pending: 6, leads: 0, seconds_left: null }, 30_000)).toBe("about a minute left");
  });
  it("says what it waits for in place of the time left", () => {
    const p = { txs_examined: 12, pending: 28, leads: 0, checking: "addresses" as const, seconds_left: 90, waiting: { source: "TronGrid", seconds: 71 } };
    expect(verifyProgressText(p)).toBe("12 of 40 checked; waiting for TronGrid to answer, 1 min");
    expect(verifyLeftText(p, 60_000)).toBeNull();
    expect(verifyProgressText({ ...p, waiting: { source: "TronGrid", seconds: 14 } })).toContain("to answer, 14 s");
    expect(verifyLeftText({ ...p, waiting: null }, 60_000)).toBe("about 2 minutes left");
  });
  it("says the second try, with its time, when no fact is left for the first time", () => {
    const p = { txs_examined: 40, pending: 0, leads: 0, checking: "second_try" as const, seconds_left: 40 };
    expect(verifyProgressText(p)).toBe("40 of 40 checked; asking again what was not answered the first time");
    expect(verifyLeftText(p, 60_000)).toBe("about 40 seconds left");
  });
  it("says how long a check takes before it starts, never less than the numbers", () => {
    const m = 60;
    expect(bandText({ low: 5, high: 20 })).toBe("under a minute");
    expect(bandText({ low: 20, high: 70 })).toBe("up to 2 minutes");
    expect(bandText({ low: 70, high: 170 })).toBe("1 to 3 minutes");
    expect(bandText({ low: 13 * m, high: 32 * m })).toBe("10 to 40 minutes");
    expect(bandText({ low: 40 * m, high: 100 * m })).toBe("40 minutes to 2 hours");
    expect(bandText({ low: 70 * m, high: 170 * m })).toBe("1 to 3 hours");
  });
  it("offers the check of the answer's facts only before a long check", () => {
    const answer = { low: 10, high: 30 };
    const with_keys = null;
    expect(beforeCheck({ all: { low: 300, high: 700 }, answer, payment: null, with_keys })).toEqual({ all: "Asking a second source about every fact takes 5 to 15 minutes.", answer: "under a minute", payment: null, keys: null });
    expect(beforeCheck({ all: { low: 30, high: 70 }, answer, payment: null, with_keys }).answer).toBeNull();
    expect(beforeCheck({ all: { low: 300, high: 700 }, answer: null, payment: null, with_keys }).answer).toBeNull();
    // A long Tron check without the two free keys says what they would make of it.
    expect(beforeCheck({ all: { low: 584, high: 1636 }, answer: null, payment: null, with_keys: { low: 234, high: 701 } }, "tron").keys).toBe("With the free TronGrid and Alchemy keys: 3 to 15 minutes.");
    // A Tron check says before it starts that a busy wallet can make it long; the others do not.
    expect(beforeCheck({ all: { low: 60, high: 180 }, answer: null, payment: null, with_keys }, "tron").all).toBe("Asking a second source about every fact takes 1 to 3 minutes. A busy Tron wallet can make it much longer, up to about an hour.");
    expect(beforeCheck({ all: { low: 60, high: 180 }, answer: null, payment: null, with_keys }, "bitcoin").all).not.toMatch(/longer/);
  });
  it("offers the payment alone where even the answer's facts take minutes, and says a long time once", () => {
    const busy = { all: { low: 834, high: 2501 }, answer: { low: 499, high: 1498 }, payment: { low: 14, high: 42 }, with_keys: null };
    expect(beforeCheck(busy, "tron")).toEqual({ all: "Asking a second source about every fact takes 10 to 50 minutes.", answer: "8 to 25 minutes", payment: "under a minute", keys: null });
    expect(shortCheck(busy)).toEqual({ scope: "payment", time: busy.payment });
    expect(shortCheck({ ...busy, payment: null })?.scope).toBe("answer");
    expect(shortCheck({ ...busy, payment: null, answer: null })).toBeNull();
  });
  it("explains why a check is slow without a time of its own", () => {
    for (const c of ["bitcoin", "tron", "ethereum"] as const) expect(whyThisLong(c)).not.toMatch(/minute|hour|second try|quick/);
  });
  it("has words for every kind of fact", () => {
    for (const s of ["transactions", "spends", "addresses", "balances", "histories"] as const)
      expect(checkingText(s)).toMatch(/^checking /);
    expect(checkingText(null)).toBeNull();
  });
});

describe("what a screen reader hears when Check secondary source ends", () => {
  it("is the verdict's title in one sentence, with the warning when a fact is wrong", () => {
    expect(verifySpoken(base)).toBe("Check secondary source finished: Two sources agree on every fact.");
    expect(verifySpoken({ ...base, gaps: ["g"] })).toBe("Check secondary source finished: Two sources agree on everything that could be compared.");
    const wrong = verifySpoken({ ...base, findings: [{ severity: "mismatch", subject: "t", detail: "d" }] });
    expect(wrong).toBe("Check secondary source finished: The sources differ on 1 fact the trace used. Do not rely on this trace.");
  });
});

describe("findings that say the same thing", () => {
  it("are said once by reason, with their count; a wrong fact is never grouped", () => {
    const finding = (severity: "mismatch" | "unverified" | "note", subject: string, detail: string) => ({ severity, subject, detail });
    const v = {
      findings: [
        finding("unverified", "aa11", "no source sees its internal transfers (internal TCFNp179aaaaaaaa → TAHEH1ojbbbbbbbb 186193144605); balance check: no source reads past balances"),
        finding("unverified", "bb22", "no source sees its internal transfers (internal TXyz1234cccccccc → TAHEH1ojbbbbbbbb 5); balance check: no source reads past balances"),
        finding("note", "cc33", "the address has 1,204 transactions now (the trace read 1,198)"),
        finding("mismatch", "dd44", "fee 21000 (source: 21001)"),
      ],
    } as unknown as Parameters<typeof findingGroups>[0];
    expect(findingGroups(v)).toEqual([
      { severity: "unverified", reason: "no source sees its internal transfers; balance check: no source reads past balances", count: 2 },
      { severity: "note", reason: "the address has … transactions now", count: 1 },
    ]);
  });
});

describe("when and where, for a check that confirmed nothing", () => {
  it("never says Compared where nothing was", async () => {
    const { whenAndWhere } = await import("./verification");
    const none: Verification = { ...base, transactions: zero, addresses: zero, gaps: ["the demo reads nothing"] };
    expect(verdict(none).kind).toBe("nothing");
    expect(whenAndWhere(none)).toMatch(/^Tried .* with mempool\.space, blockstream\.info\.$/);
    expect(whenAndWhere(base)).toMatch(/^Compared /);
  });

  it("advises another run only where one can help: never in the demo", () => {
    const none: Verification = { ...base, transactions: zero, addresses: zero, gaps: ["the demo reads nothing"] };
    expect(verdict(none, false).text).toContain("Try again later");
    expect(verdict(none, true).text).not.toMatch(/again/);
    expect(verdict(none, true).text).toContain("The demo");
  });
});
