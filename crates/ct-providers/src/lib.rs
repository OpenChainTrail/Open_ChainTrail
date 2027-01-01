//! Chain data adapters.
//!
//! Each data source implements a per-chain trait and converts its API responses into
//! `ct-core` types. Sources are free public APIs by default (see `docs/DATA_SOURCES.md`);
//! every adapter takes a base URL so a self-hosted node can be used instead.

pub mod account;
pub mod account_ahead;
pub mod ahead;
pub mod alchemy;
pub mod allowance;
pub mod between;
pub mod bitcoin;
pub mod blockscout;
pub mod blockstream;
pub mod bridges;
#[doc(hidden)]
pub mod coin_price;
pub mod damage;
pub mod error;
pub mod esplora;
pub mod evm;
#[cfg(test)]
mod fixtures;
pub mod http;
pub mod near;
pub mod network;
pub mod prices;
mod race;
pub mod requests;
pub mod saved_swaps;
pub mod sourcify;
pub mod thornode;
pub mod trongrid;
mod window;
pub mod withdrawals;

pub use account::{AccountProvider, FallbackAccount, KeySource, Moment, Paid, TransfersPast};
pub use alchemy::{ALCHEMY_HOST, ALCHEMY_URL, Alchemy, KEY_REQUIRED};
pub use between::{Payment, Payments, PaymentsAsked, Side};
pub use bitcoin::{BitcoinProvider, FallbackBitcoin, TxsBetween, one_round};
pub use blockscout::{
    BLOCKSCOUT_HOST, check_key as check_blockscout_key, is_blockscout_key, set_blockscout_key,
};
pub use bridges::cctp::usdc as usdc_burned_by_cctp;
pub use error::{ProviderError, Result};
pub use esplora::Esplora;
pub use prices::Prices;
/// `text` with every address-like or hash-like word (25 or more letters and digits in a row,
/// `0x` prefixes included) replaced by `…`, for log lines: the log must not become a record of
/// which addresses and transactions were looked up.
pub fn redact_ids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.chars().count() >= 25 {
            out.push('…');
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

pub use http::{
    HostKeys, HttpClient, HttpConfig, Transport, configured_proxy, configured_proxy_error,
    parse_proxy, proxy_for_display, proxy_pending, set_proxy, set_proxy_error, set_proxy_pending,
};
pub use near::{
    IntentsFound, IntentsPayment, NEAR_RPC_HOST, NEAR_TRANSFERS_HOST, NEAR_TX_HOST, NearLedger,
};
pub use network::Network;
pub use requests::{
    ANSWER_MAX_BYTES, ANSWERS_MAX_BYTES, KeptAnswer, KeptAnswers, RequestList, RequestLog,
    RequestRecord, sha256_hex, with_request_log,
};
pub use saved_swaps::{SAVED_SWAPS_HOST, SavedSwaps};
pub use sourcify::{SIGNATURES_HOST, SOURCIFY_HOST, Sourcify};
pub use thornode::{THORNODE_HOST, ThorNode};
pub use trongrid::{ALCHEMY_TRON_HOST, ALCHEMY_TRON_URL, TronGrid, ZAN_HOST, ZAN_TRON_URL};

/// Minimum gap between requests to each free account-chain source. Conservative: api.trongrid.io
/// publishes no keyless limit.
pub const PUBLIC_HOST_INTERVALS: &[(&str, std::time::Duration)] = &[
    // About 2 requests a second: a long trace at 3-5 a second was refused so often that it
    // took three times as long (2026-11-29). The client also slows a host down by itself
    // when it refuses (see `http`).
    ("api.trongrid.io", std::time::Duration::from_millis(500)),
    // Other companies' Tron nodes (ADR-0179). Alchemy's: ten calls of 20 compute units a second,
    // of the 500 its free plan allows. ZAN's open one took one request a second and refused two in
    // fifty at 0.6 seconds, four in forty at 0.35 (2026-12-31).
    (ALCHEMY_TRON_HOST, std::time::Duration::from_millis(100)),
    (ZAN_HOST, std::time::Duration::from_millis(1250)),
    // Infura's free plan (the Ethereum verifier, ADR-0023): 500 credits a second; a log
    // search costs 255, a node call 80. About two requests a second stays under it.
    ("mainnet.infura.io", std::time::Duration::from_millis(520)),
    // Sourcify (contract and method names, ADR-0024): no published limit; a few requests a
    // second at most.
    ("sourcify.dev", std::time::Duration::from_millis(250)),
    (
        "api.4byte.sourcify.dev",
        std::time::Duration::from_millis(250),
    ),
    // FastNEAR's index of NEAR's ledger and its public node (ADR-0125): the pace matters little
    // without a key, see `NEAR_REFUSED_REST`. A payment takes two or three requests of each list.
    (
        near::NEAR_TRANSFERS_HOST,
        std::time::Duration::from_millis(500),
    ),
    (near::NEAR_TX_HOST, std::time::Duration::from_millis(500)),
    (near::NEAR_RPC_HOST, std::time::Duration::from_millis(500)),
    // Alchemy's free plan: 300 compute units a second. The reader paces itself by compute
    // units (a Transfers API call costs 120, a node call 20); this only spaces requests.
    (
        "eth-mainnet.g.alchemy.com",
        std::time::Duration::from_millis(50),
    ),
];

/// Hosts that need longer than the default timeout (none now: the one that did, the former
/// Ethereum second index, is gone; ADR-0019).
pub const PUBLIC_HOST_TIMEOUTS: &[(&str, std::time::Duration)] = &[];

/// TronGrid's host: the user's optional free key (ADR-0020) goes to it in [`TRON_KEY_HEADER`].
pub const TRONGRID_HOST: &str = "api.trongrid.io";
/// The header TronGrid reads a key from (a made-up key: HTTP 401
/// `{"Error":"ApiKey not exists"}`, checked 2026-12-07).
pub const TRON_KEY_HEADER: &str = "TRON-PRO-API-KEY";

/// Gaps between requests while a key is set for a host (ADR-0020), measured with real free
/// keys on 2026-12-07 (DATA_SOURCES.md). TronGrid publishes no fixed number; going over locks a
/// key out for a while ("…suspended for 30 s" above about 3 a second), so this stays below.
pub const KEYED_HOST_INTERVALS: &[(&str, std::time::Duration)] = &[
    (TRONGRID_HOST, std::time::Duration::from_millis(250)),
    // Blockscout's free plan: five requests a second (ADR-0193).
    (BLOCKSCOUT_HOST, std::time::Duration::from_millis(210)),
    // FastNEAR's free plan: up to 1,000 requests a minute with a key, for all its hosts.
    (NEAR_TRANSFERS_HOST, std::time::Duration::from_millis(200)),
    (NEAR_TX_HOST, std::time::Duration::from_millis(200)),
    (NEAR_RPC_HOST, std::time::Duration::from_millis(200)),
];

/// TronGrid holds its own lists (`/v1/`) to a tighter limit than its node's requests, and what an
/// address is (`/v1/accounts/{address}`) to a tighter one still; going over suspends every request
/// for 30 seconds. Measured with a key on 2026-12-26: the lists were refused within six requests
/// 0.4 and 0.45 seconds apart and never at 0.6 to 0.7 (74 requests); the look-up of an address was
/// refused at the second or third 0.5 and 0.65 seconds apart and never at 1.1 (28 requests); the
/// two in turn, 0.65 seconds apart, passed (24).
///
/// The limit is one of credits a second (500 with a key, 300 without: its own refusals say so),
/// and a list costs several times what a node's request does. Measured with a key on 2026-12-27:
/// the node took 280 requests 0.2 seconds apart and refused at 0.12; with a list among them every
/// second it refused within three seconds where the request after a list came 0.25 seconds
/// later, and took 134 in a minute where it came 0.65 seconds later. A block's header costs more than a transaction too: refused within a second at 0.2, 45 of
/// 45 at 0.45, but a list after eight of those was refused. Without a key a list and a
/// transaction by turns, one a second of each, were refused after 21 seconds. So a list and a
/// block hold back whatever comes next, a little longer without a key.
const KIND_GAPS: &[http::KindGap] = &[
    http::KindGap {
        host: TRONGRID_HOST,
        path: "/v1/accounts/",
        last_part: true,
        gap: std::time::Duration::from_millis(1100),
        without_key: std::time::Duration::from_millis(1100),
        holds_host: false,
    },
    http::KindGap {
        host: TRONGRID_HOST,
        path: "/v1/",
        last_part: false,
        gap: std::time::Duration::from_millis(650),
        without_key: std::time::Duration::from_millis(850),
        holds_host: true,
    },
    http::KindGap {
        host: TRONGRID_HOST,
        path: "/wallet/getblock",
        last_part: false,
        gap: std::time::Duration::from_millis(500),
        without_key: std::time::Duration::from_millis(750),
        holds_host: true,
    },
    http::KindGap {
        host: TRONGRID_HOST,
        path: "/walletsolidity/getblock",
        last_part: false,
        gap: std::time::Duration::from_millis(500),
        without_key: std::time::Duration::from_millis(750),
        holds_host: true,
    },
];

/// How long FastNEAR is left alone after it refuses this client without a key (ADR-0125).
/// Measured on 2026-12-24: the list of transfers answers 10 requests of one internet address,
/// 0.4 or 1.5 seconds apart alike, and then none for more than 7 minutes.
const NEAR_REFUSED_REST: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Send the user's FastNEAR key from now on (`None`: none), to its three hosts.
pub fn set_near_key(keys: &HostKeys, key: Option<String>) {
    let value = key.map(|k| format!("Bearer {}", k.trim()));
    for host in [NEAR_TRANSFERS_HOST, NEAR_TX_HOST, NEAR_RPC_HOST] {
        keys.set(host, "Authorization", value.clone());
    }
}

/// Whether `key` could be a FastNEAR key: its form is not documented, so only what no key and
/// no header can hold is refused.
pub fn is_near_key(key: &str) -> bool {
    (16..=200).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Send the user's TronGrid key from now on (`None`: none).
pub fn set_trongrid_key(keys: &HostKeys, key: Option<String>) {
    keys.set(TRONGRID_HOST, TRON_KEY_HEADER, key);
}

/// Send the user's Alchemy key to Alchemy's Tron node too from now on (`None`: none). Its other
/// networks are given the key with each request ([`KeySource`]).
pub fn set_alchemy_tron_key(keys: &HostKeys, key: Option<String>) {
    let value = key.map(|k| format!("Bearer {}", k.trim()));
    keys.set(ALCHEMY_TRON_HOST, "Authorization", value);
}

/// Both keys Tron is read faster with: TronGrid's and Alchemy's.
pub fn set_tron_keys(keys: &HostKeys, trongrid: Option<String>, alchemy: Option<String>) {
    set_trongrid_key(keys, trongrid);
    set_alchemy_tron_key(keys, alchemy);
}

/// Whether `key` has the shape of a TronGrid key (a UUID today; a little looser, so a format
/// change does not lock users out).
pub fn is_tron_key(key: &str) -> bool {
    (20..=64).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The shared HTTP settings with [`PUBLIC_HOST_INTERVALS`] and [`PUBLIC_HOST_TIMEOUTS`]
/// applied.
pub fn public_http_config() -> HttpConfig {
    let mut config = HttpConfig {
        kind_gaps: KIND_GAPS,
        ..HttpConfig::default()
    };
    for (host, gap) in KEYED_HOST_INTERVALS {
        config.keyed_intervals.insert((*host).to_string(), *gap);
    }
    for (host, gap) in PUBLIC_HOST_INTERVALS {
        config.host_intervals.insert((*host).to_string(), *gap);
    }
    for host in [NEAR_TRANSFERS_HOST, NEAR_TX_HOST, NEAR_RPC_HOST] {
        let rests = &mut config.refused_rests;
        rests.insert(host.to_string(), NEAR_REFUSED_REST);
    }
    for (host, t) in PUBLIC_HOST_TIMEOUTS {
        config.host_timeouts.insert((*host).to_string(), *t);
    }
    config
}

/// One rate-limited client for every public source; clones share its limits, so pass clones
/// of one client to every provider of the app.
pub fn default_http_client() -> Result<HttpClient> {
    HttpClient::new(public_http_config())
}

/// [`default_http_client`] sending the keys in `keys` (shared: a key set there later applies
/// to this client too).
pub fn http_client_with_keys(keys: HostKeys) -> Result<HttpClient> {
    HttpClient::new(HttpConfig {
        keys,
        ..public_http_config()
    })
}

/// Ethereum from Alchemy with the key `key` gives (ADR-0023): without one, every call fails
/// with [`ProviderError::KeyRequired`]. The key is read for every request.
pub fn ethereum_provider(http: HttpClient, key: KeySource) -> Alchemy {
    Alchemy::mainnet(key, http.clone()).with_names(std::sync::Arc::new(Sourcify::new(http)))
}

/// An EVM chain (Ethereum or a rollup, ADR-0026) from Alchemy with the key `key` gives; the
/// same key serves every network. `None` for Bitcoin and Tron.
pub fn evm_provider(chain: ct_core::Chain, http: HttpClient, key: KeySource) -> Option<Alchemy> {
    let net = Network::of(chain)?;
    Some(Alchemy::on(net, key, http.clone()).with_names(std::sync::Arc::new(Sourcify::new(http))))
}

/// Ethereum from Alchemy ([`evm_provider`]), and from Blockscout while Alchemy does not answer, where
/// the client has a key for it ([`set_blockscout_key`]): payments since January 2024 only, older ones
/// are said to be missing (ADR-0193).
pub fn ethereum_with_stand_in(http: HttpClient, key: KeySource) -> FallbackAccount {
    let names = std::sync::Arc::new(Sourcify::new(http.clone()));
    FallbackAccount::new(vec![
        Box::new(ethereum_provider(http.clone(), key)),
        Box::new(blockscout::stand_in(http).with_names(names)),
    ])
}

/// Tron from api.trongrid.io. Where it is down or its day is used up, another company's node gives
/// single transactions and the newest block (ADR-0179): Alchemy's with the user's key, else ZAN's
/// open one. Histories, counts and balances are TronGrid's alone.
pub fn tron_provider(http: HttpClient) -> FallbackAccount {
    let keys = http.keys().clone();
    let node = std::sync::Arc::new(http.clone());
    FallbackAccount::new(vec![
        Box::new(TronGrid::mainnet(http).with_listed_heights()),
        Box::new(TronGrid::alchemy_node(node.clone(), keys)),
        Box::new(TronGrid::zan_node(node)),
    ])
}

/// [`tron_provider`] with its own [`default_http_client`].
pub fn default_tron_provider() -> Result<FallbackAccount> {
    Ok(tron_provider(default_http_client()?))
}

/// How long a Bitcoin source may take to connect (ADR-0185). Both answered a greeting within a
/// second; mempool.space once took the connection and dropped it 12 seconds later without one.
pub const BITCOIN_CONNECT: std::time::Duration = std::time::Duration::from_secs(4);

/// The sources that stand in where the first two do not answer (ADR-0187), and the gap between two
/// requests to one of them. Neither says how much it allows: mempool.emzy.de refused one question
/// in three at one a second.
const LAST_BITCOIN_SOURCES: [&str; 2] = ["btcscan.org", "mempool.emzy.de"];
const LAST_BITCOIN_INTERVAL: std::time::Duration = std::time::Duration::from_millis(1_500);

/// A Bitcoin provider using mempool.space; where it does not answer, blockstream.info, btcscan.org
/// and mempool.emzy.de in turn. One rate-limited HTTP client for all.
pub fn default_bitcoin_provider() -> Result<FallbackBitcoin> {
    let http = HttpClient::new(HttpConfig {
        connect_timeout: Some(BITCOIN_CONNECT),
        stand_in: true,
        host_intervals: LAST_BITCOIN_SOURCES
            .map(|host| (host.to_string(), LAST_BITCOIN_INTERVAL))
            .into(),
        ..HttpConfig::default()
    })?;
    Ok(FallbackBitcoin::new(vec![
        Box::new(Esplora::mempool_space(http.clone())),
        Box::new(Esplora::blockstream(http.clone())),
        Box::new(Esplora::btcscan(http.clone())),
        Box::new(Esplora::emzy(http)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_providers() {
        let eth = ethereum_provider(default_http_client().unwrap(), std::sync::Arc::new(|| None));
        assert_eq!(eth.chain(), ct_core::Chain::Ethereum);
        assert_eq!(eth.name(), "eth-mainnet.g.alchemy.com");
        let tron = default_tron_provider().unwrap();
        assert_eq!(tron.chain(), ct_core::Chain::Tron);
        assert_eq!(tron.name(), "api.trongrid.io");
        let config = public_http_config();
        assert_eq!(
            config.host_intervals["eth-mainnet.g.alchemy.com"],
            std::time::Duration::from_millis(50)
        );
        assert_eq!(
            config.host_intervals["mainnet.infura.io"],
            std::time::Duration::from_millis(520)
        );
        assert!(config.user_agent.starts_with("chaintrail/"));
        assert_eq!(
            config.keyed_intervals[TRONGRID_HOST],
            std::time::Duration::from_millis(250)
        );
        assert!(is_tron_key("0b2c4d6e-1a3b-4c5d-8e9f-0a1b2c3d4e5f"));
        assert!(!is_tron_key("short"));
        assert!(!is_tron_key("0b2c4d6e 1a3b 4c5d 8e9f 0a1b2c3d4e5f"));
    }

    #[test]
    fn ids_are_left_out_of_log_lines() {
        let tx = "4a5e1e4baab89f3a32518a88c31bc87f618f76673e2cc77ab2127b7afdeda33b";
        let line =
            format!("tx {tx} not found (status 404) at bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq");
        assert_eq!(redact_ids(&line), "tx … not found (status 404) at …");
        assert_eq!(redact_ids("short words stay"), "short words stay");
    }
}
