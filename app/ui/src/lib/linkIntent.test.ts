import { describe, expect, it } from "vitest";
import { INTENT_MS, askedHere, forgetIntent, noteIntent } from "./linkIntent";

describe("whether a trace link was asked for in this window just now", () => {
  const link = "#/trace?chain=tron&hash=ab&to=T1&more=ab~T2&run=1";

  it("is asked for right after its click, in either spelling, and not for long", () => {
    forgetIntent();
    expect(askedHere(link, 1000)).toBe(false);
    noteIntent(link, 1000);
    expect(askedHere(link, 1000)).toBe(true);
    expect(askedHere(link.replace("~", "%7E"), 1500)).toBe(true);
    expect(askedHere(link, 1000 + INTENT_MS)).toBe(true);
    expect(askedHere(link, 1001 + INTENT_MS)).toBe(false);
  });

  it("is not asked for when another link was clicked, or none (a new window, a reload)", () => {
    forgetIntent();
    noteIntent("#/trace?txid=cd&run=1", 1000);
    expect(askedHere(link, 1001)).toBe(false);
    forgetIntent();
    expect(askedHere(link, 1001)).toBe(false);
  });
});
