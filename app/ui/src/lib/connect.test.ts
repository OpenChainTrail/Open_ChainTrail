import { describe, expect, it } from "vitest";
import type { ConnectLinkView, ConnectView } from "../api/types";
import demo from "../../fixtures/synthetic-btc_connect.json";
import dealings from "../../fixtures/synthetic-eth_connect.json";
import tronDemo from "../../fixtures/synthetic-tron_connect.json";
import { controlMeaning, pastedChain, USUAL_REACH, connectMap, furtherOthers, furtherReach, canBeWrong, reachTime, readReach, headline, limits, marks, outsiders, pastedAddresses, searchText, setAsideText, signText, underHeadline, waveText, spokenAnswer, groupKinds, withThese } from "./connect";
import { href, parseRoute } from "./route";

// The service's own answer on a made-up chain (crates/ct-service/src/connect/tests.rs writes it).
const view = demo as unknown as ConnectView;
const m = marks(view);
const asked = view.addresses.filter((a) => a.asked).map((a) => a.address);

describe("wallets compared (ADR-0115)", () => {
  it("takes addresses out of pasted text, once each, in order", () => {
    expect(pastedAddresses(`1. ${asked[0]}, ${asked[1]};\n"${asked[0]}" and ${asked[2]}`)).toEqual([asked[0], asked[1], asked[2]]);
    const low = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
    expect(pastedAddresses(`${low} ${low.toUpperCase()}`)).toEqual([low]);
    expect(pastedAddresses("nothing here")).toEqual([]);
  });

  it("knows the chain addresses are written for, and says where there are several", () => {
    const evm = "0x00000000219ab540356cBB839Cbe05303d7705Fa";
    const tron = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
    expect(pastedAddresses(`${evm}\n${evm.toLowerCase()}`)).toHaveLength(1);
    expect(pastedChain(asked)).toBe("bitcoin");
    expect(pastedChain([tron, tron])).toBe("tron");
    expect(pastedChain([evm], "base")).toBe("base");
    expect(pastedChain([evm, tron])).toBeNull();
  });

  it("joins nobody on Ethereum, and says why", () => {
    const v = dealings as unknown as ConnectView;
    expect(headline(v)).toBe("Only weak links: nothing here shows one owner.");
    expect(underHeadline(v)).toMatch(/On Ethereum OpenChainTrail has no tested sign that proves one owner/);
    expect(underHeadline({ ...v, answer: "none_found" })).toMatch(/does not mean they are unconnected\. On Ethereum/);
    expect(limits(v).join()).toMatch(/USDT and USDC/);
    expect(connectMap(v).arcs.every((a) => !a.strong)).toBe(true);
    expect(setAsideText({ why: "contract", address: "0x1", used_by: [v.addresses[0]!.address] }, marks(v))).toMatch(/same contract/);
  });

  it("says of one key on Tron that it is control, never one owner", () => {
    const v = dealings as unknown as ConnectView;
    const [a, b, c] = v.addresses.map((x) => x.address) as [string, string, string];
    const claim = { kind: "inference", heuristic: "connect.one_key", confidence: "high", evidence: [] as string[] } satisfies ConnectLinkView["claim"];
    const key = { ...v.links[0]!, kind: "one_key" as const, wallets: [a, b], via: "T1", claim };
    const group = { ...view.groups[0]!, members: [a, b], between: [], claim, maybe_service: false, swept_into: null, emptied_among: null };
    const some = { ...v, chain: "tron" as const, answer: "some" as const, links: [key], groups: [group] };
    expect(headline(some)).toBe("One key signed for 2 of the 3 wallets.");
    expect(underHeadline(some)).toMatch(/proof of control, not of one person.*Wallet 3 is not joined/);
    expect(headline(some) + underHeadline(some)).not.toMatch(/one owner|probably/);
    const all = { ...some, answer: "all" as const, groups: [{ ...group, members: [a, b, c] }] };
    expect(headline({ ...all, links: [{ ...key, wallets: [a, b, c] }] })).toBe("One key signed for all 3 wallets.");
    expect(headline({ ...all, links: [key, { ...key, wallets: [b, c] }] })).toBe("Keys that signed for several of them join all 3 wallets.");
    expect(canBeWrong(groupKinds(some)).join()).toMatch(/customers' keys/);
    // On Bitcoin the key is behind two forms of one address (ADR-0133): no address in between.
    expect(signText({ ...key, via: null }, marks(v))).toMatch(/^One private key runs wallets .+: they are two forms of one address\.$/);
    expect(connectMap(some).hubs[0]).toMatchObject({ kind: "one_key", strong: true });
    expect(limits(some).join()).toMatch(/newest 200 transactions/);
  });

  it("says that one Tron account has full control over another, as a fact that joins nobody", () => {
    const v = tronDemo as unknown as ConnectView;
    const [a, b, c] = v.addresses.map((x) => x.address) as [string, string, string];
    expect(v.controls).toEqual([{ holder: a, over: c, own_key: false }]);
    expect(v.groups).toEqual([]);
    expect(headline(v)).toBe("Wallet 1 has full control over wallet 3.");
    expect(spokenAnswer(v)).toBe(headline(v));
    expect(underHeadline(v)).toMatch(/a fact.*does not say who holds the wallets.*treat that wallet as taken over/);
    expect(headline(v) + underHeadline(v)).not.toMatch(/one owner|probably|No link/);
    expect(controlMeaning(v.controls[0]!, marks(v))).toMatch(/key of wallet 1 alone can move everything in wallet 3.*may still be able to pay/);
    const both = { ...v, controls: [v.controls[0]!, { holder: a, over: b, own_key: true }] };
    expect(headline(both)).toBe("Wallet 1 has full control over wallets 2 and 3.");
    expect(controlMeaning(both.controls[1]!, marks(v))).toMatch(/Wallet 2's own key can too\.$/);
    expect(headline({ ...v, controls: [v.controls[0]!, { holder: c, over: b, own_key: true }] })).toBe("2 of the 3 wallets are under another's full control.");
    // The drawing shows it as a full line, once for the two.
    const arcs = connectMap(v).arcs.filter((l) => l.a === a && l.b === c);
    expect(arcs).toMatchObject([{ kind: "control", strong: true }]);
    expect(limits(v).join()).toMatch(/not rights shared by several keys/);
  });

  it("numbers those asked about as they were pasted", () => {
    expect(asked.map((a) => m.get(a))).toEqual(["1", "2", "3", "4", "5"]);
  });

  it("answers with probably, and says who does not fit and that it names nobody", () => {
    expect(headline(view)).toBe("4 of the 5 wallets probably have one owner.");
    expect(outsiders(view)).toEqual([asked[4]]);
    expect(underHeadline(view)).toMatch(/own conclusion.*not a fact.*the chain does not say\. Wallet 5 does not fit/);
  });

  it("never says that wallets are not connected", () => {
    const none = { ...view, answer: "none_found" as const, groups: [], links: [], waves: [] };
    expect(headline(none)).toBe("No link found between these wallets.");
    expect(underHeadline(none)).toMatch(/does not mean they are unconnected/);
    expect(headline({ ...none, answer: "weak" })).toMatch(/Only weak links/);
    expect(connectMap(none).arcs).toEqual([]);
  });

  it("counts the pairs one shared address links as one sign", () => {
    const emptied = view.links.filter((s) => s.kind === "emptied_together");
    expect(emptied).toHaveLength(1);
    expect(emptied[0]!.wallets).toHaveLength(3);
    expect(signText(emptied[0]!, m)).toBe("Wallets 1, 2 and 3 were each emptied into the same address within the hour, and a second sign agrees.");
    const alone = { ...emptied[0]!, claim: { ...emptied[0]!.claim, confidence: "low" as const } } as ConnectView["links"][number];
    expect(signText(alone, m)).toMatch(/nothing else agrees/);
    const spent = view.links[0]!;
    expect(signText(spent, m)).toBe("Wallets 1 and A were spent together in one transaction, which takes the keys of both.");
    expect(signText({ ...spent, wallets: asked, tx_count: 3 }, m)).toBe("Wallets 1, 2, 3, 4 and 5 were spent together in 3 transactions, which takes the keys of all of them.");
  });

  it("says with the answer how it can be wrong, by the signs it rests on", () => {
    expect(canBeWrong(groupKinds(view))).toEqual([
      expect.stringMatching(/^Two people who build one transaction together.*PayJoin or a Lightning channel/),
      expect.stringMatching(/each empty a wallet/),
      expect.stringMatching(/customers of a service that holds their coins.*stole the keys of several people/),
    ]);
    expect(canBeWrong(["emptied_together"])).toHaveLength(2);
    expect(groupKinds({ ...view, groups: [] })).toEqual([]);
  });

  it("tells a screen reader how sure the answer is", () => {
    expect(spokenAnswer(view)).toBe("4 of the 5 wallets probably have one owner. Inferred, medium confidence, not a fact.");
    expect(spokenAnswer({ ...view, groups: [], answer: "none_found" })).toBe("No link found between these wallets.");
  });

  it("says how many transactions of one kind two wallets share, as one entry", () => {
    const of = { txids: ["a", "b"], tx_count: 90, used_by: asked.slice(0, 2) };
    expect(setAsideText({ why: "trade", ...of }, m)).toMatch(/^Wallets 1 and 2 signed 90 transactions that look like a purchase/);
    expect(setAsideText({ why: "deposit", ...of, tx_count: 1 }, m)).toMatch(/signed one transaction that looks like the deposit two traders lock up together, as on Bisq/);
    expect(setAsideText({ why: "coin_join", ...of }, m)).toMatch(/are together in 90 CoinJoins/);
  });

  it("counts the wallets emptied in the same go and names none nobody pasted", () => {
    const w = view.waves[0]!;
    expect(waveText(w)).toBe("9 wallets were emptied into one address on 2024-09-02 between 01:20 and 01:40 UTC.");
    expect(Object.keys(w)).not.toContain("others");
  });

  it("says why a shared address was left out, and what was not read", () => {
    expect(setAsideText(view.set_aside[0]!, m)).toMatch(/labelled Example Exchange\. Many people do, so it links nobody/);
    const always = [expect.stringMatching(/bare public key/)];
    expect(limits(view)).toEqual(always);
    const cut = { ...view, addresses: view.addresses.map((a, i) => (i === 0 ? { ...a, whole: false, read: 200, tx_count: 950 } : a)), not_looked_at: 2 };
    expect(limits(cut)).toEqual([
      "Wallet 1: only the newest 200 of 950 transactions were read, so an older link can be missing.",
      "2 more addresses that several of them used were not looked at.",
      ...always,
    ]);
    // Read, but nothing in it a payment: not "0 movements were read".
    const none = { ...cut, chain: "tron" as const, addresses: cut.addresses.map((a) => ({ ...a, read: 0 })) };
    expect(limits(none)[0]).toBe("Wallet 1: none of its newest movements that were read is a payment that counts here, so an older one can be missing.");
  });

  it("says how far it looked and which other wallets it found for each", () => {
    const s = { read: 60, max_wallets: 60, max_steps: 3, end: "limit" as const, others: [] };
    expect(searchText({ ...s, end: "nothing_left", read: 1 })).toBe("OpenChainTrail also read 1 wallet you did not paste. No strong sign leads further.");
    expect(searchText(s)).toMatch(/60 wallets .* the most you allowed, so a longer way between yours can be missing/);
    expect(searchText({ ...s, end: "stopped" })).toMatch(/before you stopped it/);
    // The group's others are those between them, which have their own place.
    expect(view.search!.others).toHaveLength(2);
    const [own, ...rest] = furtherOthers(view);
    expect(rest).toEqual([]);
    expect(own).toMatchObject({ of: [asked[4]], count: 1 });
    expect(withThese(view, own!.others)).toHaveLength(6);
  });

  it("takes how far to look from the person, and offers more only where a limit ended the search", () => {
    expect(readReach("", " ")).toEqual(USUAL_REACH);
    expect(readReach("500", "10")).toEqual({ wallets: 500, steps: 10 });
    expect(readReach("0", "3")).toMatchObject({ field: "wallets" });
    expect(readReach("60", "51")).toMatchObject({ field: "steps", message: expect.stringMatching(/from 1 to 50/) });
    const s = { read: 60, max_wallets: 60, max_steps: 3, end: "limit" as const, others: [] };
    expect(furtherReach(s)).toEqual({ wallets: 300, steps: 3 });
    expect(furtherReach({ ...s, end: "step_limit" })).toEqual({ wallets: 60, steps: 6 });
    expect(furtherReach({ ...s, end: "nothing_left" })).toBeNull();
    expect(furtherReach({ ...s, max_wallets: 5000 })).toBeNull();
    expect(searchText({ ...s, end: "step_limit" })).toMatch(/further than the 3 steps out you allowed/);
    expect([reachTime(60), reachTime(300), reachTime(5000)]).toEqual(["about a minute", "about 5 minutes", "about 84 minutes"]);
  });

  it("names a service as the likely holder where one of them looks like one", () => {
    const groups = view.groups.map((g) => ({ ...g, maybe_service: true }));
    expect(headline({ ...view, groups })).toBe("4 of the 5 wallets probably have one holder, likely a service such as an exchange.");
  });

  it("names a service as a possible holder where the coins were swept into a busy address", () => {
    const groups = view.groups.map((g) => ({ ...g, swept_into: { address: asked[4]!, tx_count: 30_000 } }));
    expect(headline({ ...view, groups })).toBe("4 of the 5 wallets probably have one holder, possibly a service such as an exchange.");
    const two = { ...view, groups: [...groups, view.groups[0]!] };
    expect(headline(two)).toMatch(/each group probably with one holder\.$/);
  });

  it("names a service as a possible holder where many wallets were emptied in one go", () => {
    const groups = view.groups.map((g) => ({ ...g, emptied_among: 87 }));
    expect(headline({ ...view, groups })).toBe("4 of the 5 wallets probably have one holder, possibly a service such as an exchange.");
    expect(canBeWrong(["emptied_together"]).join(" ")).toMatch(/customers of a service.*stole the keys/);
  });

  it("says who took the change of whose payment", () => {
    const [a, b] = asked;
    const s = { ...view.links[0]!, kind: "change" as const, wallets: [a!, b!], change: b!, tx_count: 1 };
    expect(signText(s, marks(view))).toBe("Wallet 2 took the change of a payment by wallet 1.");
    expect(canBeWrong(["change"]).join(" ")).toMatch(/payment to two other people/);
  });

  it("says possibly where a group is of low confidence", () => {
    const low = view.groups.map((g) => ({ ...g, claim: { ...g.claim, confidence: "low" as const } })) as ConnectView["groups"];
    expect(headline({ ...view, groups: low })).toBe("4 of the 5 wallets possibly have one owner.");
  });

  it("draws a group together, a shared address once and strong links as strong", () => {
    const map = connectMap(view);
    expect(map.rows.map((r) => r.group)).toEqual([0, 0, 0, 0, 0, 0, null]);
    expect(map.hubs).toHaveLength(1);
    expect(map.hubs[0]).toMatchObject({ strong: true, others: 6 });
    // 1 to 4 by way of A and B, and the payment that joins nobody.
    expect(map.arcs.map((a) => a.strong).sort()).toEqual([false, true, true, true]);
    // No two rows and no two shared addresses touch.
    map.rows.slice(1).forEach((r, i) => expect(r.y - map.rows[i]!.y).toBeGreaterThanOrEqual(44));
  });

  it("keeps the wallets in the link, and runs only where the link says so", () => {
    const r = { page: "connect" as const, addresses: asked, run: true };
    expect(parseRoute(href(r))).toEqual(r);
    const far = { ...r, wallets: 500, steps: 10 };
    expect(parseRoute(href(far))).toEqual(far);
    const tron = { ...r, chain: "tron" as const };
    expect(parseRoute(href(tron))).toEqual(tron);
    expect(parseRoute("#/connect")).toEqual({ page: "connect" });
    expect(parseRoute(`#/connect?a=${asked[0]}`)).toEqual({ page: "connect", addresses: [asked[0]] });
  });
});
