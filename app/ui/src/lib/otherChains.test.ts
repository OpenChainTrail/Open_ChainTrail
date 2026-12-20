// "Not found" on one chain, offered on the others (ADR-0089).
import { describe, expect, it } from "vitest";
import { chainList, lookupHosts, otherChains } from "./otherChains";
import { allHosts } from "./privacy";

const HEX = "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23";

describe("the other chains an id may be on", () => {
  it("are the chains whose ids have its shape, the one asked left out", () => {
    expect(otherChains(HEX, "bitcoin")).toEqual(["tron"]);
    expect(otherChains(` ${HEX} `, "tron")).toEqual(["bitcoin"]);
    expect(otherChains(`0x${HEX}`, "ethereum")).toEqual(["arbitrum", "base", "optimism"]);
    expect(otherChains(`0x${HEX}`, "base")).toEqual(["ethereum", "arbitrum", "optimism"]);
    expect(otherChains("not an id", "bitcoin")).toEqual([]);
    expect(otherChains(HEX.slice(1), "bitcoin")).toEqual([]);
  });

  it("names the hosts a lookup tells, from the one list of who sees what", () => {
    const tron = lookupHosts(["tron"]);
    expect(tron.length).toBeGreaterThan(0);
    for (const h of tron) expect(allHosts()).toContain(h);
    expect(lookupHosts(["bitcoin"])).not.toEqual(tron);
    expect(chainList(["tron"])).toBe("Tron");
    expect(chainList(["arbitrum", "base", "optimism"])).toBe("Arbitrum One, Base and OP Mainnet");
  });
});
