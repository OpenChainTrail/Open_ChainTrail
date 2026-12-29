import { describe, expect, it } from "vitest";
import {
  csvCell,
  distinctShortIds,
  extractId,
  formatShare,
  shortId,
  shortSeed,
} from "./format";

const TX = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";

describe("format edges", () => {
  it("formats negative shares and the 0.00% boundary", () => {
    expect(formatShare(-1n, 10_000n)).toBe("-0.01%");
    expect(formatShare(-1n, 100_000n)).toBe("-<0.01%");
  });

  it("distinguishes ids in two groups and keeps duplicate ids consistent", () => {
    const a = "0x1234aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaabcd";
    const b = "0x1234bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbabcd";
    const m = distinctShortIds([
      { key: "a-in-x", id: a, group: "X" },
      { key: "b-in-x", id: b, group: "X" },
      { key: "a-in-y", id: a, group: "Y" },
      { key: "a-again", id: a },
    ]);
    expect(m.get("a-in-x")).not.toBe(m.get("b-in-x"));
    expect(m.get("a-in-x")).toBe(shortId(a, 8, 6));
    expect(m.get("a-in-y")).toBe(shortId(a, 8, 6));
    expect(m.get("a-again")).toBe(shortId(a, 8, 6));
  });

  it("shortens every kind of trace seed", () => {
    expect(shortSeed(`${TX} [through a service]`)).toBe("fc78327d…f1b264");
    expect(shortSeed(`3 starts: ${TX}:1; ${"ab".repeat(32)}:2`)).toBe("fc78327d…f1b264:1 + 2 more");
    expect(shortSeed(`${TX}:7`)).toBe("fc78327d…f1b264:7");
    expect(shortSeed(`${TX} (USDT)`)).toBe("fc78327d…f1b264 (USDT)");
  });

  it("neutralises formulas after separators and surrounding whitespace", () => {
    expect(csvCell("Acme;=1+41")).toBe(`"Acme;'=1+41"`);
    expect(csvCell("a\t=1+41")).toBe(`"a\t'=1+41"`);
    expect(csvCell("a\n=1+41")).toBe(`"a\n'=1+41"`);
    expect(csvCell("a\r=1+41")).toBe(`"a\r'=1+41"`);
    expect(csvCell('Acme = "left"')).toBe('"Acme = ""left"""');
  });

  it("extracts ids at slashes and separators without extending them", () => {
    expect(extractId(`https://explorer.example/tx/${TX}?vout=1`)).toBe(TX);
    expect(extractId(`/tx/${TX}`)).toBe(TX);
    expect(extractId(`${TX}X`)).toBe(TX);
    expect(extractId("a".repeat(65))).toBe("a".repeat(65));
  });
});
