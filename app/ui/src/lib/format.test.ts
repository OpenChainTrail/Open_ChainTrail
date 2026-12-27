import { describe, expect, it } from "vitest";
import { btcParts, formatBtc, formatShare, formatUnitsShort, looksLikeAddress, parseBtc, shortId, shortSeed, distinctShortIds, csvCell, formatCount, describeMethod, formatUtcTime, tokenSymbol, whose } from "./format";

describe("BTC formatting (integer maths only)", () => {
  it("formats sats exactly", () => {
    expect(formatBtc(7_499_998_307)).toBe("74.99998307");
    expect(formatBtc(100_000_000)).toBe("1.00");
    expect(formatBtc(1)).toBe("0.00000001");
    expect(formatBtc(-150_000)).toBe("-0.0015");
    expect(formatBtc("2100000000000000")).toBe("21,000,000.00");
  });
  it("splits faint trailing zeros", () => {
    expect(btcParts(7_500_000_000)).toEqual({ sign: "", whole: "75", decimals: "00", zeros: "000000" });
  });
  it("rounds compact labels half up", () => {
    expect(formatUnitsShort(6_369_998_561, 8)).toBe("63.70");
    expect(formatUnitsShort(4_976_631, 8)).toBe("0.0498");
    expect(formatUnitsShort(1_693, 8)).toBe("0.00001693");
  });
  it("parses typed amounts", () => {
    expect(parseBtc("0.5")).toBe(50_000_000n);
    expect(parseBtc("1,000.25")).toBe(100_025_000_000n);
    expect(parseBtc(".00000001")).toBe(1n);
    expect(parseBtc("0.000000001")).toBeNull();
    expect(parseBtc("abc")).toBeNull();
  });
  it("computes shares from integers", () => {
    expect(formatShare(5_828_827_793, 7_499_998_307)).toBe("77.72%");
    expect(formatShare(1, 3)).toBe("33.33%");
    expect(formatShare(1, 1_000_000)).toBe("<0.01%");
    expect(formatShare(23_605_965_105n, 23_605_985_034n)).toBe(">99.99%");
    expect(formatShare(5, 5)).toBe("100.00%");
    expect(formatShare(1, 0)).toBe("–");
  });
  it("shortens ids and quotes CSV", () => {
    expect(shortId("fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264")).toBe("fc78327d…f1b264");
    expect(csvCell('a "b", c')).toBe('"a ""b"", c"');
  });
});

describe("parseBtc with commas", () => {
  it("reads a decimal comma and thousands separators, and rejects ambiguous input", async () => {
    const { parseBtc } = await import("./format");
    expect(parseBtc("0,5")).toBe(50_000_000n);
    expect(parseBtc("1,000")).toBe(100_000_000_000n);
    expect(parseBtc("1,000.5")).toBe(100_050_000_000n);
    expect(parseBtc("0,500,1")).toBeNull();
    expect(parseBtc("1,0.5")).toBeNull();
  });
});

describe("extractId", () => {
  it("finds a txid or address in an explorer link", async () => {
    const { extractId } = await import("./format");
    const t = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
    expect(extractId(`https://mempool.space/tx/${t}#vout=1`)).toBe(t);
    expect(extractId(`  ${t} `)).toBe(t);
    expect(extractId("https://mempool.space/address/bc1qnhx6u3af9qyyy5rrtfldlhjxuayp4axscqqf3r")).toBe(
      "bc1qnhx6u3af9qyyy5rrtfldlhjxuayp4axscqqf3r",
    );
    expect(extractId("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa")).toBe("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa");
  });
});

describe("negative shares", () => {
  it("keep their sign and round the size half up", async () => {
    const { shareBasisPoints } = await import("./format");
    expect(shareBasisPoints(-2500n, 10000n)).toBe(-2500n);
    expect(formatShare(-2500n, 10000n)).toBe("-25.00%");
    expect(formatShare(-1n, 10_000_000n)).toBe("-<0.01%");
  });
});

describe("csvCell", () => {
  it("neutralises spreadsheet formulas in text", async () => {
    const { csvCell } = await import("./format");
    expect(csvCell('=HYPERLINK("http://x")')).toBe(`"'=HYPERLINK(""http://x"")"`);
    expect(csvCell("@cmd")).toBe("'@cmd");
    // Where the spreadsheet splits at semicolons or tabs, what follows one is a cell of its own.
    expect(csvCell("Acme;=1+41;x")).toBe(`"Acme;'=1+41;x"`);
    expect(csvCell('Acme; "=1+41')).toBe(`"Acme;' ""=1+41"`);
    expect(csvCell("a\t+cmd")).toBe(`"a\t'+cmd"`);
    expect(csvCell("a;b - c")).toBe('"a;b - c"');
    expect(csvCell("Zürich, CH")).toBe('"Zürich, CH"');
    expect(csvCell(-5)).toBe("-5");
    // A plain negative decimal stays a number; anything else starting with "-" is made text.
    expect(csvCell("-0.000123")).toBe("-0.000123");
    expect(csvCell("-12")).toBe("-12");
    expect(csvCell("-1+2")).toBe("'-1+2");
    expect(csvCell("=1")).toBe("'=1");
  });
});

describe("looksLikeAddress", () => {
  it("tells addresses from transaction ids", () => {
    expect(looksLikeAddress("1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2")).toBe(true);
    expect(looksLikeAddress("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy")).toBe(true);
    expect(looksLikeAddress("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq")).toBe(true);
    expect(looksLikeAddress("3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd")).toBe(false);
    expect(looksLikeAddress("1f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd")).toBe(false);
    expect(looksLikeAddress("not an id")).toBe(false);
  });
});

describe("shortSeed", () => {
  it("shortens the ids in a trace seed", () => {
    const tx = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
    expect(shortSeed(`${tx}:1`)).toBe("fc78327d…f1b264:1");
    expect(shortSeed(`${tx} → bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq`)).toBe("fc78327d…f1b264 → bc1qar0s…zwf5mdq".replace("zwf5mdq", "wf5mdq"));
  });
});

describe("amounts of any asset (BigInt only)", async () => {
  const { formatUnits, formatUnitsShort, formatAmount, parseUnits, plainUnits, unitsParts } = await import("./format");
  const WEI = 10n ** 18n;

  it("formats wei exactly, from strings that do not fit a JavaScript number", () => {
    expect(formatUnits("1500000000000000000", 18)).toBe("1.50");
    expect(formatUnits(1n, 18)).toBe("0.000000000000000001");
    expect(formatUnits("39950600123456789012", 18)).toBe("39.950600123456789012");
    expect(formatUnits(-(WEI / 4n), 18)).toBe("-0.25");
    expect(formatAmount("250000000000", { symbol: "USDT", decimals: 6 })).toBe("250,000.00 USDT");
  });

  it("groups and keeps huge values exact (spam tokens, u128 max)", () => {
    expect(formatUnits("340282366920938463463374607431768211455", 18)).toBe(
      "340,282,366,920,938,463,463.374607431768211455",
    );
    expect(formatUnits("1000000000000000000000000000000", 18)).toBe("1,000,000,000,000.00");
  });

  it("handles 0 decimals and more than 30", () => {
    expect(formatUnits("12345", 0)).toBe("12,345");
    expect(formatUnits("15", 1)).toBe("1.5");
    expect(formatUnits("10", 1)).toBe("1.0");
    expect(formatUnits(10n ** 30n, 30)).toBe("1.00");
    expect(formatUnits(1n, 36)).toBe(`0.${"0".repeat(35)}1`);
    expect(unitsParts("1200000", 6)).toEqual({ sign: "", whole: "1", decimals: "20", zeros: "0000" });
    expect(unitsParts("7", 0)).toEqual({ sign: "", whole: "7", decimals: "", zeros: "" });
  });

  it("is the same as the BTC helpers at 8 decimals", () => {
    for (const v of [0, 1, 546, 4_976_631, 6_369_998_561, 2_100_000_000_000_000]) {
      expect(formatUnits(v, 8)).toBe(formatBtc(v));
    }
  });

  it("compacts graph labels: 2 decimals, 4 decimals, then exact or 4 significant digits", () => {
    expect(formatUnitsShort("39950600000000000000", 18)).toBe("39.95");
    expect(formatUnitsShort("123450000000000", 18)).toBe("0.0001");
    expect(formatUnitsShort("123456789", 18)).toBe("0.0000000001235");
    expect(formatUnitsShort("1234", 18)).toBe("0.000000000000001234");
    expect(formatUnitsShort("0", 18)).toBe("0");
    // Up to 8 decimals small amounts stay exact (all digits).
    expect(formatUnitsShort("50", 6)).toBe("0.000050");
    expect(formatUnitsShort("120000000000", 6)).toBe("120,000.00");
    expect(formatUnitsShort("5", 0)).toBe("5");
    expect(formatUnitsShort("9999999", 6)).toBe("10.00");
  });

  it("parses typed amounts for the asset's decimals, never rounding", () => {
    expect(parseUnits("0.5", 18)).toBe(WEI / 2n);
    expect(parseUnits("1,000.25", 6)).toBe(1_000_250_000n);
    expect(parseUnits("0,5", 6)).toBe(500_000n);
    // Three digits after a leading zero are a decimal comma, never a thousand.
    expect(parseUnits("0,500", 8)).toBe(50_000_000n);
    expect(parseUnits("1,500", 8)).toBe(150_000_000_000n);
    expect(parseUnits(".000001", 6)).toBe(1n);
    expect(parseUnits("1.1234567", 6)).toBeNull();
    expect(parseUnits("5", 0)).toBe(5n);
    expect(parseUnits("5.1", 0)).toBeNull();
    expect(parseUnits("", 6)).toBeNull();
    expect(parseUnits("1e5", 6)).toBeNull();
  });

  it("writes plain numbers for data tools", () => {
    expect(plainUnits("1500000", 6)).toBe("1.500000");
    expect(plainUnits("5", 0)).toBe("5");
    expect(plainUnits(-1n, 18)).toBe("-0.000000000000000001");
  });
});

describe("account-chain ids", async () => {
  const { extractId, isAccountTxHash, looksLikeAccountAddress, shortSeed } = await import("./format");
  const H = `0x${"ab".repeat(32)}`;
  it("keeps the 0x of Ethereum hashes in explorer links", () => {
    expect(extractId(`https://explorer.example/tx/${H}`)).toBe(H);
    expect(extractId(`https://tronscan.org/#/transaction/${"cd".repeat(32)}`)).toBe("cd".repeat(32));
    expect(extractId("https://explorer.example/address/0xdac17f958d2ee523a2206206994597c13d831ec7")).toBe(
      "0xdac17f958d2ee523a2206206994597c13d831ec7",
    );
  });
  it("tells account addresses and hashes apart", () => {
    expect(looksLikeAccountAddress("0xdac17f958d2ee523a2206206994597c13d831ec7")).toBe(true);
    expect(looksLikeAccountAddress("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")).toBe(true);
    expect(looksLikeAccountAddress(H)).toBe(false);
    expect(isAccountTxHash(H)).toBe(true);
    expect(isAccountTxHash("cd".repeat(32))).toBe(true);
    expect(isAccountTxHash("0xdac17f958d2ee523a2206206994597c13d831ec7")).toBe(false);
  });
  it("shortens account seeds and keeps their asset", () => {
    expect(shortSeed(`${H} → 0xdac17f958d2ee523a2206206994597c13d831ec7 (USDT)`)).toBe(
      "0xababab…ababab → 0xdac17f…831ec7 (USDT)",
    );
  });
});

describe("formatCount", () => {
  it("says at least for a count the source capped", () => {
    expect(formatCount(10000, true)).toBe("at least 10,000");
    expect(formatCount(11)).toBe("11");
    expect(formatCount(1234, false)).toBe("1,234");
  });
});

describe("method names", () => {
  const base = { name: "transfer", signature: "transfer(address,uint256)", selector: "0xa9059cbb" };
  it("states a verified ABI's name as a fact", () => {
    const m = describeMethod({ ...base, basis: { kind: "verified_abi" } });
    expect(m).toEqual({
      text: "transfer",
      signature: "transfer(address,uint256)",
      why: "in the called contract's verified source code",
      fact: true,
    });
  });
  it("hedges a proxy implementation's name", () => {
    const m = describeMethod({ ...base, basis: { kind: "proxy_implementation", implementation: "0xabc" } });
    expect(m.fact).toBe(false);
    expect(m.text).toBe("probably transfer");
    expect(m.why).toContain("0xabc, which may not be the one it had then");
  });
  it("hedges a signature database's name and counts the others", () => {
    expect(describeMethod({ ...base, basis: { kind: "signature_database", others: 0 } }).why).toBe(
      "a signature database's name for 0xa9059cbb",
    );
    expect(describeMethod({ ...base, basis: { kind: "signature_database", others: 1 } }).why).toContain("; 1 other name shares it");
    expect(describeMethod({ ...base, basis: { kind: "signature_database", others: 3 } }).text).toBe("probably transfer");
    // A signature database's name is never a fact, however many others share the selector.
    for (const others of [0, 1, 2]) {
      const m = describeMethod({ ...base, basis: { kind: "signature_database", others } });
      expect(m.fact).toBe(false);
      expect(m.why).toBe(
        `a signature database's name for 0xa9059cbb${["", "; 1 other name shares it", "; 2 other names share it"][others]}`,
      );
    }
  });
});

describe("distinctShortIds", () => {
  const a = "0x1234aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaabcd";
  const b = "0x1234bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbabcd";
  const c = "0x9999cccccccccccccccccccccccccccccccc0000";
  it("keeps the short form when no two labels would read the same", () => {
    const m = distinctShortIds([
      { key: "x", id: a, group: "Likely service" },
      { key: "y", id: c, group: "Likely service" },
      { key: "z", id: b, group: "Exchange" },
    ]);
    expect([m.get("x"), m.get("y"), m.get("z")]).toEqual([shortId(a, 6, 4), shortId(c, 6, 4), shortId(b, 6, 4)]);
  });
  it("lengthens only the look-alikes drawn under the same name until they differ", () => {
    const m = distinctShortIds([
      { key: "x", id: a, group: "Likely service" },
      { key: "y", id: b, group: "Likely service" },
      { key: "z", id: c, group: "Likely service" },
    ]);
    expect(shortId(a, 6, 4)).toBe(shortId(b, 6, 4));
    expect(m.get("x")).not.toBe(m.get("y"));
    expect(m.get("x")).toBe(shortId(a, 8, 6));
    expect(m.get("z")).toBe(shortId(c, 6, 4));
  });
  it("gives one id the same form wherever it is drawn", () => {
    const m = distinctShortIds([
      { key: "x", id: a },
      { key: "y", id: a },
    ]);
    expect(m.get("x")).toBe(shortId(a, 6, 4));
    expect(m.get("y")).toBe(m.get("x"));
  });
});

describe("formatUtcTime", () => {
  it("says a time of day as 24-hour UTC, as every other time in the app", () => {
    expect(formatUtcTime(Date.UTC(2026, 11, 19, 17, 5) / 1000)).toBe("17:05 UTC");
    expect(formatUtcTime(Date.UTC(2026, 11, 19, 5, 58) / 1000)).toBe("05:58 UTC");
  });
});

// Boundaries a mutation run (StrykerJS, ADR-0094) found no test holding.
describe("edges found by mutation testing", async () => {
  const f = await import("./format");

  it("refuses an amount that is not whole base units, and bad decimals", () => {
    expect(f.formatUnits(12n, 2)).toBe("0.12");
    expect(f.formatUnits(12, 2)).toBe("0.12");
    expect(f.formatUnits("-12", 2)).toBe("-0.12");
    for (const bad of [1.5, Number.NaN, "1.5", "x12", "12x", "", "1e3"])
      expect(() => f.formatUnits(bad, 2), String(bad)).toThrow(RangeError);
    for (const d of [-1, 1.5, Number.NaN]) expect(() => f.formatUnits(1n, d), String(d)).toThrow(RangeError);
    expect(f.formatUnits(1n, 0)).toBe("1");
  });

  it("compacts zero, whole amounts and the 4- and 8-decimal edges exactly", () => {
    expect(f.formatUnitsShort(0n, 18)).toBe("0");
    expect(f.formatUnitsShort(0n, 8)).toBe("0.00000000");
    expect(f.formatUnitsShort(100n, 2)).toBe("1.00");
    expect(f.formatUnitsShort(99n, 2)).toBe("0.99");
    expect(f.formatUnitsShort(1n, 4)).toBe("0.0001");
    expect(f.formatUnitsShort(1n, 3)).toBe("0.001");
    expect(f.formatUnitsShort(1_000n, 8)).toBe("0.00001000");
    expect(f.formatUnitsShort(9_999n, 8)).toBe("0.00009999");
    expect(f.formatUnitsShort(10_000n, 8)).toBe("0.0001");
    expect(f.formatUnitsShort(1n, 9)).toBe("0.000000001");
    expect(f.formatUnitsShort(-150n, 2)).toBe("-1.50");
    expect(f.formatUnitsShort(7n, 0)).toBe("7");
    expect(f.plainUnits(-5n, 2)).toBe("-0.05");
    expect(f.plainUnits(0n, 2)).toBe("0.00");
  });

  it("parses typed amounts with spaces and separators, refusing what is ambiguous", () => {
    expect(f.parseUnits(" 1 000 ", 0)).toBe(1000n);
    expect(f.parseUnits("1,234,567.5", 1)).toBe(12_345_675n);
    expect(f.parseUnits("12,345", 0)).toBe(12_345n);
    expect(f.parseUnits("x1,234", 2)).toBeNull();
    expect(f.parseUnits("1,234x", 2)).toBeNull();
    expect(f.parseUnits("1a,234", 3)).toBeNull();
    expect(f.parseUnits("1,234,56", 2)).toBeNull();
    expect(f.parseUnits("0,5", 1)).toBe(5n);
    expect(f.parseUnits("0,5", 0)).toBeNull();
    expect(f.parseUnits("1,5.0", 2)).toBeNull();
    expect(f.parseUnits("5", 0)).toBe(5n);
    expect(f.parseUnits(".5", 1)).toBe(5n);
    expect(f.parseUnits("5.", 2)).toBe(500n);
  });

  it("says nothing of a total of zero or less, and 0.00% of nothing", () => {
    expect(f.shareBasisPoints(1, 0)).toBe(0n);
    expect(f.shareBasisPoints(1, -5)).toBe(0n);
    expect(f.shareBasisPoints(-1, 3)).toBe(-3333n);
    expect(f.formatShare(0n, 10n)).toBe("0.00%");
    expect(f.formatShare(1n, 0n)).toBe("–");
  });

  it("groups whole numbers, negatives and fractions cut", () => {
    expect(f.formatInt(-1_234_567)).toBe("-1,234,567");
    expect(f.formatInt(1234.9)).toBe("1,234");
    expect(f.formatInt(12_345n)).toBe("12,345");
    expect(f.formatInt(-12_345n)).toBe("-12,345");
  });

  it("writes the fallback only for a missing time, never for 0", () => {
    expect(f.formatUtc(null)).toBe("–");
    expect(f.formatUtc(undefined, "x")).toBe("x");
    expect(f.formatUtc(0)).toMatch(/^1970-01-01/);
    expect(f.formatUtcDate(null)).toBe("–");
    expect(f.formatUtcDate(undefined, "x")).toBe("x");
    expect(f.formatUtcDate(0)).toMatch(/^1970-01-01/);
  });

  it("shortens an id only when it is longer than both ends and the mark", () => {
    expect(f.shortId("a".repeat(16))).toBe("a".repeat(16));
    expect(f.shortId("b".repeat(17))).toBe(`${"b".repeat(8)}…${"b".repeat(6)}`);
    expect(f.shortId("abcdefghij", 2, 3)).toBe("ab…hij");
    expect(f.shortId("abcdefg", 2, 3)).toBe("abcdefg");
  });

  it("matches addresses and hashes as a whole, not inside longer text", () => {
    const hex40 = "ab".repeat(20);
    const hex64 = "cd".repeat(32);
    const tron = "TKmyTRdBaKXviN5MCJHD7nvfmoSTQ6zzmS";
    expect(f.looksLikeAccountAddress(` 0x${hex40} `)).toBe(true);
    expect(f.looksLikeAccountAddress(`x0x${hex40}`)).toBe(false);
    expect(f.looksLikeAccountAddress(`0x${hex40}a`)).toBe(false);
    expect(f.looksLikeAccountAddress(tron)).toBe(true);
    expect(f.looksLikeAccountAddress(`x${tron}`)).toBe(false);
    expect(f.looksLikeAccountAddress(`${tron}x`)).toBe(false);
    expect(f.isAccountTxHash(` 0x${hex64} `)).toBe(true);
    expect(f.isAccountTxHash(`x${hex64}`)).toBe(false);
    expect(f.isAccountTxHash(`${hex64}a`)).toBe(false);
    const bech = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    const legacy = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa";
    expect(f.looksLikeAddress(` ${bech} `)).toBe(true);
    expect(f.looksLikeAddress(`x${bech}`)).toBe(false);
    expect(f.looksLikeAddress(`${bech}!`)).toBe(false);
    expect(f.looksLikeAddress(`x${legacy}`)).toBe(false);
    expect(f.looksLikeAddress(`${legacy}!`)).toBe(false);
    expect(f.looksLikeAddress(` ${hex64} `)).toBe(false);
    expect(f.looksLikeAddress(`${"a".repeat(63)}g`)).toBe(false);
  });

  it("keeps a plain negative number a number in CSV, and quotes formulas", () => {
    expect(f.csvCell(null)).toBe("");
    expect(f.csvCell(undefined)).toBe("");
    expect(f.csvCell("-12.5")).toBe("-12.5");
    expect(f.csvCell("-12")).toBe("-12");
    expect(f.csvCell("12")).toBe("12");
    expect(f.csvCell("-1+2")).toBe("'-1+2");
    expect(f.csvCell("-")).toBe("'-");
    expect(f.csvCell(-3)).toBe("-3");
  });

  it("writes elapsed time as minutes and seconds", () => {
    expect(f.formatElapsed(65_000)).toBe("1:05");
    expect(f.formatElapsed(999)).toBe("0:00");
    expect(f.formatElapsed(-5_000)).toBe("0:00");
    expect(f.formatElapsed(600_000)).toBe("10:00");
  });
  it("says a wait in the unit a person reads, and never a number no pace holds for", () => {
    expect([41, 599, 600, 3_700, 7_300, 35_999].map(f.formatWait)).toEqual(["0:41", "9:59", "10 minutes", "62 minutes", "3 hours", "10 hours"]);
    for (const s of [36_000, 1_198_664_160, Infinity, NaN]) expect(f.formatWait(s)).toBe("many hours");
  });
});

it("says what belongs to a name, one that ends in s too", () => {
  expect(whose("Binance")).toBe("Binance's");
  expect(whose("NEAR Intents")).toBe("NEAR Intents'");
});

describe("a token's symbol beside amounts", () => {
  it("is cut where it is long, and no web address is left in it", () => {
    for (const s of ["USDT", "TRX", "BTC", "aEthWETH", "USD.E"]) expect(tokenSymbol(s)).toBe(s);
    expect(tokenSymbol("variableDebtEthUSDC")).toBe("variableDebt…");
    expect(tokenSymbol("bit.ly/x")).toBe("bit[.]ly/x");
    expect(tokenSymbol("Claim at some-site.com")).toBe("Claim at som…");
    expect(tokenSymbol("t.me/abc")).toBe("t[.]me/abc");
    expect(tokenSymbol("http://a.io")).toBe("http[:]//a[.…");
    // A name written from right to left keeps to itself: the amount before it stays where it is.
    expect(tokenSymbol("שקל")).toBe("\u2068שקל\u2069");
    // Counted in characters, never cut inside one.
    expect(tokenSymbol("😀".repeat(13))).toBe(`${"😀".repeat(12)}…`);
  });
});
