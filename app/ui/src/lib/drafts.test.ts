import { beforeEach, describe, expect, it } from "vitest";
import { caseDrafts, dropDrafts, findingDraft, keepDraft, readDraft } from "./drafts";

function browserStorage(m: Map<string, string>, full = false): Storage {
  return {
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => {
      if (full) throw new Error("full");
      m.set(k, v);
    },
    removeItem: (k: string) => void m.delete(k),
    key: (i: number) => [...m.keys()][i] ?? null,
    get length() {
      return m.size;
    },
  } as Storage;
}

describe("text typed and not saved", () => {
  let held: Map<string, string>;
  beforeEach(() => {
    held = new Map();
    globalThis.localStorage = browserStorage(held);
  });

  it("is back until it is dropped", () => {
    keepDraft("a", { text: "I sent 2,000" });
    expect(readDraft("a")).toEqual({ text: "I sent 2,000" });
    keepDraft("a", null);
    expect(readDraft("a")).toBeNull();
    expect(held.size).toBe(0);
  });

  it("goes with its case, and other cases' stay", () => {
    keepDraft(findingDraft("c1"), { x: 1 });
    keepDraft(findingDraft("c10"), { x: 2 });
    held.set("chaintrail-recent", "[]");
    dropDrafts(caseDrafts("c1"));
    expect(readDraft(findingDraft("c1"))).toBeNull();
    expect(readDraft(findingDraft("c10"))).toEqual({ x: 2 });
    dropDrafts();
    expect([...held.keys()]).toEqual(["chaintrail-recent"]);
  });

  it("is held by the window where the browser keeps nothing", () => {
    globalThis.localStorage = browserStorage(held, true);
    keepDraft("a", "text");
    expect(readDraft("a")).toBe("text");
    dropDrafts();
    expect(readDraft("a")).toBeNull();
  });

  it("never holds a recovery phrase", () => {
    const phrase = "abandon ability able about above absent absorb abstract absurd abuse access accident";
    keepDraft("a", { fields: { title: "x", observation: `my words\n${phrase}` } });
    expect(held.size).toBe(0);
    expect(readDraft("a")).toBeNull();
  });

  it("reads a damaged one as none", () => {
    held.set("chaintrail-draft:a", "{oops");
    expect(readDraft("a")).toBeNull();
  });
});
