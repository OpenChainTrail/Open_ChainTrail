import { describe, expect, it } from "vitest";
import { asksBeforeRetrace, foldSummary, RETRACE_ASK } from "./formFold";
import { runningText, shownAgainNote, waitNote } from "./formFold";

describe("folded trace form", () => {
  it("says the direction, the seed, what was paid and the chain", () => {
    const s = foldSummary({
      chain: "Tron",
      direction: "forward",
      id: "06c0bb000000000000000000000000000000000000000000000000000000abcd",
      to: "THQKidZh0000000000000000000AmpaUE",
      amount: "2,000 USDT",
    });
    expect(s).toMatch(/^Forward from 06c0bb/);
    expect(s).toContain("2,000 USDT paid to THQKidZh");
    expect(s.endsWith("· Tron")).toBe(true);
  });
  it("names the output on Bitcoin and the backward direction", () => {
    const s = foldSummary({ chain: "Bitcoin", direction: "backward", id: "ab".repeat(32), vout: 1 });
    expect(s).toMatch(/^Backward from abab/);
    expect(s).toContain("output 1");
  });
});

describe("the folded line over a result", () => {
  it("says the result's own direction and start, where the demo answers an id with another trace", async () => {
    const { factsOfResult } = await import("./formFold");
    const asked = { chain: "Bitcoin", direction: "forward" as const, id: "ab".repeat(32), vout: 1 };
    const said = foldSummary(factsOfResult(asked, { direction: "backward", start: { vout: 0, address: null } }));
    expect(said).toMatch(/^Backward from abab/);
    expect(said).toContain("output 0");
    const paid = factsOfResult({ chain: "Tron", direction: "forward", id: "cd".repeat(32), to: "TOldAddress000000000000000000000001" }, { direction: "forward", start: { vout: null, address: "TNewAddress000000000000000000000002" } });
    expect(paid.to).toBe("TNewAddress000000000000000000000002");
    // Nothing is added that the request did not name.
    expect(factsOfResult({ chain: "Bitcoin", direction: "forward", id: "ab".repeat(32) }, { direction: "forward", start: { vout: 3, address: "bc1q" } })).toEqual({ chain: "Bitcoin", direction: "forward", id: "ab".repeat(32), to: undefined, vout: undefined });
  });
});

describe("a trace shown again", () => {
  it("says when it was traced and that nothing was read again", () => {
    const at = Date.UTC(2026, 11, 18, 15, 12) / 1000;
    const same = shownAgainNote(at, new Date(at * 1000 + 60_000));
    // In UTC, as every other time in the app.
    expect(same).toMatch(/^Shown as traced at 15:12 UTC\./);
    expect(same).toContain("Nothing was read again");
    expect(shownAgainNote(at, new Date(at * 1000 + 3 * 86_400_000))).toMatch(/^Shown as traced at 2026-12-18 15:12 UTC\./);
  });
});

describe("a trace link opened without a click here", () => {
  it("asks before reading anything unless it was asked for in this window just now, is still held, or is the demo's", () => {
    // A new window, a reload, the history, a pasted link: asked first.
    expect(asksBeforeRetrace(false, false, false)).toBe(true);
    // A "Trace…" link pressed here, a result still held, the demo's recorded traces: no question.
    expect(asksBeforeRetrace(true, false, false)).toBe(false);
    expect(asksBeforeRetrace(false, true, false)).toBe(false);
    expect(asksBeforeRetrace(false, false, true)).toBe(false);
    expect(RETRACE_ASK).toContain("Nothing has been read yet");
    expect(RETRACE_ASK).toContain("pressing Trace sends the trace's lookups");
  });
});

describe("a running trace", () => {
  it("says roughly how long to expect, without a promise, and that the page can be left", () => {
    for (const c of ["bitcoin", "ethereum", "rollup", "tron"] as const) {
      const n = waitNote(c);
      expect(n).toMatch(/Most|often/);
      expect(n).toContain("takes longer");
      expect(n).toContain("the trace goes on");
    }
    expect(waitNote("tron")).toContain("a few minutes");
  });
});

describe("runningText", () => {
  it("says what the trace waits on before the first count, without the word budget", () => {
    const first = runningText("account", { read: 0, waiting: 1, leads: 0 }, 60);
    expect(first).toMatch(/^Reading the first address's history/);
    expect(first).toMatch(/a minute or more/);
    expect(runningText("account", null, 60)).toBe(first);
    expect(runningText("bitcoin", null, 2000)).toMatch(/^Reading the first transaction/);
    for (const t of [first, runningText("bitcoin", { read: 5, waiting: 2, leads: 1 }, 2000)]) expect(t).not.toMatch(/budget|queued/);
  });

  it("names the limit as the form names it", () => {
    expect(runningText("account", { read: 3, waiting: 2, leads: 1 }, 60)).toBe(
      "3 addresses read (it stops at 60, the “Max addresses” limit), 2 more waiting, 1 lead so far.",
    );
    expect(runningText("account", { read: 1, waiting: 0, leads: 0 }, 60)).toBe(
      "1 address read (it stops at 60, the “Max addresses” limit), none waiting, 0 leads so far.",
    );
    expect(runningText("bitcoin", { read: 1200, waiting: 1, leads: 3 }, 2000)).toBe(
      "1,200 transactions read (it stops at 2,000, the “Max transactions to fetch” limit, unless a long chain of payments turns up), 1 branch waiting, 3 leads so far.",
    );
    expect(runningText("bitcoin", { read: 1, waiting: 0, leads: 0 }, 2000)).toMatch(/^1 transaction read .* no branch waiting/);
  });

  it("never says a trace stops at a number it is already past", () => {
    const at = (budget: number, chain: number, on_chain: boolean) =>
      runningText("bitcoin", { read: 207, waiting: 191, leads: 12, toRead: { budget, chain, on_chain } }, 100);
    expect(at(0, 143, true)).toBe(
      "207 transactions read, at most 143 more (the “Max transactions to fetch” limit of 100 is reached; only the long chain of payments goes on), 191 branches waiting, 12 leads so far.",
    );
    expect(at(20, 123, true)).toContain("at most 143 more");
    expect(at(0, 0, false)).toContain("it is finishing");
    for (const t of [at(0, 143, true), at(20, 123, true), at(0, 0, false)]) expect(t).not.toMatch(/stops at/);
  });
});

describe("the note under a running trace", () => {
  it("stops saying how long most traces take once this one has taken longer", () => {
    expect(waitNote("bitcoin", 5_000)).toContain("under a minute");
    expect(waitNote("bitcoin", 61_000)).not.toContain("under a minute");
    expect(waitNote("bitcoin", 61_000)).toContain("longer than most");
    expect(waitNote("tron", 200_000)).toContain("a few minutes");
  });
});

describe("the form opened again with Edit", () => {
  it("shows the settings the answer on screen was made with", async () => {
    const { factsOfResult, formAsTraced } = await import("./formFold");
    // The demo shows a recorded trace for any id: asked forward from output 1, shown backward from output 0.
    const form = { txid: "ab".repeat(32), vout: "1", to: "", direction: "forward" as const, maxHops: "3" };
    const facts = factsOfResult({ chain: "Bitcoin", direction: "forward", id: form.txid, to: null, vout: 1 }, { direction: "backward", start: { vout: 0, address: null } });
    expect(formAsTraced(form, facts)).toEqual({ ...form, direction: "backward", vout: "0" });
    // An account form has no output; its recipient is the result's own.
    const account = { hash: "cd".repeat(32), to: "TOld", direction: "forward" as const };
    expect(formAsTraced(account, { chain: "Tron", direction: "forward", id: account.hash, to: "TNew" })).toEqual({ ...account, to: "TNew" });
    // A result made for its request changes nothing.
    expect(formAsTraced(form, { chain: "Bitcoin", direction: "forward", id: form.txid, to: null, vout: 1 })).toEqual(form);
  });
});
