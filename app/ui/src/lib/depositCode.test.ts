import { describe, expect, it } from "vitest";
import type { AccountTraceView, Claim, DepositCodeView } from "../api/types";
import exchange from "../../fixtures/eth_trace_exchange10.json";
import deposit from "../../fixtures/synthetic-eth_trace_deposit_code.json";
import { byItsCode, depositCodeList, depositCodeWords } from "./depositCode";
import { leadKindExplanation } from "./meaning";
import { type MLead, type Trace, fromAccount } from "./model";
import { nameInTitle } from "./names";
import { endingKind, nameOffer, nextSteps } from "./nextSteps";
import { traceBlocks, usedPacks } from "./report";
import { oneService, storyAnswer } from "./story";
import { moneyAnswer } from "./storyMoney";

// The service's own answer for a payment into such a contract (ADR-0127), all of it made up.
const view = deposit as unknown as AccountTraceView;
const t: Trace = fromAccount(view);
const end = t.leads[0]!;
const over = (l: Partial<MLead>): Trace => ({ ...t, leads: [{ ...end, ...l }] });

const found: DepositCodeView = {
  label: {
    entity: "Bitso",
    category: "exchange",
    category_name: "exchange",
    confidence: "high",
    pack: "bitso",
    source: "https://example.org",
    as_of: null,
    note: null,
    basis: "entity_published",
    role: null,
    listed_from: null,
    listed_to: null,
  },
  confidence: "medium",
  pays: "0x29d5527caa78f1946a409fa6acaf14a0a4a0274b",
  contracts: 952460,
  paying: 465,
  as_of: "2026-12-22",
};

describe("a contract known by its code", () => {
  it("is told from the engine's own evidence, with the list it is in", () => {
    expect(byItsCode(end.claim)).toBe(true);
    expect(depositCodeList(end.claim)).toBe("synthetic-codes");
    // Any other end is not.
    for (const l of fromAccount(exchange as unknown as AccountTraceView).leads) {
      expect(byItsCode(l.claim)).toBe(false);
      expect(depositCodeList(l.claim)).toBeNull();
    }
    const contract: Claim = { kind: "inference", heuristic: "account.contract", confidence: "medium", evidence: ["the address is a contract"] };
    expect(depositCodeList(contract)).toBeNull();
  });

  it("the Story names the one place it reached, as inferred", () => {
    const a = storyAnswer(t);
    expect(a.headline).toBe("100.00% reached an address likely one of “Example Exchange”, an exchange (inferred).");
    expect(moneyAnswer(t, a, { past: null, own: false })?.headline ?? "").toMatch(/Example Exchange.*\(inferred\)/);
    // A service that is no exchange is named too, with what it is.
    const wallet = over({ title: "Likely Zero Hash (wallet service): deposit address", category: "wallet_service" });
    expect(oneService(wallet, [0])).toBe("an address likely one of “Zero Hash”, a wallet service (inferred)");
    expect(storyAnswer(wallet).headline).toBe("100.00% reached an address likely one of “Zero Hash”, a wallet service (inferred).");
    // Two different ones, or one nobody names, are not.
    const two = { ...t, leads: [wallet.leads[0]!, { ...wallet.leads[0]!, title: "Likely Nexo (wallet service): deposit address" }] };
    expect(oneService(two, [0, 1])).toBeNull();
    expect(oneService(over({ title: "Likely service: deposit address", category: "unknown_service" }), [0])).toBeNull();
  });

  it("reads the name out of every title the engine gives, and none where there is none", () => {
    expect(nameInTitle("Likely Bitso (exchange): deposit address")).toBe("Bitso");
    expect(nameInTitle("Likely Bybit (exchange): deposit swept together with 388 other addresses")).toBe("Bybit");
    expect(nameInTitle("Likely Chainflip (cross-chain swaps) (bridge): deposit address")).toBe("Chainflip (cross-chain swaps)");
    expect(nameInTitle("Binance 14 (exchange)")).toBe("Binance 14");
    expect(nameInTitle("Likely Binance (deposit address)")).toBe("Binance");
    expect(nameInTitle("Likely service: deposit address")).toBeNull();
    expect(nameInTitle("Sent to a contract (not identified)")).toBeNull();
  });

  it("says who to ask, that its code ties it to them, and that it is a lead", () => {
    const n = nextSteps(t, end);
    expect(n.kind).toBe("exchange_likely");
    expect(n.steps[0]).toBe(
      "The address is not labelled itself, but its contract code ties it to an address labelled Example Exchange (inferred, medium confidence): it is likely Example Exchange's deposit address. Contact Example Exchange's compliance team (exchanges list a contact for this on their website) and ask them to look at this deposit and, if they can, hold the funds.",
    );
    expect(n.steps.at(-1)).toMatch(/^This is a lead, not proof/);
    // A trace started at the contract would end at once, so no look past it is offered.
    expect(n.lookPast).toBe(false);
    expect(nameOffer(t, end)?.line).toMatch(/^No label names this address: Example Exchange is inferred from its contract code\./);
    expect(leadKindExplanation(end.kind, end.category, "forward", "ethereum", end.title, end.claim)).toMatch(/a contract with the same code as a service's other deposit contracts/);
    // A named service that is no exchange is asked by its name, never "no label names it".
    const wallet = over({ title: "Likely Zero Hash (wallet service): deposit address", category: "wallet_service" });
    expect(endingKind(wallet.leads[0]!)).toBe("exchange_likely");
    const steps = nextSteps(wallet, wallet.leads[0]!).steps.join(" ");
    expect(steps).toContain("Contact Zero Hash's compliance team");
    expect(steps).toContain("Zero Hash can confirm whether the address is theirs");
    expect(steps).not.toMatch(/no label names it|the exchange/);
    // A bridge's advice stays a bridge's, with the name said to be inferred.
    const bridge = over({ title: "Likely Chainflip (cross-chain swaps) (bridge): deposit address", category: "bridge" });
    expect(nextSteps(bridge, bridge.leads[0]!).steps.at(-1)).toBe("The name is inferred from its contract code (medium confidence): a lead, not proof.");
    // A family no label names.
    const unnamed = over({ title: "Likely service: deposit address", category: "unknown_service" });
    expect(endingKind(unnamed.leads[0]!)).toBe("service_likely");
  });

  it("a report counts the list the name rests on among the packs that name an address it shows", () => {
    expect([...usedPacks(view)].sort()).toEqual(["synthetic-codes", "synthetic-demo"]);
    const said = JSON.stringify(traceBlocks(view));
    expect(said).toContain("Likely Example Exchange (exchange): deposit address");
    expect(said).toContain("as that of 52,400 contracts on Ethereum (list synthetic-codes");
  });

  it("the address page's words: likely or possibly, what was counted, and what it does not show", () => {
    const w = depositCodeWords(found);
    expect(w.title).toBe("Likely a customer's deposit address at Bitso");
    expect(w.short).toBe("Its contract code is the same as that of Bitso's other deposit contracts.");
    expect(w.more[0]).toMatch(/^952,460 contracts on Ethereum had exactly this code when they were counted \(.*2026.*\)\. 465 of them were seen paying out/);
    expect(w.more.join(" ")).toContain("a lead, not proof");
    // A possibility says what it lacks.
    const few = depositCodeWords({ ...found, confidence: "low", paying: 8 });
    expect(few.title).toBe("Possibly a customer's deposit address at Bitso");
    expect(few.short).toBe("Its contract code is the same as that of contracts that pay Bitso, but only 8 of those were seen paying out.");
    const unsure = depositCodeWords({ ...found, confidence: "low", label: { ...found.label!, confidence: "low" } });
    expect(unsure.short).toMatch(/but the label of the wallet they pay is a low-confidence one itself\.$/);
    const unnamed = depositCodeWords({ ...found, label: null });
    expect(unnamed.title).toBe("Likely a customer's deposit address at a service no label names");
    expect(`${unnamed.short} ${unnamed.more.join(" ")}`).not.toContain("Bitso");
  });
});
