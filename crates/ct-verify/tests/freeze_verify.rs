//! Issuer freeze lists checked with the verifier's own requests (ADR-0051): Infura's node at a
//! fixed block for Ethereum, with a listing the app's reader found (block 26,618,280,
//! transaction 0x57aeda9b…, see ct-providers' `freeze_lists_read_from_the_contract…`), and
//! PublicNode's Tron full node. Real answers saved; Infura's key replaced by `<key>`.
//!
//! Record missing answers once with a real key:
//! `CT_RECORD_FIXTURES=1 CT_INFURA_KEY=… cargo test -p ct-verify --test freeze_verify -- --test-threads=1`

use ct_verify::account::eth::{EthRpc, INFURA_API};
use ct_verify::account::freeze::{TRON_PUBLICNODE, eth_listed, eth_listing, tron_listed};

mod common;
use common::{Fixtures, INFURA_TEST_KEY, Redacted, env_or};

const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const USDC: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
const LISTED: &str = "0xea7d7a3998ce69b24a053f526679a40139848d72";
const LISTING_BLOCK: u64 = 26_618_280;
const LISTING_TX: &str = "0x57aeda9b6beae1dd662ac41b88f140a01a131bf55a07b6d62da90cf9513185bf";
const NOT_LISTED: &str = "0xd8da6bf26964af9d7eed9e03e53415d37aa96045";
/// A block after the listing, fixed so the saved answers stay true.
const LATER: u64 = 26_628_957;

fn infura(set: &str) -> EthRpc {
    let key = env_or("CT_INFURA_KEY", INFURA_TEST_KEY);
    let t = Redacted {
        inner: Fixtures::open(set),
        secret: key.clone(),
    };
    EthRpc::infura_with(INFURA_API, key, std::sync::Arc::new(t))
}

#[tokio::test]
async fn infura_agrees_on_the_list_and_the_listing() {
    let inf = infura("freeze_infura");
    assert!(eth_listed(&inf, USDT, LISTED, LATER).await.unwrap());
    assert!(
        !eth_listed(&inf, USDT, LISTED, LISTING_BLOCK - 1)
            .await
            .unwrap()
    );
    assert!(!eth_listed(&inf, USDT, NOT_LISTED, LATER).await.unwrap());
    assert!(!eth_listed(&inf, USDC, NOT_LISTED, LATER).await.unwrap());
    assert!(
        eth_listing(&inf, USDT, LISTED, LISTING_BLOCK, LISTING_TX)
            .await
            .unwrap()
    );
    // A block off, or the other issuer's contract: not that listing.
    assert!(
        !eth_listing(&inf, USDT, LISTED, LISTING_BLOCK + 1, LISTING_TX)
            .await
            .unwrap()
    );
    assert!(
        eth_listed(&inf, USDT, NOT_LISTED, 0)
            .await
            .is_ok_and(|l| !l)
    );
}

#[tokio::test]
async fn publicnode_answers_for_tron() {
    let f = Fixtures::open("freeze_tron_publicnode");
    let usdt = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
    let listed = tron_listed(
        f.as_ref(),
        "tron-rpc.publicnode.com",
        TRON_PUBLICNODE,
        usdt,
        "TZ8Rni5ixMx6SKVFY4Qz7QdZYnbtRuGCVR",
    )
    .await;
    assert!(listed.unwrap());
    let not = tron_listed(
        f.as_ref(),
        "tron-rpc.publicnode.com",
        TRON_PUBLICNODE,
        usdt,
        "TV6MuMXfmLbBqPZvBHdwFsDnQeVfnmiuSi",
    )
    .await;
    assert!(!not.unwrap());
}
