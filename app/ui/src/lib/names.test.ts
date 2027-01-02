import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import { fromAccount } from "./model";
import { LINE_MAX, clipName, distinctNames, isShortened, shortAddressPieces, shortLabel, traceNames, drawnName, lineName } from "./names";

describe("names for lines", () => {
  it("marks shortened addresses as pieces that must stay together", () => {
    expect(shortAddressPieces("at address bc1qpx7v…h77gls, then 0x8bb6…1fc5")).toEqual([
      { text: "at address ", address: false },
      { text: "bc1qpx7v…h77gls", address: true },
      { text: ", then ", address: false },
      { text: "0x8bb6…1fc5", address: true },
    ]);
  });

  it("cuts a court caption to its first words, and leaves any other name as it is", () => {
    expect(shortLabel("Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)")).toBe("Defendant property");
    expect(shortLabel("Property in a US forfeiture case (2026, our no. 60688)")).toBe("US forfeiture case, our no. 60688");
    expect(shortLabel("Property in a US forfeiture notice (US Attorney's Offices, court case 8:25-CR-00106)")).toBe("Property in a US forfeiture notice");
    expect(shortLabel("Property named in a forfeiture case, W.D. Wash. (CourtListener docket 68127400)")).toBe("Property named in a forfeiture case");
    expect(shortLabel("Binance")).toBe("Binance");
    expect(isShortened("Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)")).toBe(true);
    expect(isShortened("Binance")).toBe(false);
  });

  it("cuts any other long name to what tells it apart, and keeps a short one (ADR-0080)", () => {
    // A case's own words for the address, its quotes made single ones.
    expect(shortLabel("Colonial Pipeline ransom (2021): the FBI's \"Subject Address\"")).toBe("FBI's ‘Subject Address’");
    expect(shortLabel("Colonial Pipeline ransom (2021): addresses on the affidavit's trail")).toBe("Colonial Pipeline ransom 2021");
    // The case is what a reader knows, and that a paper says it stays: never the first words of a sentence.
    expect(shortLabel("Silk Road (2012): addresses a forfeiture complaint says received bitcoin taken from the market")).toBe("Silk Road 2012 (per a complaint)");
    // That the money was seized there is never cut: the year goes first, in every width and with the short address.
    const seized = shortLabel("Colonial Pipeline ransom (2021): address it was seized at");
    expect(seized).toBe("Colonial Pipeline ransom 2021, seized");
    expect(clipName(seized)).toBe("Colonial Pipeline ransom, seized");
    expect(drawnName(seized, false)).toBe("Colonial Pipeline ransom, seized");
    expect(drawnName(seized, true)).toBe("Colonial Pipeline…, seized (Low)");
    expect(lineName(seized, 34)).toBe("Colonial Pipeline ransom, seized");
    expect(clipName(`${seized} bc1qq2…segq`)).toBe("Colonial Pi…, seized bc1qq2…segq");
    expect(shortLabel("Bitfinex hack (2016): address that received the coins seized in 2022")).toBe("Bitfinex hack 2016, seized in 2022");
    expect(lineName("Bitfinex hack 2016, seized in 2022 bc1qq2…segq", 28)).toBe("Bitfine…, seized bc1qq2…segq");
    // Who first; a trailing remark in brackets is in the details.
    expect(shortLabel("Likely Bybit (exchange): deposit swept together with 388 other addresses")).toBe("Likely Bybit (exchange)");
    expect(shortLabel("Likely service: deposit swept together with 342 other addresses")).toBe("Likely service");
    expect(shortLabel("Funds at rest (still held as of block 26588489)")).toBe("Funds at rest");
    expect(shortLabel("Sent to a contract: TokenVault (not identified)")).toBe("Sent to a contract: TokenVault");
    expect(shortLabel("Sent to a contract that calls itself TokenVault")).toBe("Contract “TokenVault”");
    expect(drawnName("Contract “TokenVault”", false)).toBe("Sent to a contract");
    expect(drawnName("Contract deployer", false)).toBe("Contract deployer");
    expect(shortLabel("OP Mainnet (canonical bridge, OP Stack) (bridge)")).toBe("OP Mainnet (canonical bridge, OP Stack)");
    // A web address by its host; past the limit, the first words; no spaces, head and tail.
    expect(shortLabel("https://docs.google.com/forms/d/e/1FAIpQLSdYUpUlj1mjvg9KkU/formResponse")).toBe("docs.google.com/…");
    expect(shortLabel("H2HempDAO—AI hydroponic cannabis mining machine, providing dual asset returns")).toBe("H2HempDAO—AI hydroponic cannabis…");
    expect(shortLabel("aave_rwa_PermissionedLendingPoolAddressProviderRegistry")).toBe("aave_rwa_PermissionedLendi…iderRegistry");
    expect(shortLabel("hildobby\"s Dune dashboards")).toBe("hildobby’s Dune dashboards");
    // Short names as they are.
    expect(shortLabel("Not followed: transaction budget used up")).toBe("Not followed: transaction budget used up");
    for (const n of ["Binance", "Likely Binance (exchange): deposit address", "Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)"])
      expect(shortLabel(n).length).toBeLessThanOrEqual(LINE_MAX);
  });

  it("adds the short address only where two addresses read the same", () => {
    const names = distinctNames([
      { key: "a", name: "Likely service (busy wallet)", address: "TF4ghcKakQWeHd3CCkY4WpvREE1PAiNzcK" },
      { key: "b", name: "Likely service (busy wallet)", address: "TR59yF3ZCUStcD1Z9dt6mvnS4sXSuB2D2S" },
      { key: "c", name: "Binance", address: "TKmyTRdBaKXviN5MCJHD7nvfmoSTQ6zzmS" },
      { key: "d", name: "TGkNWvrC…pLaUui", address: "TGkNWvrCCU8TY1eDQNaLPSxkiHz4pLaUui" },
      // One address in two assets is one point.
      { key: "e", name: "Kraken", address: "0x1111111111111111111111111111111111111111" },
      { key: "f", name: "Kraken", address: "0x1111111111111111111111111111111111111111" },
    ]);
    expect(names.get("a")).toBe("Likely service (busy wallet) TF4ghc…NzcK");
    expect(names.get("b")).toBe("Likely service (busy wallet) TR59yF…2D2S");
    expect(names.get("c")).toBe("Binance");
    expect(names.get("d")).toBe("TGkNWvrC…pLaUui");
    expect(names.get("e")).toBe("Kraken");
  });

  it("tells the two defendant addresses of the Exchange 10 case apart", () => {
    const t = fromAccount(ethExchange as unknown as AccountTraceView);
    const names = traceNames(t);
    expect(names.get("0x8bb65fb263585d04a139d4213cc6a96637fd1fc5")).toBe("Defendant property 0x8bb6…1fc5");
    expect(names.get("0x742b115424ccda93d9228ca9aa56ec2442b94ca9")).toBe("Defendant property 0x742b…4ca9");
  });
});

describe("a name cut to its display length", () => {
  it("is cut before the short address that tells it from another point, never through it", async () => {
    const { clipName } = await import("./names");
    expect(clipName("Likely service (busy wallet) TR59yF…2D2S")).toBe("Likely service TR59yF…2D2S");
    expect(clipName("Likely service (busy wallet) TR59yF…2D2S").length).toBeLessThanOrEqual(32);
    expect(clipName("Addresses on the affidavit's tracing chart, no role stated")).toBe("Addresses on the affidavit's tr…");
    // The kind in brackets goes before a letter of the name.
    expect(clipName("Likely Example Exchange (exchange)")).toBe("Likely Example Exchange");
    expect(clipName("Binance bc1qxu…wg45")).toBe("Binance bc1qxu…wg45");
  });
});

describe("a name on a line of its own", () => {
  it("loses its remark, then its last words, never the short address that tells it apart", async () => {
    const { lineName } = await import("./names");
    const a = "Likely service (busy wallet) TR59yF…2D2S";
    expect(lineName(a, 60)).toBe(a);
    expect(lineName(a, 28)).toBe("Likely service TR59yF…2D2S");
    expect(lineName(a, 20)).toBe("Likely… TR59yF…2D2S");
    expect(lineName(a, 12)).toBe("TR59yF…2D2S");
    // The Timeline's row: whole words (it read "Addresses on t…l bc1qxu…wg45").
    expect(lineName("Addresses on the affidavit's tracing chart bc1qxu…wg45", 28)).toBe("Addresses on… bc1qxu…wg45");
    expect(lineName("Sent to a contract nobody has named", 28)).toBe("Sent to a contract nobody…");
    expect(lineName("Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 10)).toBe("Aaaaaaaaa…");
  });
});
