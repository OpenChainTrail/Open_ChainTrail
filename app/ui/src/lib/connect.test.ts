import { describe, expect, it } from "vitest";
import type { ConnectLinkView, ConnectView } from "../api/types";
import demo from "../../fixtures/synthetic-btc_connect.json";
import dealings from "../../fixtures/synthetic-eth_connect.json";
import tronDemo from "../../fixtures/synthetic-tron_connect.json";
import { type MapArc, USUAL_REACH, caution, connectMap, furtherOthers, furtherReach, headline, limits, marks, outsiders, ownerText, pastedAddresses, pastedChain, reachTime, readReach, setAsideText, signName, signWallets, spokenAnswer, withThese } from "./connect";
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

  const dealt = dealings as unknown as ConnectView;
  const tron = tronDemo as unknown as ConnectView;

  it("joins nobody on Ethereum", () => {
    expect(headline(dealt)).toBe("Only weak links between these wallets.");
    expect(caution(dealt)).toBe("One owner is not shown.");
    expect(connectMap(dealt).arcs.every((a) => !a.strong)).toBe(true);
    expect(setAsideText({ why: "contract", address: "0x1", used_by: [dealt.addresses[0]!.address] }, marks(dealt))).toBe("Wallet 1 used one contract.");
  });

  it("says of one key on Tron that it signed for them, never that they have one owner", () => {
    const [a, b, c] = dealt.addresses.map((x) => x.address) as [string, string, string];
    const claim = { kind: "inference", heuristic: "connect.one_key", confidence: "high", evidence: [] as string[] } satisfies ConnectLinkView["claim"];
    const key = { ...dealt.links[0]!, kind: "one_key" as const, wallets: [a, b], via: "T1", payer: null, claim };
    const group = { ...view.groups[0]!, members: [a, b], between: [], claim, maybe_service: false, swept_into: null, emptied_among: null };
    const some = { ...dealt, chain: "tron" as const, answer: "some" as const, links: [key], groups: [group] };
    expect(headline(some)).toBe("2 of the 3 wallets are connected.");
    expect(ownerText(some, group)).toBe("One key signed for them");
    expect(caution(some)).toBe("A service can hold this key.");
    const all = { ...group, members: [a, b, c] };
    expect(ownerText({ ...some, groups: [all], links: [key, { ...key, wallets: [b, c] }] }, all)).toBe("Shared keys signed for them");
    expect(connectMap(some).hubs[0]).toMatchObject({ kind: "one_key", strong: true });
    // On Bitcoin the key is behind two forms of one address (ADR-0133): a line between the two, without an arrow.
    expect(connectMap({ ...some, links: [{ ...key, via: null }] }).arcs).toMatchObject([{ kind: "one_key", heads: [], lane: 0 }]);
  });

  it("says that one Tron account has full control over another, as a fact that joins nobody", () => {
    const [a, b, c] = tron.addresses.map((x) => x.address) as [string, string, string];
    expect(tron.controls).toEqual([{ holder: a, over: c, own_key: false }]);
    expect(tron.groups).toEqual([]);
    expect(headline(tron)).toBe("Wallet 1 has full control over wallet 3.");
    expect(spokenAnswer(tron)).toBe(headline(tron));
    expect(caution(tron)).toBe("If its owner did not set this up, wallet 3 is taken over.");
    expect(headline({ ...tron, controls: [tron.controls[0]!, { holder: a, over: b, own_key: true }] })).toBe("Wallet 1 has full control over wallets 2 and 3.");
    expect(headline({ ...tron, controls: [tron.controls[0]!, { holder: c, over: b, own_key: true }] })).toBe("2 of the 3 wallets are under another's full control.");
    // The drawing shows it once for the two, with the arrow at the one controlled.
    const arcs = connectMap(tron).arcs.filter((l) => l.kind === "control");
    expect(arcs).toHaveLength(1);
    expect([arcs[0]!.a, arcs[0]!.b].sort()).toEqual([a, c].sort());
    expect(arcs[0]).toMatchObject({ strong: true, heads: [arcs[0]!.a === c ? "a" : "b"] });
  });

  it("answers in one sentence, with who holds them beside it as likely", () => {
    expect(headline(view)).toBe("4 of the 5 wallets are connected.");
    expect(ownerText(view, view.groups[0]!)).toBe("Likely one owner");
    expect(outsiders(view)).toEqual([asked[4]]);
    expect(caution(view)).toBeNull();
    expect(spokenAnswer(view)).toBe("4 of the 5 wallets are connected. Likely one owner: inferred, medium confidence.");
  });

  it("says possibly where a group is of low confidence", () => {
    const groups = view.groups.map((g) => ({ ...g, claim: { ...g.claim, confidence: "low" as const } })) as ConnectView["groups"];
    expect(headline({ ...view, groups })).toBe("4 of the 5 wallets are possibly connected.");
    expect(ownerText(view, groups[0]!)).toBe("Possibly one owner");
  });

  it("never says that wallets are not connected", () => {
    const none = { ...view, answer: "none_found" as const, groups: [], links: [], waves: [] };
    expect(headline(none)).toBe("No link found between these wallets.");
    expect(caution(none)).toBe("A link can still exist.");
    expect(connectMap(none).arcs).toEqual([]);
  });

  it("names a service as the possible holder wherever something points to one", () => {
    const g = view.groups[0]!;
    const is = (change: Partial<typeof g>) => ({ ...view, groups: [{ ...g, ...change }] });
    for (const change of [{ maybe_service: true }, { swept_into: { address: asked[4]!, tx_count: 30_000 } }, { emptied_among: 87 }]) {
      const v = is(change);
      expect(ownerText(v, v.groups[0]!)).toMatch(/service$/);
      expect(caution(v)).toBe("These can be customers of one service.");
    }
  });

  it("names each link by what happened, and who sent to whom", () => {
    const emptied = view.links.filter((s) => s.kind === "emptied_together");
    expect(emptied).toHaveLength(1);
    expect([signName(emptied[0]!), signWallets(emptied[0]!, m)]).toEqual(["Emptied into one wallet", "Wallets 1, 2 and 3"]);
    const spent = view.links[0]!;
    expect([signName(spent), signWallets(spent, m)]).toEqual(["Spent together", "Wallets 1 and A"]);
    expect(signName({ ...spent, tx_count: 3 })).toBe("Spent together, 3 times");
    const paid = view.links.filter((s) => s.kind === "paid");
    expect(paid.every((s) => s.payer !== null && signWallets(s, m).startsWith(`Wallet ${m.get(s.payer)} to `))).toBe(true);
    expect(signWallets({ ...paid[0]!, payer: null, both_ways: true }, m)).toBe("Wallets 4 and 5");
    const [a, b] = asked;
    expect(signWallets({ ...spent, kind: "change", wallets: [a!, b!], change: b! }, m)).toBe("Wallet 1 to wallet 2");
  });

  it("says what was shared and not counted, and what was not read", () => {
    expect(setAsideText(view.set_aside[0]!, m)).toBe("Wallets 1, 2 and 5 used Example Exchange.");
    const of = { txids: ["a", "b"], tx_count: 90, used_by: asked.slice(0, 2) };
    expect(setAsideText({ why: "trade", ...of }, m)).toBe("Wallets 1 and 2 signed what looks like a purchase together 90 times.");
    // A count the source cut off is a lower bound, on this page too.
    const busy = { why: "busy", address: "0x1", tx_count: 1000, used_by: asked.slice(0, 2) } as const;
    expect(setAsideText({ ...busy, at_least: true }, m)).toBe("Wallets 1 and 2 used one busy address (at least 1,000 transactions).");
    expect(setAsideText(busy, m)).toBe("Wallets 1 and 2 used one busy address (1,000 transactions).");
    expect(setAsideText({ why: "coin_join", ...of, tx_count: 1 }, m)).toBe("Wallets 1 and 2 mixed coins together (CoinJoin).");
    expect(limits(view)).toEqual([]);
    const cut = { ...view, addresses: view.addresses.map((a, i) => (i === 0 ? { ...a, whole: false, read: 200, tx_count: 950 } : a)), not_looked_at: 2 };
    expect(limits(cut)).toEqual(["Older payments of wallet 1 were not read.", "Not every route was checked."]);
    expect(limits({ ...view, search: { ...view.search!, end: "limit" } })).toEqual(["Not every route was checked."]);
  });

  it("lists the other wallets each leads to", () => {
    // The group's others are those between them, which have their own place.
    expect(view.search!.others).toHaveLength(2);
    const [own, ...rest] = furtherOthers(view);
    expect(rest).toEqual([]);
    expect(own).toMatchObject({ of: [asked[4]], count: 1 });
    expect(withThese(view, own!.others)).toHaveLength(6);
  });

  it("draws those with a link under each other, arrows only where money went", () => {
    const map = connectMap(view);
    expect(map.rows.map((r) => r.mark)).toEqual(["3", "2", "1", "A", "B", "4", "5"]);
    expect(map.rows.map((r) => r.group)).toEqual([0, 0, 0, 0, 0, 0, null]);
    expect(map.hubs).toMatchObject([{ strong: true, others: 6 }]);
    const line = (l: MapArc) => `${m.get(l.a)}${l.heads.includes("a") ? "<" : "-"}${l.heads.includes("b") ? ">" : "-"}${m.get(l.b)}`;
    expect(map.arcs.filter((l) => l.strong).map(line)).toEqual(["1--A", "A--B", "B--4"]);
    for (const l of map.arcs.filter((x) => x.kind === "paid")) {
      const s = view.links.find((x) => x.kind === "paid" && x.wallets.includes(l.a) && x.wallets.includes(l.b))!;
      expect(l.heads).toEqual([s.payer === l.a ? "b" : "a"]);
    }
    expect(map.arcs.every((l) => l.lane === 0)).toBe(true);
    map.rows.slice(1).forEach((r, i) => expect(r.y - map.rows[i]!.y).toBeGreaterThanOrEqual(98));
  });

  it("sets lines between wallets that are not neighbours side by side", () => {
    const [a, b, c, d] = asked as [string, string, string, string];
    const star = [b, c, d].map((x) => ({ ...view.links[0]!, wallets: [a, x], via: null }));
    const map = connectMap({ ...view, groups: [{ ...view.groups[0]!, members: [a, b, c, d], between: [] }], links: star, waves: [] });
    expect(map.arcs).toHaveLength(3);
    const bowed = map.arcs.filter((l) => l.lane > 0).map((l) => l.lane);
    expect(new Set(bowed).size).toBe(bowed.length);
  });

  it("numbers those asked about as they were pasted", () => {
    expect(asked.map((a) => m.get(a))).toEqual(["1", "2", "3", "4", "5"]);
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
    expect([reachTime(60), reachTime(300), reachTime(5000)]).toEqual(["about a minute", "about 5 minutes", "about 84 minutes"]);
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
