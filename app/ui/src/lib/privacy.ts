// Who sees your lookups: every host ChainTrail sends a request
// to, per chain and per action, in one list. Settings prints it, each chain on the home page links
// to it, and a test checks that PRIVACY.md and the README name the same hosts. A new host in the
// code needs its line here, in the same change.

export type PrivacyArea = "bitcoin" | "ethereum" | "rollups" | "tron" | "labels" | "app";

export type PrivacyAction =
  | "Lookups and traces"
  | "Check secondary source"
  | "New labels, once a week"
  | "Label updates"
  | "Links you open yourself"
  | "Checking for a newer version"
  | "Timestamping an evidence bundle";

export interface HostUse {
  host: string;
  /** What it is asked, in plain words. */
  what: string;
  /** It is asked only with the user's own free API key (so the provider can tie requests to the account). */
  key?: "required" | "optional";
}

export interface PrivacyRow {
  area: PrivacyArea;
  action: PrivacyAction;
  hosts: HostUse[];
}

export const AREA_NAMES: Record<PrivacyArea, string> = {
  bitcoin: "Bitcoin",
  ethereum: "Ethereum",
  rollups: "Arbitrum, OP Mainnet and Base",
  tron: "Tron",
  labels: "Labels",
  app: "OpenChainTrail itself",
};

/** An explorer's page, opened by the person at an end no label names (`lib/explorer.ts`, ADR-0086). */
const EXPLORER_PAGE =
  "an address's page, only when you open its link at an end no label names: in your browser, which sends the explorer the address; OpenChainTrail never reads the page";

/** Where OFAC's download address sends the file on to (checked 2026-12-20; `ct_labels::ofac`). */
const OFAC_STORE = "wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com";

const SOURCIFY: HostUse[] = [
  { host: "sourcify.dev", what: "names of verified contracts the trace meets" },
  { host: "api.4byte.sourcify.dev", what: "names of the methods transactions call" },
];

/** THORChain's record of a payment into it (`ct_providers::thornode`, ADR-0104). */
const SWAP_NODE: HostUse = {
  host: "gateway.liquify.com",
  what: "only when a forward trace pays into THORChain: the id of that payment, to read the network's own record of what it paid out for it. The transaction that paid it out is then asked of the host of the chain it is on (Bitcoin, Ethereum, Base or Tron, as listed for that chain)",
};

/** What a payment into FixedFloat or SideShift has read on the other chains (ADR-0134). */
const PAYOUT_WHAT =
  "only when a forward trace pays into FixedFloat or SideShift: what that service paid out in the hours around the payment, and what the coins were worth. The service's wallets and those times are asked for, never your transaction or address";
const PAYOUT_ETHEREUM: HostUse = { host: "eth-mainnet.g.alchemy.com", what: PAYOUT_WHAT, key: "required" };
const PAYOUT_TRON: HostUse = { host: "api.trongrid.io", what: PAYOUT_WHAT, key: "optional" };
/** Who is asked while mempool.space does not answer
 * (`default_bitcoin_provider`, ADR-0187). */
const BITCOIN_HELPERS: HostUse[] = [
  { host: "blockstream.info", what: "the same, when mempool.space does not answer" },
  { host: "btcscan.org", what: "the same, when those two do not answer" },
  { host: "mempool.emzy.de", what: "the same, when none of those answers (a volunteer runs it)" },
];
const PAYOUT_BITCOIN: HostUse[] = [
  { host: "mempool.space", what: PAYOUT_WHAT },
  ...BITCOIN_HELPERS,
];

/** SideShift's public list of swaps as this project saved it (`ct_providers::saved_swaps`, ADR-0143). */
const SAVED_SWAPS: HostUse = {
  host: "raw.githubusercontent.com",
  what: "only when a forward trace pays into SideShift: the day of that payment, to read SideShift's public list of that day's swaps from this project's page; never the transaction, the address or the amount",
};
/** What SideShift paid out on the rollups, by that list. */
const PAYOUT_ROLLUPS: HostUse[] = ["arb-mainnet.g.alchemy.com", "opt-mainnet.g.alchemy.com", "base-mainnet.g.alchemy.com"].map((host) => ({
  host,
  what: "only when a forward trace pays into SideShift and its list says it paid out there: what its wallet paid in the hours after",
  key: "required",
}));

/** Chains read for one question only (`swaps/own_address/further.rs`, ADR-0184). */
const FURTHER: HostUse[] = ["bnb", "polygon", "avax", "linea", "unichain", "scroll"].map((net) => ({
  host: `${net}-mainnet.g.alchemy.com`,
  what: "only when a forward trace ends at a bridge or contract the app cannot read: what the address that sent the payment got on that chain at about the same time",
  key: "required",
}));

/** NEAR's public ledger, where NEAR Intents keeps its customers' balances (`ct_providers::near`,
 * ADR-0125). */
const SWAP_LEDGER: HostUse[] = [
  {
    host: "transfers.main.fastnear.com",
    what: "only when a forward trace pays into NEAR Intents: the coin and the time of that payment, to find it on NEAR's public ledger, then the account it was credited to there. What the ledger says was paid out is then asked of the host of the chain it is on (as listed for that chain)",
    key: "optional",
  },
  { host: "tx.main.fastnear.com", what: "the same: the ids of the transactions on NEAR that moved that payment on", key: "optional" },
];

/** The same service's bridge, asked whether it holds a coin (`NearLedger::waiting`). */
const SWAP_BRIDGE: HostUse = {
  host: "rpc.mainnet.fastnear.com",
  what: "only when a forward trace ends at an unspent coin of the last 14 days, at an address of the kind the NEAR Intents bridge makes: that coin's id, to ask the bridge whether it holds the coin (it leaves coins unspent after it has paid out for them)",
  key: "optional",
};

export const PRIVACY_ROWS: PrivacyRow[] = [
  {
    area: "bitcoin",
    action: "Lookups and traces",
    hosts: [
      { host: "mempool.space", what: "transactions, addresses and their histories; after a trace read there, what a bitcoin was worth at the time of the payment (only that time is sent)" },
      ...BITCOIN_HELPERS,
      SWAP_NODE,
      PAYOUT_ETHEREUM,
      PAYOUT_TRON,
      SAVED_SWAPS,
      ...PAYOUT_ROLLUPS,
      ...SWAP_LEDGER,
      SWAP_BRIDGE,
    ],
  },
  {
    area: "bitcoin",
    action: "Check secondary source",
    hosts: [
      { host: "mempool.space", what: "raw transactions, Merkle proofs and block headers" },
      { host: "blockstream.info", what: "the same again: both must agree" },
      {
        host: "enterprise.blockstream.info",
        what: "the same, in place of blockstream.info, only when the program was started with a Blockstream key in CT_BLOCKSTREAM_CLIENT_ID and CT_BLOCKSTREAM_CLIENT_SECRET (no setting does this; the accuracy gate does)",
        key: "optional",
      },
      {
        host: "login.blockstream.com",
        what: "that key, to be given a pass for those requests; no transaction or address",
        key: "optional",
      },
    ],
  },
  {
    area: "bitcoin",
    action: "Links you open yourself",
    hosts: [{ host: "www.blockchain.com", what: EXPLORER_PAGE }],
  },
  {
    area: "ethereum",
    action: "Lookups and traces",
    hosts: [
      { host: "eth-mainnet.g.alchemy.com", what: "transactions, addresses, balances and histories", key: "required" },
      { host: "api.blockscout.com", what: "the same, when Alchemy does not answer; never without a key", key: "optional" },
      {
        host: "mainnet.infura.io",
        what: "an address page's issuer freeze lists, asked again (ethereum-rpc.publicnode.com when no key is saved)",
        key: "optional",
      },
      { host: "ethereum-rpc.publicnode.com", what: "the freeze lists asked again, when no Infura key is saved" },
      ...SOURCIFY,
      SWAP_NODE,
      PAYOUT_TRON,
      ...PAYOUT_BITCOIN,
      SAVED_SWAPS,
      ...PAYOUT_ROLLUPS,
      ...FURTHER,
      ...SWAP_LEDGER,
    ],
  },
  {
    area: "ethereum",
    action: "Check secondary source",
    hosts: [
      { host: "mainnet.infura.io", what: "every fact the trace read, from a second source", key: "required" },
      { host: "ethereum-rpc.publicnode.com", what: "recent facts only, when no Infura key is saved" },
      {
        host: "eth-mainnet.g.alchemy.com",
        what: "traces saved before OpenChainTrail read Ethereum from Alchemy",
        key: "required",
      },
      ...SOURCIFY,
    ],
  },
  {
    area: "ethereum",
    action: "Links you open yourself",
    hosts: [{ host: "etherscan.io", what: EXPLORER_PAGE }],
  },
  {
    area: "rollups",
    action: "Lookups and traces",
    hosts: [
      ...FURTHER,
      {
        host: "arb-mainnet.g.alchemy.com",
        what: "Arbitrum transactions, addresses, balances and histories",
        key: "required",
      },
      { host: "opt-mainnet.g.alchemy.com", what: "the same for OP Mainnet", key: "required" },
      { host: "base-mainnet.g.alchemy.com", what: "the same for Base", key: "required" },
      {
        host: "arbitrum-mainnet.infura.io",
        what: "an address page's USDC freeze list, asked again (also optimism- and base-mainnet.infura.io)",
        key: "optional",
      },
      ...SOURCIFY,
      SWAP_NODE,
      SAVED_SWAPS,
      PAYOUT_ETHEREUM,
      PAYOUT_TRON,
      ...SWAP_LEDGER,
    ],
  },
  {
    area: "rollups",
    action: "Check secondary source",
    hosts: [
      { host: "arbitrum-mainnet.infura.io", what: "Arbitrum facts from a second source", key: "required" },
      { host: "optimism-mainnet.infura.io", what: "OP Mainnet facts", key: "required" },
      { host: "base-mainnet.infura.io", what: "Base facts", key: "required" },
    ],
  },
  {
    area: "rollups",
    action: "Links you open yourself",
    hosts: [
      { host: "arbiscan.io", what: EXPLORER_PAGE },
      { host: "optimistic.etherscan.io", what: "the same for OP Mainnet" },
      { host: "basescan.org", what: "the same for Base" },
    ],
  },
  {
    area: "tron",
    action: "Lookups and traces",
    hosts: [
      { host: "api.trongrid.io", what: "transactions, addresses and histories", key: "optional" },
      { host: "tron-mainnet.g.alchemy.com", what: "transactions, when TronGrid does not answer", key: "optional" },
      { host: "api.zan.top", what: "the same without an Alchemy key, or when Alchemy does not answer" },
      { host: "tron-rpc.publicnode.com", what: "an address page's USDT freeze list, asked again" },
      SWAP_NODE,
      PAYOUT_ETHEREUM,
      ...PAYOUT_BITCOIN,
      SAVED_SWAPS,
      ...PAYOUT_ROLLUPS,
      ...SWAP_LEDGER,
    ],
  },
  {
    area: "tron",
    action: "Check secondary source",
    hosts: [
      { host: "api.trongrid.io", what: "the node's own copy of each fact", key: "optional" },
      { host: "tron-mainnet.g.alchemy.com", what: "the same from a second company, with your Alchemy key", key: "optional" },
      { host: "api.zan.top", what: "the same without an Alchemy key, or when Alchemy does not answer" },
    ],
  },
  {
    area: "tron",
    action: "Links you open yourself",
    hosts: [{ host: "tronscan.org", what: EXPLORER_PAGE }],
  },
  {
    area: "labels",
    action: "New labels, once a week",
    hosts: [
      {
        host: "github.com",
        what: "the newest address labels, from this project's releases: by itself once a week while OpenChainTrail is open, unless you switch it off in Settings, and when you press Look for new labels now; nothing about you or your lookups is sent",
      },
      { host: "release-assets.githubusercontent.com", what: "the same files: GitHub hands the download on to its store, which sees the request too" },
    ],
  },
  {
    area: "labels",
    action: "Label updates",
    hosts: [
      {
        host: "sanctionslistservice.ofac.treas.gov",
        what: "the US sanctions list, only when you press Update the OFAC list now",
      },
      {
        host: OFAC_STORE,
        what: "the same file: OFAC's server hands the download on to its store at Amazon Web Services, which sees the request too",
      },
    ],
  },
  {
    area: "labels",
    action: "Links you open yourself",
    hosts: [
      {
        host: "github.com",
        what: "a wrong-label report or a name you suggest, only when you open “Report this label as wrong” or “Suggest a name”: the link names the address and the label's name, or the address and its chain, and the issue is public under your GitHub account once you send it",
      },
    ],
  },
  {
    area: "app",
    action: "Checking for a newer version",
    hosts: [
      {
        host: "api.github.com",
        what: "the number of the latest published version, only when you press Check for a newer version in Settings: never at start or on its own; nothing about you or your lookups is sent",
      },
    ],
  },
  {
    area: "app",
    action: "Timestamping an evidence bundle",
    hosts: [
      {
        host: "a.pool.opentimestamps.org",
        what: "one hash of 32 bytes, only when you tick “add a timestamp” and save an evidence bundle: the bundle's fingerprint hashed with random bytes first, so nothing about the trace or the fingerprint itself is sent",
      },
      { host: "b.pool.opentimestamps.org", what: "the same hash, so the timestamp stands if one calendar is down" },
    ],
  },
];

/** Every host, once, in list order. */
export function allHosts(): string[] {
  return [...new Set(PRIVACY_ROWS.flatMap((r) => r.hosts.map((h) => h.host)))];
}

/** The rows for one area, in list order. */
export function rowsFor(area: PrivacyArea): PrivacyRow[] {
  return PRIVACY_ROWS.filter((r) => r.area === area);
}

/** The Settings link to one area's part of the list. */
export function privacyAnchor(area: PrivacyArea): string {
  return `privacy-${area}`;
}

/** The name of an area's "who sees" link: each chain's link names its chain. */
export function whoSeesName(area: PrivacyArea): string {
  return `Who sees these lookups: ${AREA_NAMES[area]}`;
}
