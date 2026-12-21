import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import {
  REMADE_SAME,
  checkingText,
  keysAskedFor,
  notRemadeText,
  tallies,
  verdict,
  verifyLeftText,
  verifyPace,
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

  it("says a quick check's pass as the facts behind the answer, never as the full check (ADR-0093)", () => {
    const quick: Verification = { ...base, chain: "tron", scope: "answer" };
    const v = verdict(quick);
    expect(v.kind).toBe("answer");
    expect(v.title).toBe("The facts behind the answer: checked, none wrong");
    expect(v.text).toContain("Only the facts behind the answer were checked");
    expect(v.title).not.toMatch(/every fact|verified/i);
    // Its wrong fact, its unverified fact and its gap say they come from the quick check.
    const wrong = verdict({ ...quick, findings: [{ severity: "mismatch", subject: "t", detail: "d" }] });
    expect(wrong.kind).toBe("wrong");
    expect(wrong.title).toBe("1 fact behind the answer is wrong");
    expect(verdict({ ...quick, gaps: ["g"] }).text).toContain("Only the facts behind the answer");
    expect(verdict({ ...quick, findings: [{ severity: "unverified", subject: "t", detail: "d" }] }).text).toContain("Only the facts behind the answer");
    // The full check is never said as the quick one.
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
    const not = { ...base, remade: { outcome: "not_remade" as const, why: "it was made by ChainTrail 0.4.0" } };
    expect(verdict(not).kind).toBe("passed");
    expect(notRemadeText(not)).toBe("Its result was not made again from these facts: it was made by ChainTrail 0.4.0. The result shown is the saved one.");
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
    expect(t[0]!.text).toBe("27 checked: 27 proved from the chain's own data");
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
    // The pace is the chain's own: a Bitcoin check is never told "one to three seconds a transaction".
    expect(verifyPace("bitcoin")).toContain("a minute or two");
    expect(verifyPace("bitcoin")).not.toContain("Tron");
    expect(verifyPace("tron")).toContain("read once for all the transactions it holds");
    expect(verifyPace("tron")).toContain("can take half an hour");
    expect(verifyPace("ethereum")).not.toContain("half an hour");
    expect(verifyProgressText({ txs_examined: 1, pending: 1, leads: 0, checking: "addresses" })).toBe(
      "1 of 2 checked; checking an address: counting a busy address's activity can take a few minutes",
    );
    expect(verifyProgressText({ txs_examined: 1_200, pending: 3, leads: 0, checking: "histories" })).toBe(
      "1,200 of 1,203 checked; checking whole address histories",
    );
  });
  it("says how many facts there are before the first is checked (review 5, m2)", () => {
    expect(verifyProgressText({ txs_examined: 0, pending: 8, leads: 0, checking: "transactions" })).toBe(
      "8 facts to check; checking transactions",
    );
    expect(verifyProgressText({ txs_examined: 0, pending: 1, leads: 0 })).toBe("1 fact to check");
  });
  it("estimates the time left from the check's own pace, and only then", () => {
    // 3 facts in 30 s, 6 left: about a minute.
    expect(verifyLeftText({ txs_examined: 3, pending: 6, leads: 0 }, 30_000)).toBe("about a minute left at the pace so far");
    expect(verifyLeftText({ txs_examined: 2, pending: 7, leads: 0 }, 20_000)).toBe("about a minute left at the pace so far");
    expect(verifyLeftText({ txs_examined: 1, pending: 1, leads: 0 }, 2_000)).toBe("a few seconds left at the pace so far");
    expect(verifyLeftText({ txs_examined: 4, pending: 4, leads: 0 }, 40_000)).toBe("about 40 seconds left at the pace so far");
    expect(verifyLeftText({ txs_examined: 10, pending: 90, leads: 0 }, 60_000)).toBe("5 to 15 minutes left at the pace so far");
    expect(verifyLeftText({ txs_examined: 1, pending: 500, leads: 0 }, 60_000)).toBe("more than 45 minutes left at the pace so far");
    // No pace yet, or nothing left: no estimate.
    expect(verifyLeftText({ txs_examined: 0, pending: 8, leads: 0 }, 5_000)).toBeNull();
    expect(verifyLeftText({ txs_examined: 8, pending: 0, leads: 0 }, 5_000)).toBeNull();
    // The service's own reckoning wins (ADR-0093): a long count weighs as its requests.
    expect(verifyLeftText({ txs_examined: 40, pending: 10, leads: 0, seconds_left: 300 }, 10_000)).toBe("5 to 15 minutes left at the recent pace");
    expect(verifyLeftText({ txs_examined: 40, pending: 0, leads: 0, seconds_left: 3 }, 10_000)).toBeNull();
    expect(verifyLeftText({ txs_examined: 3, pending: 6, leads: 0, seconds_left: null }, 30_000)).toBe("about a minute left at the pace so far");
  });
  it("has words for every kind of fact", () => {
    for (const s of ["transactions", "spends", "addresses", "balances", "histories"] as const)
      expect(checkingText(s)).toMatch(/^checking /);
    expect(checkingText(null)).toBeNull();
  });
});

describe("what a screen reader hears when Verify facts ends (audit A11Y-7)", () => {
  it("is the verdict's title in one sentence, with the warning when a fact is wrong", () => {
    expect(verifySpoken(base)).toBe("Verify facts finished: Every fact this trace read was checked: none is wrong.");
    expect(verifySpoken({ ...base, gaps: ["g"] })).toBe("Verify facts finished: No wrong fact found, but not everything could be checked.");
    const wrong = verifySpoken({ ...base, findings: [{ severity: "mismatch", subject: "t", detail: "d" }] });
    expect(wrong).toBe("Verify facts finished: 1 fact the trace used is wrong. Do not rely on this trace.");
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
