import { describe, expect, it } from "vitest";
import { bareSeed, markTrail, trailMark, continuationTrail, externalHref, href, ownRoute, pageKey, pageTitle, paramsForAccountSeed, paramsForSeed, parseRoute, safeHref, sameAccountTrace, sameTrace } from "./route";
import { shortSeed } from "./format";

const T = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";

describe("how a trace went on is kept in its trail", () => {
  const A = `${"a".repeat(64)}:1`;
  it("marks the last seed once, the stronger word kept, and reads it back", () => {
    const chain = markTrail(A, "chain")!;
    expect(chain).toBe(`${A} [past a possible payout chain]`);
    expect(markTrail(chain, "chain")).toBe(chain);
    const service = markTrail(chain, "service")!;
    expect(service).toBe(`${A} [through a service]`);
    expect(markTrail(service, "chain")).toBe(service);
    expect([A, null, undefined, ""].map(trailMark)).toEqual([null, null, null, null]);
    expect(trailMark(`${chain} > ${A}`)).toBe("chain");
    expect(trailMark(`${chain} > ${service} > ${A}`)).toBe("service");
    // A look past a sweep is one trace; a trace on from it is past the service.
    const look = markTrail(A, "sweep")!;
    expect(trailMark(look)).toBe("sweep");
    expect(trailMark(`${look} > ${A}`)).toBe("service");
    // A Bitcoin sweep is found through a service: the look past it still opens as a look, and its page says so.
    expect(markTrail(service, "sweep")).toBe(look);
    expect(bareSeed(chain)).toBe(A);
    expect(paramsForSeed(bareSeed(chain), "forward")).toMatchObject({ vout: 1 });
    expect(shortSeed(chain)).toBe(shortSeed(A));
  });
});

describe("the person's word that a payment is theirs", () => {
  it("is carried by look-up pages and added to a trace link only when said", () => {
    const route = { page: "atrace" as const, chain: "tron" as const, params: { chain: "tron" as const, hash: T, to: "TX", direction: "forward" as const } };
    expect(href(ownRoute(route, true))).toContain("own=1");
    expect(href(ownRoute(route, false))).not.toContain("own=");
    expect(parseRoute(href({ page: "atx", chain: "tron", hash: T, own: true }))).toMatchObject({ page: "atx", own: true });
    expect(href({ page: "tx", txid: T, own: false })).not.toContain("own=");
  });
});

describe("trace links", () => {
  it("round-trip through href and parseRoute, including run", () => {
    const params = { txid: T, vout: 1, direction: "forward" as const, maxHops: 8, run: true, own: true };
    const r = parseRoute(href({ page: "trace", params }));
    expect(r.page).toBe("trace");
    if (r.page === "trace") expect(r.params).toMatchObject(params);
  });

  it("treat links that differ only in order, case, defaults or run as the same trace", () => {
    const a = parseRoute(`#/trace?dir=forward&txid=${T.toUpperCase()}&vout=1&run=1`);
    const b = parseRoute(`#/trace?txid=${T}&vout=1&dir=forward&hops=12&txs=150`);
    expect(a.page === "trace" && b.page === "trace" && sameTrace(a.params!, b.params!)).toBe(true);
  });

  it("tell different traces apart", () => {
    const base = { txid: T, direction: "forward" as const };
    expect(sameTrace(base, { ...base, vout: 1 })).toBe(false);
    expect(sameTrace(base, { ...base, direction: "backward" })).toBe(false);
    expect(sameTrace(base, { ...base, maxHops: 8 })).toBe(false);
  });
});

describe("traces as of a block", () => {
  it("are other traces than the same seed on today's chain", () => {
    const p = { txid: "a".repeat(64), direction: "forward" as const, run: true };
    expect(sameTrace(p, { ...p, asOf: 900_000 })).toBe(false);
    expect(sameTrace({ ...p, asOf: 900_000 }, { ...p, asOf: 900_000, run: false })).toBe(true);
    const r = parseRoute(href({ page: "trace", params: { ...p, asOf: 900_000 } }));
    expect(r.page === "trace" && r.params?.asOf).toBe(900_000);
  });
});

describe("continuations keep the whole trail", () => {
  it("adds the current seed to the chain it continued", () => {
    expect(continuationTrail({ seed: `${T}:1`, config: { continued_from: null } })).toBe(`${T}:1`);
    expect(continuationTrail({ seed: `${T}:2`, config: { continued_from: `${T}:1` } })).toBe(`${T}:1 > ${T}:2`);
  });

  it("starts over from a seed as the report writes it", () => {
    expect(paramsForSeed(`${T}:3`, "forward")).toMatchObject({ txid: T, vout: 3, direction: "forward", run: true });
    expect(paramsForSeed(`${T} → 1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2`, "backward")).toMatchObject({
      txid: T,
      to: "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
      direction: "backward",
    });
    expect(paramsForSeed("nope", "forward")).toBeNull();
  });
});

describe("account-chain links carry the chain", () => {
  const H = `0x${"ab".repeat(32)}`;
  const TO = "0x57efff6c3ef1891662c04adfd0fb92aeda736456";
  const USDT = "0xdac17f958d2ee523a2206206994597c13d831ec7";

  it("route transactions and addresses by chain; Bitcoin links are unchanged", () => {
    expect(parseRoute(`#/ethereum/tx/${H}`)).toEqual({ page: "atx", chain: "ethereum", hash: H });
    expect(parseRoute("#/tron/address/TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")).toEqual({
      page: "aaddress",
      chain: "tron",
      address: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
    });
    expect(href({ page: "atx", chain: "tron", hash: "cd".repeat(32) })).toBe(`#/tron/tx/${"cd".repeat(32)}`);
    expect(parseRoute(`#/tx/${T}`)).toEqual({ page: "tx", txid: T });
    expect(parseRoute(`#/trace?txid=${T}&dir=forward`).page).toBe("trace");
    // The start page says that such a link leads nowhere; the start page's own link says nothing.
    expect(parseRoute("#/solana/tx/abc")).toEqual({ page: "home", unknown: true });
    expect(parseRoute("#/tron/nothing/abc")).toEqual({ page: "home", unknown: true });
    for (const own of ["", "#", "#/", "#/home"]) expect(parseRoute(own)).toEqual({ page: "home" });
  });

  it("round-trip account traces with asset, rule, limits and continuation", () => {
    const params = {
      chain: "ethereum" as const,
      hash: H,
      to: TO,
      token: USDT,
      direction: "backward" as const,
      rule: "libr" as const,
      maxHops: 5,
      maxAddresses: 100,
      maxHistory: 5000,
      min: "0.5",
      checkAddresses: false,
      share: "340282366920938463463374607431768211455",
      mixed: H,
      from: `${H} → ${TO} (USDT)`,
      run: true,
    };
    const r = parseRoute(href({ page: "atrace", chain: "ethereum", params }));
    expect(r).toEqual({ page: "atrace", chain: "ethereum", params });
    expect(parseRoute("#/trace?chain=tron")).toEqual({ page: "atrace", chain: "tron", params: null });
    // Pro-rata is the default and not written; unknown rules are ignored.
    expect(href({ page: "atrace", chain: "ethereum", params: { ...params, rule: "pro_rata" } })).not.toContain("rule=");
    const odd = parseRoute(`#/trace?chain=ethereum&hash=${H}&to=${TO}&rule=everything&share=1.5`);
    expect(odd.page === "atrace" && odd.params?.rule).toBeUndefined();
    expect(odd.page === "atrace" && odd.params?.share).toBeUndefined();
  });

  it("treat links that differ only in case, defaults or run as the same account trace", () => {
    const a = { chain: "ethereum" as const, hash: H.toUpperCase().replace("0X", "0x"), to: TO.toUpperCase().replace("0X", "0x"), token: USDT, direction: "forward" as const, run: true };
    const b = { chain: "ethereum" as const, hash: H, to: TO, token: USDT, direction: "forward" as const, rule: "pro_rata" as const, maxHops: 8, maxAddresses: 60, maxHistory: 2000 };
    expect(sameAccountTrace(a, b)).toBe(true);
    expect(sameAccountTrace(a, { ...b, rule: "fifo" })).toBe(false);
    expect(sameAccountTrace(a, { ...b, token: undefined })).toBe(false);
  });

  it("start over from an account seed, finding the token by its symbol", () => {
    const tokens = [{ symbol: "USDT", contract: USDT }];
    expect(paramsForAccountSeed(`${H} → ${TO} (USDT)`, "ethereum", "forward", tokens)).toMatchObject({ hash: H, to: TO, token: USDT });
    expect(paramsForAccountSeed(`${H} → ${TO} (ETH)`, "ethereum", "forward", tokens)?.token).toBeUndefined();
    expect(paramsForAccountSeed(`${H} → ${TO} (USDC)`, "ethereum", "forward", tokens)).toBeNull();
    expect(paramsForAccountSeed("nope", "ethereum", "forward", tokens)).toBeNull();
    // Two contracts under one symbol (a look-alike): the seed's own is not known, no link.
    const lookAlike = [...tokens, { symbol: "USDT", contract: "0x" + "1".repeat(40) }];
    expect(paramsForAccountSeed(`${H} → ${TO} (USDT)`, "ethereum", "forward", lookAlike)).toBeNull();
    expect(paramsForAccountSeed(`${H} → ${TO} (USDT)`, "ethereum", "forward", [...tokens, { symbol: "USDT", contract: USDT.toUpperCase().replace("0X", "0x") }])).toMatchObject({ token: USDT });
  });
});

describe("links to a lead of a saved trace", () => {
  it("number the lead from 1, as the screen does, and round-trip", () => {
    const h = href({ page: "ctrace", id: "2026-12-10-abc123", trace: "t2", lead: 0 });
    expect(h).toContain("?lead=1");
    expect(parseRoute(h)).toEqual({ page: "ctrace", id: "2026-12-10-abc123", trace: "t2", lead: 0 });
    expect(parseRoute(href({ page: "ctrace", id: "2026-12-10-abc123", trace: "t2" }))).toEqual({
      page: "ctrace",
      id: "2026-12-10-abc123",
      trace: "t2",
    });
  });

  it("ignore a lead number that is not one", () => {
    const r = parseRoute("#/case/2026-12-10-abc123/trace/t2?lead=0");
    expect(r.page === "ctrace" && r.lead).toBe(undefined);
  });
});

describe("glossary links", () => {
  it("open the glossary, or one of its words", () => {
    expect(parseRoute("#/glossary")).toEqual({ page: "glossary" });
    expect(href({ page: "glossary" })).toBe("#/glossary");
    const r = { page: "glossary" as const, term: "peel-chain" };
    expect(href(r)).toBe("#/glossary/peel-chain");
    expect(parseRoute(href(r))).toEqual(r);
  });
});

describe("safe link targets", () => {
  it("keeps the app's own pages and web pages, refuses other schemes", () => {
    expect(safeHref("#/tx/abc")).toBe("#/tx/abc");
    expect(safeHref("https://example.org/a")).toBe("https://example.org/a");
    expect(safeHref("javascript:alert(1)")).toBeUndefined();
    expect(safeHref("JavaScript:alert(1)")).toBeUndefined();
    expect(safeHref("data:text/html,x")).toBeUndefined();
    expect(safeHref(undefined)).toBeUndefined();
    expect(externalHref("#/tx/abc")).toBeUndefined();
    expect(externalHref("http://example.org")).toBe("http://example.org/");
    expect(externalHref("not a url")).toBeUndefined();
  });
});

describe("accuracy links", () => {
  it("open the Accuracy page, or one measured row", () => {
    expect(parseRoute("#/accuracy")).toEqual({ page: "accuracy" });
    expect(href({ page: "accuracy" })).toBe("#/accuracy");
    const r = { page: "accuracy" as const, row: "coinjoin-wasabi-1x" };
    expect(href(r)).toBe("#/accuracy/coinjoin-wasabi-1x");
    expect(parseRoute(href(r))).toEqual(r);
  });
});

describe("settings links", () => {
  it("open Settings, or one part of it", () => {
    expect(href({ page: "settings" })).toBe("#/settings");
    expect(parseRoute("#/settings")).toEqual({ page: "settings" });
    expect(href({ page: "settings", section: "privacy-tron" })).toBe("#/settings/privacy-tron");
    expect(parseRoute("#/settings/privacy-tron")).toEqual({ page: "settings", section: "privacy-tron" });
  });
});

describe("malformed links", () => {
  it("do not throw on a broken percent escape", () => {
    expect(() => parseRoute("#/address/%E0%A4")).not.toThrow();
    expect(parseRoute("#/address/%E0%A4")).toEqual({ page: "address", address: "%E0%A4" });
    expect(parseRoute("#/address/bc1q%41")).toEqual({ page: "address", address: "bc1qA" });
  });
});

describe("page titles and page changes", () => {
  it("name the page, never an address, hash or case", () => {
    expect(pageTitle(parseRoute("#/"))).toBe("OpenChainTrail");
    expect(pageTitle(parseRoute("#/cases"))).toBe("Cases · OpenChainTrail");
    expect(pageTitle(parseRoute("#/case/abc"))).toBe("Case · OpenChainTrail");
    expect(pageTitle(parseRoute(`#/tx/${T}`))).toBe("Bitcoin transaction · OpenChainTrail");
    expect(pageTitle(parseRoute(`#/tron/tx/${T}`))).toBe("Tron transaction · OpenChainTrail");
    expect(pageTitle(parseRoute(`#/trace?chain=ethereum&hash=0x${T}&to=0x${"1".repeat(40)}`))).toBe("Ethereum trace · OpenChainTrail");
    for (const h of [`#/tx/${T}`, "#/case/abc/trace/t1", "#/address/bc1qxyz"]) expect(pageTitle(parseRoute(h))).not.toMatch(/abc|t1|bc1|fc78/);
  });

  it("tell another page from new parameters on the same page", () => {
    const a = parseRoute(`#/trace?txid=${T}&vout=1&dir=forward`);
    const b = parseRoute(`#/trace?txid=${T}&vout=0&dir=backward&run=1`);
    expect(pageKey(a)).toBe(pageKey(b));
    expect(pageKey(parseRoute("#/glossary/lead"))).toBe(pageKey(parseRoute("#/glossary")));
    expect(pageKey(parseRoute("#/case/a"))).not.toBe(pageKey(parseRoute("#/case/b")));
    expect(pageKey(parseRoute("#/cases"))).not.toBe(pageKey(parseRoute("#/labels")));
  });
});

describe("labels links", () => {
  it("carry the chain of the address where the link knows it", () => {
    const a = "0x00000000000000000000000000000000000000aa";
    expect(parseRoute(href({ page: "labels", address: a, chain: "base" }))).toEqual({ page: "labels", address: a, chain: "base" });
    expect(parseRoute(href({ page: "labels", address: a }))).toEqual({ page: "labels", address: a });
    expect(parseRoute(`#/labels?address=${a}&chain=polygon`)).toEqual({ page: "labels", address: a });
  });

  it("open on the withdrawal form with its chain chosen (ADR-0086)", () => {
    expect(href({ page: "labels", withdrawal: "tron" })).toBe("#/labels?withdrawal=tron");
    expect(parseRoute("#/labels?withdrawal=tron")).toEqual({ page: "labels", withdrawal: "tron" });
    expect(parseRoute("#/labels?withdrawal=polygon")).toEqual({ page: "labels" });
  });
});

describe("traces past a service (ADR-0077)", () => {
  it("a look past a sweep and a trace through a service keep their marks in the link", () => {
    const btc = { page: "trace" as const, params: { txid: "a".repeat(64), to: "1BoatSLRHtKNngkdXEeobR76b53LETtpyT", direction: "forward" as const, maxHops: 1, look: true, through: true } };
    const back = parseRoute(href(btc));
    expect(back.page === "trace" && back.params?.look && back.params.through && back.params.maxHops).toBe(1);
    expect(href(btc)).toContain("via=service");
    const acc = {
      page: "atrace" as const,
      chain: "tron" as const,
      params: { chain: "tron" as const, hash: "b".repeat(64), to: "TWzSiPtNaievW4n7ibFNkVK2ZSPkKBqchq", direction: "forward" as const, through: true },
    };
    const a = parseRoute(href(acc));
    expect(a.page === "atrace" && a.params?.through && !a.params.look).toBe(true);
    const chained = parseRoute(href({ ...btc, params: { ...btc.params, look: undefined, through: undefined, chained: true } }));
    expect(chained).toMatchObject({ params: { chained: true, through: undefined, matched: undefined } });
    const plain = parseRoute(href({ ...btc, params: { ...btc.params, look: undefined, through: undefined } }));
    expect(plain.page === "trace" && (plain.params?.look ?? plain.params?.through)).toBeFalsy();
  });
});

describe("saying of the trace on the page that it is one's own payment", () => {
  it("is the same trace with own set, and nothing where it is said or the page is no trace", async () => {
    const { ownHref } = await import("./route");
    const btc = "#/trace?txid=" + "ab".repeat(32) + "&dir=forward&vout=1&run=1";
    const own = ownHref(btc)!;
    expect(parseRoute(own)).toEqual({ ...parseRoute(btc), params: { ...(parseRoute(btc) as { params: object }).params, own: true } });
    expect(ownHref(own)).toBeNull();
    const eth = "#/trace?chain=ethereum&hash=0x" + "cd".repeat(32) + "&to=0x" + "12".repeat(20) + "&dir=forward&run=1";
    expect(ownHref(eth)).toMatch(/own=1/);
    expect(ownHref("#/tx/" + "ab".repeat(32))).toBeNull();
    expect(ownHref("#/")).toBeNull();
  });
});

describe("a link inside the app", () => {
  it("stays inside it whatever text it carries: no page's link can name a script or another site", () => {
    const bad = "javascript:alert(1)//\"><img src=x onerror=alert(1)>#/&run=1";
    const account = { chain: "ethereum" as const, hash: bad, to: bad, token: bad, direction: "forward" as const, min: bad, share: bad, mixed: bad, from: bad };
    const bitcoin = { txid: bad, to: bad, direction: "forward" as const, minBtc: bad, mixed: bad, from: bad };
    const routes: Parameters<typeof href>[0][] = [
      { page: "home" },
      { page: "address", address: bad },
      { page: "tx", txid: bad },
      { page: "trace", params: null },
      { page: "trace", params: bitcoin },
      { page: "atx", chain: "tron", hash: bad },
      { page: "aaddress", chain: "tron", address: bad },
      { page: "atrace", chain: "ethereum", params: null },
      { page: "atrace", chain: "ethereum", params: account },
      { page: "labels", address: bad },
      { page: "settings", section: bad },
      { page: "glossary", term: bad },
      { page: "accuracy", row: bad },
      { page: "connect", addresses: [bad, bad], run: true },
      { page: "cases" },
      { page: "case", id: bad },
      { page: "ctrace", id: bad, trace: bad },
    ];
    for (const r of routes) {
      const link = href(r);
      expect(link).toMatch(/^#\//);
      expect(link).not.toMatch(/[<>"\s]/);
      expect(new URL(link, "https://app.invalid/").origin).toBe("https://app.invalid");
    }
  });
});
