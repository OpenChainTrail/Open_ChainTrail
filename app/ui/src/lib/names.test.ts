import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import { fromAccount } from "./model";
import { distinctNames, isShortened, shortLabel, traceNames } from "./names";

describe("names for lines (review 5, designer M1)", () => {
  it("cuts a court caption to its first words, and leaves any other name as it is", () => {
    expect(shortLabel("Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)")).toBe("Defendant property");
    expect(shortLabel("Property in a US forfeiture notice (US Attorney's Offices, court case 8:25-CR-00106)")).toBe("Property in a US forfeiture notice");
    expect(shortLabel("Property named in a forfeiture case, W.D. Wash. (CourtListener docket 68127400)")).toBe("Property named in a forfeiture case");
    expect(shortLabel("Colonial Pipeline ransom (2021): the FBI's \"Subject Address\"")).toBe("Colonial Pipeline ransom (2021): the FBI's \"Subject Address\"");
    expect(shortLabel("Binance")).toBe("Binance");
    expect(isShortened("Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)")).toBe(true);
    expect(isShortened("Binance")).toBe(false);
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
