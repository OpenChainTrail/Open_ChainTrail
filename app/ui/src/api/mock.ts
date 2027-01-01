// Mock mode (`?mock=1`): answers from responses recorded from the real service.
// Lets the app be demoed and its UI tested without network access.
//
// Ethereum and Tron: real recordings (fixtures/eth_*.json, tron_*.json; the court cases of
// docs/TRACING.md §7) answer requests for their own transaction or address; everything else
// gets the *synthetic* answers (fixtures/synthetic-*.json: the real service and trace engine
// on made-up chain data, crates/ct-service/examples/synthetic_ui_fixtures.rs). Real swaps
// and the Poison rule: WETH received by 0x6462…30f9 and unwrapped into ether
// (fixtures/eth_*weth*.json, pro-rata and Poison, ADR-0021). An Ethereum trace asked for with
// more starts (ADR-0095) gets the synthetic trace from several starts
// (fixtures/synthetic-eth_trace_several*.json).

import type { AccountTraceView, CheckScope, Commands, DepositCodeView, FreezeView, LabelUpdateView, LabelView, Verification, WorthRequest } from "./types";
import status from "../../fixtures/status.json";
import resolveAddress from "../../fixtures/resolve_address.json";
import address from "../../fixtures/btc_address.json";
import txCoinjoin from "../../fixtures/btc_tx_coinjoin.json";
import txPayment from "../../fixtures/btc_tx_payment.json";
import txColonial from "../../fixtures/btc_tx_colonial.json";
import traceForward from "../../fixtures/btc_trace_forward.json";
import traceBackward from "../../fixtures/btc_trace_backward.json";
import labelLookup from "../../fixtures/label_lookup.json";
import labelPacks from "../../fixtures/label_packs.json";
import ethTxPayment from "../../fixtures/synthetic-eth_tx_payment.json";
import ethTxSwap from "../../fixtures/synthetic-eth_tx_swap.json";
import ethTxFailed from "../../fixtures/synthetic-eth_tx_failed.json";
import tronTxPayment from "../../fixtures/synthetic-tron_tx_payment.json";
import ethAddress from "../../fixtures/synthetic-eth_address.json";
import ethAddressPage2 from "../../fixtures/synthetic-eth_address_page2.json";
import tronAddress from "../../fixtures/synthetic-tron_address.json";
import ethTxExchange10 from "../../fixtures/eth_tx_exchange10.json";
import ethAddressDp171 from "../../fixtures/eth_address_dp171.json";
import ethTxWeth from "../../fixtures/eth_tx_weth.json";
import ethAddressWeth from "../../fixtures/eth_address_weth.json";
import tronTxHamas from "../../fixtures/tron_tx_hamas.json";
import tronAddressTp36 from "../../fixtures/tron_address_tp36.json";
import tronTxSdny from "../../fixtures/tron_tx_sdny.json";

/** Real account traces, by seed transaction, direction and rule (loaded only when asked for). */
const REAL_TRACES: Record<string, () => Promise<{ default: unknown }>> = {
  "0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b|forward|pro_rata": () =>
    import("../../fixtures/eth_trace_exchange10.json"),
  "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23|forward|pro_rata": () =>
    import("../../fixtures/tron_trace_hamas.json"),
  // A payment to a busy wallet over the history limit, read in part, with swaps that paid other addresses.
  "0d73217df04c30ac97803ad62b04ee78f468111f720ff7f4835c98f876f193ca|forward|pro_rata": () =>
    import("../../fixtures/tron_trace_in_part.json"),
  "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6|backward|pro_rata": () =>
    import("../../fixtures/tron_trace_sdny.json"),
  "0xd767154f10f230c65ed4e4d1816322867a182215ac2d24bc19be1a5a3ff052e3|forward|pro_rata": () =>
    import("../../fixtures/eth_trace_weth.json"),
  "0xd767154f10f230c65ed4e4d1816322867a182215ac2d24bc19be1a5a3ff052e3|forward|poison": () =>
    import("../../fixtures/eth_trace_weth_poison.json"),
  "0xf0de01649de748d61a853d5a7b3da06da6430e29759764b62341bd5f3f7c237b|forward|pro_rata": () =>
    import("../../fixtures/eth_trace_bridge.json"),
  "0xd5c58445dc6fbf48d3c767622a0e2c2cf3d9024665eabe7346376b693345ab4e|forward|pro_rata": () =>
    import("../../fixtures/op_trace_withdrawal.json"),
  // USDC paid to an app's contract, which burned a part of it through Circle's CCTP in the same
  // transaction, and the trace on Arbitrum One where it was minted (ADR-0117).
  "0xe35477890b4f6d3e56d30e6607e102e75772a7b5266b0a030f116600869fe8cc|forward|pro_rata": () =>
    import("../../fixtures/eth_trace_cctp.json"),
  "0xaa0d5d1db6af0742fb8007e7282f67994f1018bd9ab31d1db77e4d5999109b5c|forward|pro_rata": () =>
    import("../../fixtures/arb_trace_cctp.json"),
  // Ether paid into SideShift and the payment out on Tron possibly made for it (ADR-0134): real
  // amounts and times, made-up addresses and ids.
  "0x22562bfa644a259de9060763a78817b0ea33460c5618374845ba30d5c20e8784|forward|pro_rata": () =>
    import("../../fixtures/synthetic-eth_trace_payout_match.json"),
  // Another one, with a made-up row of SideShift's own list for it (ADR-0143).
  "0x84cd7e30f2c1b0d452aeb8075d814baa6c813447461715b37ffba0eee423ac40|forward|pro_rata": () =>
    import("../../fixtures/synthetic-eth_trace_payout_listed.json"),
  // USDT paid into NEAR Intents, and the note the service gives for it from saved answers: paid
  // out on Tron (ADR-0125).
  "0xe82da1bd1b72ad1ff21ad61baa417db2606bf3e28b10059d149d2236adf24875|forward|pro_rata": () =>
    import("../../fixtures/synthetic-eth_trace_near_intents.json"),
  // Made-up payments into a contract that has a listed code (ADR-0127), as the service answers.
  "0x1d6e90b34fa7c258e0b9437d6a1cf825940be37d5f8a62c1047e9bd35a8f60c2|forward|pro_rata": () =>
    import("../../fixtures/synthetic-eth_trace_deposit_code.json"),
  // Made-up payments to a Tron address whose key also runs a labelled one on Ethereum (ADR-0133).
  "4f0c9ad2e7b1683d5ca47e20f9381bb6d57e0a9c24f8163be0d97a5c18e362f4|forward|pro_rata": () =>
    import("../../fixtures/synthetic-tron_trace_same_key.json"),
  // A made-up payment that still lies at an address one company's wallet lent energy to (ADR-0150).
  "5c08b1f7e92da346701bce58d3f94a6207e1bd85c6ea3f1940572bd86cf0a913|forward|pro_rata": () =>
    import("../../fixtures/synthetic-tron_trace_fee_payer.json"),
};

/** That address, for its page. */
const SAME_KEY_ADDRESS = "TMCEEC2ozPtHbzbJ53LaPMcuQQw8YAszo4";

/** The labels the recorded traces show at an address. */
async function labelsInTraces(chain: string, address: string): Promise<LabelView[]> {
  const { toTrace, traceLabels } = await import("../lib/model");
  const found = new Map<string, LabelView>();
  for (const load of Object.values(REAL_TRACES)) {
    const t = toTrace((await load()).default as AccountTraceView);
    if (t.chain !== chain) continue;
    for (const { address: at, entity, category, claim } of traceLabels(t)) {
      if (at.toLowerCase() !== address.trim().toLowerCase() || claim.kind !== "attribution") continue;
      const { source: pack, confidence, url, as_of } = claim;
      const unsaid = { note: null, basis: null, role: null, listed_from: null, listed_to: null };
      found.set(pack, { entity, category, category_name: category.replaceAll("_", " "), confidence, pack, source: url ?? "", as_of: as_of ?? null, ...unsaid });
    }
  }
  return [...found.values()];
}

/** That contract's page: what the service says of its code. */
/** Made-up addresses that the demo works out whose they likely are: a customer's, a company's own (ADR-0190, ADR-0197). */
const WHOSE_ADDRESS = "0x7be1c40d92a65f3e18d07b4c2f9a6e5d3081bc74";
const OWN_WALLET = "0x3c52e8a90b7f146d08e9a1b5f7c2d640938eab1f";
const DEPOSIT_CONTRACT = "0x2e70b9c4583fd16a7b0498ecf2d35a61c80fe41d";
const DEPOSIT_CODE: DepositCodeView = {
  label: {
    entity: "Example Exchange",
    category: "exchange",
    category_name: "exchange",
    confidence: "high",
    pack: "synthetic-demo",
    source: "https://example.org",
    as_of: "2026-12-22",
    note: null,
    basis: null,
    role: null,
    listed_from: null,
    listed_to: null,
    caution: null,
  },
  confidence: "medium",
  pays: "0xd8074ae3b16c95f20ea94d7c63b05182f9c6e73a",
  contracts: 52400,
  paying: 465,
  as_of: "2026-12-22",
};

/** Real Tron transactions (ids look like Bitcoin ones: these are answered as Tron). */
const REAL_TRON_TXS = new Map<string, unknown>([
  [tronTxHamas.hash, tronTxHamas],
  [tronTxSdny.hash, tronTxSdny],
]);
const TRON_TXS = new Set([tronTxPayment.hash, ...REAL_TRON_TXS.keys()]);

const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** The service's answer for an id the chain does not have (`crates/ct-service/src/error.rs`). */
const NOT_FOUND = { kind: "not_found", message: "Not found on the blockchain (check for a typo)." };

/** Recorded traces, marked as holding their facts so "Check secondary source" can be shown in demo mode. */
function withEvidence(view: unknown): unknown {
  const v = view as { data?: Record<string, unknown> | null };
  return v.data ? { ...v, data: { ...v.data, evidence: "demo" } } : view;
}

/** Demo mode keeps a key only in memory, and never sends it anywhere. */
let mockAlchemyKey: string | null = null;
let mockInfuraKey: string | null = null;
let mockTronGridKey: string | null = null;
let mockFastNearKey: string | null = null;
let mockBlockscoutKey: string | null = null;
let mockProxy: string | null = null;
let mockDamaged = new URLSearchParams(typeof window === "undefined" ? "" : window.location.search).has("damaged");
const RELEASES_PAGE = "https://github.com/OpenChainTrail/Open_ChainTrail/releases";

/** The demo's labels (ADR-0130): a label file fetched two days ago. `&labels=` shows another state:
 * `first` a copy that has never looked, `failed`, `newer` labels only a newer version reads, `version`
 * a newer version is out, `off` switched off, `served` in a browser, `none` a build that fetches none. */
let labelUpdate: LabelUpdateView | null = null;
const labels = (): LabelUpdateView => (labelUpdate ??= mockLabelUpdate(new URLSearchParams(window.location.search).get("labels")));

function mockLabelUpdate(state: string | null): LabelUpdateView {
  const now = Math.floor(Date.now() / 1000);
  const day = 86_400;
  const version = { version: "0.9.0", published: new Date((now - 3 * day) * 1000).toISOString().slice(0, 10), page: RELEASES_PAGE };
  const usual: LabelUpdateView = {
    available: true,
    automatic: true,
    by_itself: true,
    labels_of: now - 5 * day,
    in_use: { edition: now - 2 * day, labels_of: now - 5 * day, commit: "0123456789abcdef0123456789abcdef01234567", packs: 137, changed: 9, kept_built_in: 0 },
    looking: false,
    last_look: { at: now - 2 * day, outcome: "new", detail: null },
    next_look: now + 5 * day,
    to_say: false,
    newer_version: null,
  };
  const builtIn = { ...usual, labels_of: now - 20 * day, in_use: null };
  switch (state) {
    case "first":
      return { ...builtIn, last_look: null, next_look: now + 3_600, to_say: true };
    case "failed":
      return { ...usual, last_look: { at: now - 7_200, outcome: "failed", detail: "GitHub has no file labels.json there" }, next_look: now + 4 * 3_600 };
    case "newer":
      return { ...usual, last_look: { at: now - day, outcome: "needs_newer_version", detail: null }, newer_version: version };
    case "version":
      return { ...usual, in_use: { ...usual.in_use!, kept_built_in: 2 }, newer_version: version };
    case "off":
      return { ...usual, automatic: false, next_look: null };
    case "served":
      return { ...usual, by_itself: false, next_look: null };
    case "none":
      return { ...builtIn, available: false, last_look: null, next_look: null };
    default:
      return usual;
  }
}

/** Packs the demo shows as fetched while its label file is in use. */
const DEMO_FETCHED = new Set(["list-039", "list-046", "ofac-sdn"]);

/** `&keychain=locked`: the saved keys are in a keychain that does not open; `&keychain=none`: there is none. */
let mockKeychain = new URLSearchParams(typeof window === "undefined" ? "" : window.location.search).get("keychain");

function mockSettings() {
  return {
    alchemy_key_set: mockAlchemyKey !== null,
    alchemy_key_end: mockAlchemyKey?.slice(-2) ?? null,
    infura_key_set: mockInfuraKey !== null,
    infura_key_end: mockInfuraKey?.slice(-2) ?? null,
    trongrid_key_set: mockTronGridKey !== null,
    trongrid_key_end: mockTronGridKey?.slice(-2) ?? null,
    fastnear_key_set: mockFastNearKey !== null,
    fastnear_key_end: mockFastNearKey?.slice(-2) ?? null,
    blockscout_key_set: mockBlockscoutKey !== null,
    blockscout_key_end: mockBlockscoutKey?.slice(-2) ?? null,
    proxy: mockProxy,
    // The proxy applies when the app starts: this page's run uses none.
    proxy_in_use: null,
    // `&proxyunusable=1`: as when the saved proxy could not be used at start.
    proxy_unusable: new URLSearchParams(window.location.search).has("proxyunusable"),
    // As the app: a proxy saved while the run connects another way stops the run's lookups.
    proxy_pending: mockProxy !== null,
    keychain_name: "your desktop's keyring",
    keys_in_keychain: mockKeychain === null,
    ...(mockKeychain === "locked" ? { keychain_problem: "it did not open (it is locked, or opening it was refused)" } : {}),
    // `&damaged=1`: as with a settings file that cannot be read.
    ...(mockDamaged ? { damaged_in: "the data folder", proxy_unusable: true } : {}),
  };
}

/** A verification in demo mode: no network, so nothing is really checked. */
function mockVerification(): Verification {
  return {
    chain: "bitcoin",
    sources: ["demo data (no network)"],
    verified_at: Math.floor(Date.now() / 1000),
    trace_tip: null,
    transactions: { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 },
    spends: { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 },
    addresses: { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 },
    histories: { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 },
    findings: [],
    gaps: [
      "demo mode: no source is asked",
    ],
  };
}

/** As the service's `key_from_paste` (ADR-0042): a pasted endpoint address of the provider's own
 * host gives its key. */
function mockKeyFromPaste(pasted: string, domain: string, marker: string): string {
  const t = String(pasted).trim();
  try {
    const u = new URL(t.replace(/^wss?:/i, "https:"));
    const host = u.hostname.toLowerCase();
    if (host !== domain && !host.endsWith(`.${domain}`)) return t;
    const parts = u.pathname.split("/");
    const at = parts.indexOf(marker);
    return at >= 0 && parts[at + 1] ? parts[at + 1]! : t;
  } catch {
    return t;
  }
}


// Issuer freeze lists of the two real addresses above as read on 2026-12-14 (ADR-0051): the
// official contracts' own answers (Alchemy and TronGrid, checked on Infura and PublicNode).
const USDT_ETH = { symbol: "USDT", decimals: 6, contract: "0xdac17f958d2ee523a2206206994597c13d831ec7" };
const USDC_ETH = { symbol: "USDC", decimals: 6, contract: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48" };
const DP171_FREEZES: FreezeView[] = [USDT_ETH, USDC_ETH].map((asset, i) => ({
  asset,
  issuer: i === 0 ? "Tether" : "Circle",
  listed: false,
  block: 26628957,
  read_at: 1797256800,
  source: "eth-mainnet.g.alchemy.com",
  listing: null,
  check: "agrees",
  checked_by: "mainnet.infura.io",
  check_note: null,
  listing_checked: null,
}));
const TP36_FREEZES: FreezeView[] = [
  {
    asset: { symbol: "USDT", decimals: 6, contract: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" },
    issuer: "Tether",
    listed: true,
    block: null,
    read_at: 1797256800,
    source: "api.trongrid.io",
    listing: null,
    check: "agrees",
    checked_by: "tron-rpc.publicnode.com",
    check_note: null,
    listing_checked: null,
  },
];
/** The made-up Tron address holds made-up USDT, not on Tether's freeze list: the demo of the
 * freeze route (ADR-0084), on its page and in the Story of a Tron trace to it. */
const SYNTH_TRON_HELD = {
  tokens: [{ asset: { symbol: "USDT", decimals: 6, contract: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" }, amount: "21836000000" }],
  freezes: [{ ...TP36_FREEZES[0]!, listed: false }],
};

/** A recorded account trace as it reads where nothing could be followed past the address paid: its one
 * lead is the whole payment, stopped there by the trace's history limit. */
export function stoppedAtSeed(report: Record<string, unknown>, like: Record<string, unknown>): Record<string, unknown> {
  const seed = report as { seed_to: { value: string }; seed_amount: string; seed_asset: { symbol: string }; seed_tx: string; seed_time: number; config: { max_history: number } };
  return {
    ...report,
    flows: [],
    small_branches: [],
    labels_seen: [],
    stats: { ...(report.stats as object), addresses_checked: 1, below_threshold: "0", fees: "0", histories: 1 },
    leads: [
      {
        ...like,
        address: seed.seed_to,
        amount: seed.seed_amount,
        seed_equivalent: seed.seed_amount,
        certain: seed.seed_amount,
        asset: seed.seed_asset,
        category: null,
        claim: { kind: "fact" },
        confidence: "high",
        first_time: seed.seed_time,
        hops: 0,
        kind: { kind: "unexplored", stop: { reason: "error", detail: `the address has more than ${seed.config.max_history} movements of ${seed.seed_asset.symbol}; raise the history limit` } },
        mixed_in: null,
        path: [seed.seed_tx],
        title: `Not followed: the address has more than ${seed.config.max_history} movements of ${seed.seed_asset.symbol}; raise the history limit`,
        tx_hash: seed.seed_tx,
        via: null,
      },
    ],
  };
}

type MockGraph = { nodes: { seed: boolean; lead: unknown }[]; edges: unknown[] };

/** The same trace's graph: its start alone, which is where it stopped. */
export function stoppedGraph(g: MockGraph, report: { seed_amount: string }): MockGraph {
  const lead = { confidence: "high", index: 0, kind: { kind: "unexplored", stop: { reason: "error", detail: "" } }, others: [], seed_equivalent: report.seed_amount, title: "Not followed" };
  return { nodes: g.nodes.filter((n) => n.seed).map((n) => ({ ...n, equiv_out: "0", lead })), edges: [] };
}

export async function mockCall<K extends keyof Commands>(
  name: K,
  req: Commands[K][0],
): Promise<unknown> {
  await delay(name === "btc_trace" || name === "account_trace" ? 600 : 120);
  if ((name === "account_facts" || name === "account_holdings") && new URLSearchParams(window.location.search).has("late")) await delay(1500);
  if (String(name).startsWith("case_")) {
    const { mockCaseCall } = await import("./mockCases");
    return mockCaseCall(name, req);
  }
  if (String(name).startsWith("watch_")) return (await import("./mockWatch")).mockWatch(name, req);
  // `&nokey=1`: Ethereum and the rollups answer as the app does before an Alchemy key is saved,
  // to try the key setup in place (ADR-0042).
  if (
    new URLSearchParams(window.location.search).has("nokey") &&
    mockAlchemyKey === null &&
    String(name).startsWith("account_") &&
    (req as { chain?: string }).chain !== "tron"
  ) {
    throw {
      kind: "key_required",
      message:
        "Ethereum, Arbitrum, OP Mainnet and Base data come from Alchemy and need your free Alchemy API key: add it in Settings.",
    };
  }
  switch (name) {
    case "status":
      return status;
    case "resolve": {
      // `&lookup=<ms>`: a slow source, to see what the look-up says meanwhile.
      await delay(Math.min(Number(new URLSearchParams(window.location.search).get("lookup")) || 0, 60_000));
      const q = String((req as { query: string }).query).trim();
      if (/^0x[0-9a-fA-F]{64}$/i.test(q)) return { kind: "transaction", txid: q.toLowerCase(), chain: "ethereum" };
      if (/^[0-9a-fA-F]{64}$/.test(q))
        return { kind: "transaction", txid: q.toLowerCase(), chain: TRON_TXS.has(q.toLowerCase()) ? "tron" : "bitcoin" };
      if (/^0x[0-9a-fA-F]{40}$/i.test(q)) return { kind: "address", chain: "ethereum", address: q.toLowerCase(), supported: true };
      if (/^T[1-9A-HJ-NP-Za-km-z]{33}$/.test(q)) return { kind: "address", chain: "tron", address: q, supported: true };
      // Only what has a Bitcoin address's form: an id one character short is refused, as the
      // app refuses it (the demo opened it as an address page).
      if (/^(bc1[02-9ac-hj-np-z]{11,71}|[13][1-9A-HJ-NP-Za-km-z]{25,34})$/i.test(q)) return { ...resolveAddress, address: q };
      throw { kind: "invalid_input", message: "This is not a transaction id or an address OpenChainTrail can read. Check that you copied all of it, with nothing added or cut off. OpenChainTrail reads Bitcoin, Ethereum (with Arbitrum, OP Mainnet and Base) and Tron." };
    }
    case "account_tx": {
      const r = req as { chain: string; hash: string };
      if (r.chain === "tron") return REAL_TRON_TXS.get(r.hash.trim().toLowerCase()) ?? tronTxPayment;
      const h = r.hash.toLowerCase();
      if (h === ethTxExchange10.hash) return ethTxExchange10;
      if (h === ethTxWeth.hash) return ethTxWeth;
      return h === ethTxSwap.hash ? ethTxSwap : h === ethTxFailed.hash ? ethTxFailed : ethTxPayment;
    }
    // `&late=1` holds these two back, to see the page before they come.
    // One recorded file for each address holds what the page asks for in three requests.
    case "account_facts": {
      const { summary } = (await mockCall("account_address", req as Commands["account_address"][0])) as unknown as { summary: object };
      const { address } = req as { address: string };
      if (address === SAME_KEY_ADDRESS) return (await import("../../fixtures/synthetic-tron_facts_same_key.json")).default;
      return address.toLowerCase() === DEPOSIT_CONTRACT ? { ...summary, is_contract: true, deposit_code: DEPOSIT_CODE } : summary;
    }
    case "account_whose": {
      const address = (req as { address: string }).address.toLowerCase();
      return address === WHOSE_ADDRESS || address === OWN_WALLET ? { entity: "Example Exchange", kind: address === OWN_WALLET ? "wallet" : "deposit", category: "exchange", confidence: "medium" } : null;
    }
    case "coin_worth":
      return (await import("./mockWorth")).coinWorth(req as WorthRequest);
    case "account_holdings": {
      const v = (await mockCall("account_address", req as Commands["account_address"][0])) as unknown as Record<string, unknown>;
      return { tokens_more: v.tokens_more === true, ...Object.fromEntries(["tokens", "tokens_error", "freezes", "freezes_error"].map((k) => [k, v[k] ?? null])) };
    }
    case "account_address": {
      const r = req as { chain: string; address: string; cursor?: string | null };
      if (r.address.toLowerCase() === ethAddressDp171.address) return { ...ethAddressDp171, freezes: DP171_FREEZES };
      if (r.address.toLowerCase() === ethAddressWeth.address) return ethAddressWeth;
      if ([WHOSE_ADDRESS, OWN_WALLET].includes(r.address.toLowerCase())) return { ...ethAddress, address: r.address.toLowerCase() };
      if (r.address === SAME_KEY_ADDRESS) return { ...tronAddress, address: r.address, labels: [], transfers: [], next: null };
      if (r.address === tronAddressTp36.address) return { ...tronAddressTp36, freezes: TP36_FREEZES };
      if (r.chain === "tron") return { ...tronAddress, ...SYNTH_TRON_HELD };
      return r.cursor ? ethAddressPage2 : ethAddress;
    }
    case "account_trace": {
      // Loaded only when asked for.
      const r = req as { chain: string; hash: string; direction: string; rule?: string | null; more?: unknown[] };
      const key = `${r.hash.trim().toLowerCase()}|${r.direction}|${r.rule ?? "pro_rata"}`;
      // A trace from several starts (ADR-0095): the synthetic one, three payments of which the
      // first one's money reaches the second, or backward from two transfers of one source.
      if (r.chain !== "tron" && (r.more?.length ?? 0) > 0)
        return withEvidence(
          (await (r.direction === "backward"
            ? import("../../fixtures/synthetic-eth_trace_several_backward.json")
            : import("../../fixtures/synthetic-eth_trace_several.json"))).default,
        );
      // Only the recorded traces themselves, never an inherited property of the object.
      const real = Object.hasOwn(REAL_TRACES, key) ? REAL_TRACES[key] : undefined;
      if (real) return withEvidence((await real()).default);
      const back = r.direction === "backward";
      const file =
        r.chain === "tron"
          ? back
            ? import("../../fixtures/synthetic-tron_trace_backward.json")
            : import("../../fixtures/synthetic-tron_trace_forward.json")
          : back
            ? import("../../fixtures/synthetic-eth_trace_backward.json")
            : r.rule === "poison"
              ? import("../../fixtures/synthetic-eth_trace_forward_poison.json")
              : import("../../fixtures/synthetic-eth_trace_forward.json");
      // `&sweep=1`: the largest end is a deposit address no label names, to try the look one step
      // past its sweep that starts by itself (ADR-0077 addendum).
      if (!back && r.chain !== "tron" && new URLSearchParams(window.location.search).has("sweep")) {
        const v = (await file).default as unknown as { report: { leads: Record<string, unknown>[] } };
        return withEvidence({
          ...v,
          report: {
            ...v.report,
            leads: v.report.leads.map((l, i) => (i === 0 ? { ...l, category: "unknown_service", title: "Likely service: deposit address" } : l)),
          },
        } as never);
      }
      // `&busy=1`: the start address answers as a busy wallet does (ADR-0066), to try the note.
      if (!back && new URLSearchParams(window.location.search).has("busy")) {
        const v = (await file).default as unknown as { report: { seed_to: { value: string } } };
        // `&busy=stopped`: and the trace got no further than it, its history past the trace's limit.
        const lead = (v.report as unknown as { leads: Record<string, unknown>[] }).leads[0]!;
        const stopped = new URLSearchParams(window.location.search).get("busy") === "stopped";
        return withEvidence({
          ...v,
          ...(stopped ? { report: stoppedAtSeed(v.report as unknown as Record<string, unknown>, lead), graph: stoppedGraph((v as unknown as { graph: MockGraph }).graph, v.report as unknown as { seed_amount: string }) } : {}),
          busy_start: {
            address: v.report.seed_to.value,
            tx_count: 2002,
            token_transfer_count: stopped ? 2310 : 1874,
            claim: {
              kind: "inference",
              heuristic: "service.busy_wallet",
              confidence: "medium",
              evidence: [
                `address has 2002 transactions and ${stopped ? 2310 : 1874} token transfers (busy wallet)`,
                "counted over the address's whole history to date, not only up to this transfer",
                "the trace follows its start address whatever its activity; this note changes no amount and no end",
              ],
            },
          },
        });
      }
      return withEvidence((await file).default);
    }
    // The recorded traces answer at once: nothing is held to show again.
    case "btc_trace_recall":
    case "account_trace_recall":
      return null;
    case "btc_address": {
      const byKey = (await import("../../fixtures/synthetic-btc_address_company_key.json")).default;
      if ((req as { address: string }).address === byKey.address) return byKey;
      // The recorded address has four transactions: nothing is older than the last.
      return (req as { after?: string }).after ? { ...address, transactions: [], more: false } : address;
    }
    case "btc_connect":
      return (await import("../../fixtures/synthetic-btc_connect.json")).default;
    case "account_connect":
      return (req as { chain: string }).chain === "tron"
        ? (await import("../../fixtures/synthetic-tron_connect.json")).default
        : (await import("../../fixtures/synthetic-eth_connect.json")).default;
    case "btc_tx": {
      const txid = (req as { txid: string }).txid.trim().toLowerCase();
      // A Tron id asked on Bitcoin is not there (ADR-0089: the trace page offers the other chains).
      if (TRON_TXS.has(txid)) throw NOT_FOUND;
      // The Colonial ransom's own transaction (its card's seed); other ids get a recorded example.
      if (txid === txColonial.txid) return txColonial;
      return txid.startsWith("272e8b2d") ? txCoinjoin : txPayment;
    }
    case "btc_trace": {
      // Larger recorded traces, loaded only when asked for (demos and browser tests).
      const r = req as { txid: string; direction: string; max_hops?: number | null };
      if (TRON_TXS.has(r.txid.trim().toLowerCase())) throw NOT_FOUND;
      // The home cards' Colonial and Silk Road cases, recorded with the cards' own
      // limits (2 and 3 steps). Asked with other limits, the same seeds open the older recordings
      // (Colonial at 4 hops, Silk Road at 6), whose larger shapes the browser checks use.
      const card = r.max_hops === 3;
      const big: Record<string, () => Promise<{ default: unknown }>> = {
        f4184fc5: () => import("../../fixtures/btc_trace_large.json"),
        "3f036ff8": () =>
          card ? import("../../fixtures/btc_trace_silkroad.json") : import("../../fixtures/btc_trace_fanin.json"),
        fc78327d: () =>
          // One step further, the trace goes on past the seizure address (ADR-0141).
          r.max_hops === 2 ? import("../../fixtures/btc_trace_colonial.json") : card ? import("../../fixtures/btc_trace_colonial_further.json") : Promise.resolve({ default: traceForward }),
        a82d6098: () => import("../../fixtures/btc_trace_chain.json"),
        "628fb3f0": () => import("../../fixtures/btc_trace_alloutputs.json"),
        // The WannaCry cash-out of August 2017: a run of quick payments after one address (ADR-0098).
        "409803bb": () => import("../../fixtures/btc_trace_payout_chain.json"),
        // A real payment into THORChain's vault with a made-up payment before it, and the note
        // the service gives for it from the network's saved record (ADR-0104).
        "66383fee": () => import("../../fixtures/synthetic-btc_trace_swap.json"),
        // A real payment into NEAR Intents, its coin still unspent when the service had paid out
        // on Tron, and the note the service gives for it from saved answers (ADR-0125).
        f0ba067b: () => import("../../fixtures/synthetic-btc_trace_near_intents.json"),
        // Made-up payments into Bridgers and, backward, out of it, with the notes the service
        // gives for them (ADR-0147).
        b41d6e0b: () => import("../../fixtures/synthetic-btc_trace_bridgers.json"),
        b41d6e15: () => import("../../fixtures/synthetic-btc_trace_bridgers_back.json"),
        // A made-up payment into a busy address whose own payments show a swap network's vault (ADR-0148).
        "7e0b52c9": () => import("../../fixtures/synthetic-btc_trace_swap_vault.json"),
        // A made-up payment into a wallet that pays many people in batches (ADR-0156).
        ba7c40d1: () => import("../../fixtures/synthetic-btc_trace_batches.json"),
        // Made-up payments into an address that holds an exchange's key (ADR-0132).
        "5d0c7ea9": () => import("../../fixtures/synthetic-btc_trace_company_key.json"),
      };
      const at = r.txid.slice(0, 8);
      const load = Object.hasOwn(big, at) ? big[at] : undefined;
      if (load) return withEvidence((await load()).default);
      return withEvidence(r.direction === "backward" ? traceBackward : traceForward);
    }
    case "verify_trace": {
      await delay(500);
      const q = req as { evidence?: string | null; case?: string | null; trace?: string | null; scope?: string };
      const v = { ...mockVerification(), ...(q.scope && q.scope !== "all" ? { scope: q.scope as CheckScope } : {}) };
      if (q.case && q.trace) (await import("./mockCases")).mockLogVerification(q.case, q.trace, v);
      return v;
    }
    case "trace_evidence":
      // Demo mode keeps no record of what a trace read.
      return { text: null };
    case "verify_plan": {
      // A small Bitcoin trace gains nothing from checking its answer's facts alone.
      const account = /[?&]chain=(?!bitcoin)/.test(window.location.hash);
      return { all: { low: 60, high: 180 }, answer: account ? { low: 15, high: 45 } : null, payment: null, with_keys: null };
    }
    case "verify_recall":
      // The demo's check confirms nothing, and one that confirmed nothing is not kept.
      return null;
    case "trace_answers":
      // Nor the answers as received.
      return { held: false, answers: [], not_kept: 0, withheld: 0 };
    case "timestamp_digest":
      // Demo data: nothing is sent to any calendar.
      return {
        calendars: [{ calendar: "https://a.pool.opentimestamps.org", error: "demo mode sends nothing", at: Math.floor(Date.now() / 1000) }],
      };
    case "settings_get":
      return mockSettings();
    case "settings_set_infura_key": {
      const key = mockKeyFromPaste((req as { key: string }).key, "infura.io", "v3");
      if (key && !/^[0-9A-Fa-f]{32}$/.test(key))
        throw {
          kind: "invalid_input",
          message: "That does not look like an Infura API key (32 letters a-f and digits).",
        };
      mockInfuraKey = key || null;
      return {
        ...mockSettings(),
        ...(mockInfuraKey ? { infura_check: "Demo mode: the key was kept in this page only and not tried." } : {}),
      };
    }
    case "settings_set_alchemy_key": {
      const key = mockKeyFromPaste((req as { key: string }).key, "alchemy.com", "v2");
      if (key && !/^[0-9A-Za-z_-]{20,64}$/.test(key))
        throw {
          kind: "invalid_input",
          message: "That does not look like an Alchemy API key (20 to 64 letters, digits, - or _).",
        };
      mockAlchemyKey = key || null;
      return {
        ...mockSettings(),
        ...(mockAlchemyKey ? { alchemy_check: "Demo mode: the key was kept in this page only and not tried." } : {}),
      };
    }
    case "settings_set_trongrid_key": {
      const key = String((req as { key: string }).key).trim();
      if (key && !/^[0-9A-Za-z_-]{20,64}$/.test(key))
        throw {
          kind: "invalid_input",
          message: "That does not look like a TronGrid API key (20 to 64 letters, digits, - or _).",
        };
      mockTronGridKey = key || null;
      return {
        ...mockSettings(),
        ...(key ? { trongrid_check: "Demo mode: the key was kept in this page only and not tried." } : {}),
      };
    }
    case "settings_set_fastnear_key": {
      const key = String((req as { key: string }).key).trim();
      if (key && !/^[0-9A-Za-z._-]{16,200}$/.test(key))
        throw {
          kind: "invalid_input",
          message: "That does not look like a FastNEAR API key (16 to 200 letters, digits, -, _ or .).",
        };
      mockFastNearKey = key || null;
      return {
        ...mockSettings(),
        ...(key ? { fastnear_check: "Demo mode: the key was kept in this page only and not tried." } : {}),
      };
    }
    case "settings_set_blockscout_key": {
      const key = String((req as { key: string }).key).trim();
      if (key && !/^[0-9A-Za-z._-]{12,200}$/.test(key))
        throw {
          kind: "invalid_input",
          message: "That does not look like a Blockscout API key. Copy it from dev.blockscout.com.",
        };
      mockBlockscoutKey = key || null;
      return {
        ...mockSettings(),
        ...(key ? { blockscout_check: "Demo mode: the key was kept in this page only and not tried." } : {}),
      };
    }
    case "settings_set_proxy": {
      const text = String((req as { proxy: string }).proxy).trim();
      const m = /^(https?|socks5h?):\/\/(?:([^:@/]+)(:[^@/]*)?@)?([^:@/]+):(\d{1,5})\/?$/i.exec(text);
      if (text && !m)
        throw {
          kind: "invalid_input",
          message: "That is not a proxy address: write it like socks5h://127.0.0.1:9050 or http://proxy.example:8080.",
        };
      const user = m?.[2] ? `${m[2]}${m[3] ? ":(password hidden)" : ""}@` : "";
      mockProxy = m ? `${(m[1] ?? "").toLowerCase().replace(/^socks5$/, "socks5h")}://${user}${m[4]}:${m[5]}` : null;
      return mockSettings();
    }
    case "settings_set_aside": {
      mockDamaged = false;
      return { ...mockSettings(), set_aside: "settings-damaged.json" };
    }
    case "settings_open_keychain": {
      if (mockKeychain === "locked") {
        mockKeychain = null;
        mockAlchemyKey = "k".repeat(30) + "7f";
      }
      return mockSettings();
    }
    case "data_forget": {
      const kept = (await import("./mockCases")).mockCaseCount();
      return { cache_rows: null, log_cleared: false, cases_kept: kept, cases_folder: null };
    }
    case "label_lookup": {
      const r = req as { chain?: string; address: string };
      // On an account chain, the labels the address's own recorded page shows, else those a
      // recorded trace names it by.
      if (r.chain && r.chain !== "bitcoin") {
        const { labels } = (await mockCall("account_address", r as Commands["account_address"][0])) as { labels: LabelView[] };
        return labels.length > 0 ? labels : labelsInTraces(r.chain, r.address);
      }
      return labelLookup;
    }
    case "label_packs":
      return labels().in_use ? labelPacks.map((p) => (DEMO_FETCHED.has(p.id) ? { ...p, origin: "label file" } : p)) : labelPacks;
    case "label_add":
      return labelLookup;
    case "label_remove": {
      const r = req as { entity: string };
      return labelLookup.filter((l) => !(l.pack === "user" && l.entity === r.entity));
    }
    case "label_from_withdrawal": {
      const r = req as { chain: string; hash: string; to: string; exchange: string; save?: boolean };
      return {
        chain: r.chain,
        hash: r.hash,
        day: "2024-10-29",
        exchange: r.exchange,
        to: r.to,
        wallets: [
          {
            address: r.chain === "tron" ? "TTd9qHyjqiUkfTxe3gotbuTMpjU8LEbpkN" : "0x89e51fa8ca5d66cd220baed62ed01e8951aa7c40",
            status: "new",
            labels: [],
            note: `From your own withdrawal of 2024-10-29, transaction ${r.hash}: it paid ${r.to}. That the withdrawal came from ${r.exchange} is your statement; the exchange has not confirmed the address.`,
          },
        ],
        saved: r.save ? 1 : 0,
      };
    }
    case "update_check":
      // Demo data: nothing is asked of anyone.
      return { current: "0.1.0", latest: "0.1.0", published: "2026-12-13", prerelease: true, newer: false, page: RELEASES_PAGE };
    case "label_update_now": {
      // Nothing is asked of anyone: the demo says there is nothing newer.
      await delay(600);
      const v = labels();
      const now = Math.floor(Date.now() / 1000);
      labelUpdate = { ...v, last_look: { at: now, outcome: "no_newer", detail: null }, next_look: v.by_itself && v.automatic ? now + 7 * 86_400 : null, to_say: false };
      return labelUpdate;
    }
    case "settings_label_updates": {
      const v = labels();
      const { automatic } = req as { automatic: boolean };
      const due = (v.last_look?.at ?? Math.floor(Date.now() / 1000) - 6 * 86_400) + 7 * 86_400;
      labelUpdate = { ...v, automatic, next_look: v.by_itself && automatic ? due : null, to_say: false };
      return labelUpdate;
    }
    case "label_update_status":
      return labels();
    case "update_ofac":
      return {
        as_of: "2026-11-23",
        addresses: 1027,
        entries: 113,
        unsupported: {},
        reassigned: [],
        invalid: [],
        path: "(mock)",
      };
  }
  throw { kind: "not_found", message: `unknown command ${String(name)}` };
}
