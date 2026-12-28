import { afterEach, describe, expect, it, vi } from "vitest";
import { mockCall } from "./mock";
import type { PackView } from "./types";

afterEach(() => vi.unstubAllGlobals());

describe("the demo's look-up", () => {
  it("refuses an id one character short or long, as the app does, and opens what has an address's form", async () => {
    vi.stubGlobal("window", { location: { search: "?mock=1", hash: "" } });
    const id = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
    await expect(mockCall("resolve", { query: id })).resolves.toMatchObject({ kind: "transaction", chain: "bitcoin" });
    for (const q of [id.slice(1), `${id}0`, `0x${id.slice(1)}`]) await expect(mockCall("resolve", { query: q })).rejects.toMatchObject({ kind: "invalid_input" });
    for (const q of ["bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq", "1HQ3Go3ggs8pFnXuHVHRytPCq5fGG8Hbhx", "3EYkxQSUv2KcuRTnHQA9tNuG7S2pKcdNxB"])
      await expect(mockCall("resolve", { query: q })).resolves.toMatchObject({ kind: "address", address: q });
  });
});

it("the demo's label look-up names an address as the recorded trace does", async () => {
  vi.stubGlobal("window", { location: { search: "?mock=1", hash: "" } });
  const at = (address: string) => mockCall("label_lookup", { chain: "tron", address });
  await expect(at("TKmyTRdBaKXviN5MCJHD7nvfmoSTQ6zzmS")).resolves.toMatchObject([{ entity: "Binance", category: "exchange", confidence: "medium", pack: expect.stringMatching(/^court-[0-9a-f]{8}$/) }]);
  await expect(at("TJRabPrwbZy45sbavfcjinPJC18kjpRTv8")).resolves.toEqual([]);
});

describe("the demo's label file", () => {
  it("has the state the address asks for, and answers the switch and the button", async () => {
    vi.stubGlobal("window", { location: { search: "?mock=1&labels=first", hash: "" } });
    await expect(mockCall("label_update_status", {})).resolves.toMatchObject({ to_say: true, in_use: null });
    const packs = (await mockCall("label_packs", {})) as PackView[];
    expect(packs.every((p) => p.origin === "built-in")).toBe(true);
    await expect(mockCall("settings_label_updates", { automatic: false })).resolves.toMatchObject({ automatic: false, next_look: null, to_say: false });
    // Nothing is asked of GitHub: never "new labels were fetched".
    await expect(mockCall("label_update_now", {})).resolves.toMatchObject({ last_look: { outcome: "no_newer" }, next_look: null });
  });
});
