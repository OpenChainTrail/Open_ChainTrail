import { beforeEach, describe, expect, it } from "vitest";
import { RECENT_MAX, addRecent, clearRecent, formatAgo, loadRecent, recentEntry, withRecent } from "./recent";
import { href } from "./route";

describe("recent items", () => {
  beforeEach(() => {
    const m = new Map<string, string>();
    globalThis.localStorage = {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    } as Storage;
    globalThis.window ??= globalThis as unknown as Window & typeof globalThis;
    (globalThis.window as { dispatchEvent?: unknown }).dispatchEvent ??= () => true;
  });

  it("lists addresses, transactions and traces with their chain, not other pages", () => {
    expect(recentEntry({ page: "home" })).toBeNull();
    expect(recentEntry({ page: "cases" })).toBeNull();
    expect(recentEntry({ page: "trace", params: null })).toBeNull();
    expect(recentEntry({ page: "address", address: "bc1qxyz" })).toMatchObject({ kind: "address", chain: "bitcoin" });
    expect(recentEntry({ page: "atx", chain: "tron", hash: "abc" })).toMatchObject({ kind: "transaction", chain: "tron" });
    const t = recentEntry({ page: "trace", params: { txid: "a".repeat(64), vout: 1, direction: "forward", run: true } });
    expect(t).toMatchObject({ kind: "trace", chain: "bitcoin" });
    // Reopened with the settings filled in, not run again on its own.
    expect(t!.href).not.toContain("run=");
    expect(t!.label).toMatch(/^Forward from aaaaaaaa…aaaaaa:1$/);
  });

  it("keeps one entry per link, newest first, at most RECENT_MAX", () => {
    let list = [] as ReturnType<typeof loadRecent>;
    for (let i = 0; i < RECENT_MAX + 3; i++)
      list = withRecent(list, { href: `#/tx/${i}`, kind: "transaction", chain: "bitcoin", label: `${i}`, at: i });
    expect(list).toHaveLength(RECENT_MAX);
    expect(list[0]!.label).toBe(String(RECENT_MAX + 2));
    list = withRecent(list, { href: "#/tx/5", kind: "transaction", chain: "bitcoin", label: "5", at: 99 });
    expect(list[0]!.href).toBe("#/tx/5");
    expect(list.filter((r) => r.href === "#/tx/5")).toHaveLength(1);
  });

  it("lists the same trace once, however its link was written", () => {
    const a = { href: "#/trace?txid=ab&dir=forward&hops=3", kind: "trace" as const, chain: "bitcoin" as const, label: "Forward from ab:1", at: 1 };
    const b = { ...a, href: "#/trace?txid=ab&hops=3&dir=forward", at: 2 };
    expect(withRecent([a], b)).toEqual([b]);
    // A stored list with a repeat keeps the newest only.
    localStorage.setItem("chaintrail-recent", JSON.stringify([b, a]));
    expect(loadRecent()).toEqual([b]);
  });

  it("stores, ignores damaged entries and clears", () => {
    addRecent({ href: "#/address/x", kind: "address", chain: "bitcoin", label: "x" });
    expect(loadRecent().map((r) => r.href)).toEqual(["#/address/x"]);
    localStorage.setItem("chaintrail-recent", JSON.stringify([{ href: "javascript:alert(1)", kind: "address", label: "x", at: 1, chain: null }, 7]));
    expect(loadRecent()).toEqual([]);
    localStorage.setItem("chaintrail-recent", "not json");
    expect(loadRecent()).toEqual([]);
    addRecent({ href: "#/tx/y", kind: "transaction", chain: "bitcoin", label: "y" });
    clearRecent();
    expect(loadRecent()).toEqual([]);
  });

  it("says how long ago", () => {
    const now = 1_000_000_000_000;
    expect(formatAgo(now - 5_000, now)).toBe("just now");
    expect(formatAgo(now - 5 * 60_000, now)).toBe("5 min ago");
    expect(formatAgo(now - 3 * 3_600_000, now)).toBe("3 h ago");
    expect(formatAgo(now - 30 * 3_600_000, now)).toBe("yesterday");
    expect(formatAgo(Date.UTC(2026, 11, 1, 23, 30), Date.UTC(2026, 11, 19))).toBe("2026-12-01");
  });
});

describe("a deleted case", () => {
  it("leaves the list with its traces, and nothing else does", async () => {
    const { forgetRecentCase } = await import("./recent");
    clearRecent();
    const saved = (id: string, trace: string, label: string) => addRecent({ kind: "saved trace", chain: null, href: href({ page: "ctrace", id, trace }), label });
    saved("c1", "t1", "One, in Case one");
    saved("c1", "t2", "Two, in Case one");
    saved("c12", "t1", "Another case's");
    addRecent(recentEntry({ page: "address", address: "bc1qxyz" })!);
    forgetRecentCase("c1", "t1");
    expect(loadRecent().map((r) => r.label)).toEqual(["bc1qxyz", "Another case's", "Two, in Case one"]);
    forgetRecentCase("c1");
    expect(loadRecent()).toHaveLength(2);
    expect(JSON.stringify(loadRecent())).not.toContain("Case one");
  });
});
