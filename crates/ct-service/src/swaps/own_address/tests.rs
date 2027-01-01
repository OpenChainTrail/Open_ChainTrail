//! On made-up payments: only the coins' contracts are real.

use std::sync::Arc;

use ct_core::Confidence;
use ct_providers::Transport;
use ct_trace::account::testing::{MemoryAccount, atx};
use ct_trace::testing::MemoryBitcoin;

use super::*;

mod measure;

const HEIGHT: u64 = 24_000_000;
const AT: u64 = 1_700_000_000 + HEIGHT * 12;
const WHOLE: u128 = 4_000_000_000;

/// Whoever is asked: no answer.
struct NoOne;

#[async_trait::async_trait]
impl Transport for NoOne {
    async fn get_text(&self, _: &str, url: &str) -> Result<String, ProviderError> {
        panic!("asked {url}")
    }
}

fn on(chain: Chain, n: u8) -> Address {
    Address::parse(chain, &format!("0x{}", format!("{n:02x}").repeat(20))).unwrap()
}

/// The first dollar coin compared on the chain.
fn usdc(chain: Chain) -> Asset {
    let contract = contracts_of(chain).next().unwrap();
    Asset::token(chain, Address::parse(chain, contract).unwrap(), "USDC", 6)
}

/// A transaction on Base, or another rollup, that `sender` sent and in which 0x5e… pays `to`, `after` seconds after the payment.
fn on_base(n: u32, sender: u8, to: u8, raw: u128, after: i64) -> AccountTx {
    paid_on(Chain::Base, n, sender, to, raw, after)
}

fn paid_on(chain: Chain, n: u32, sender: u8, to: u8, raw: u128, after: i64) -> AccountTx {
    let who = |n| on(chain, n);
    let mut t = atx(
        n,
        HEIGHT,
        0,
        &who(sender),
        1,
        &[(who(0x5e), who(to), usdc(chain), raw)],
    );
    let time = AT.checked_add_signed(after).unwrap();
    t.chain = chain;
    t.block.as_mut().unwrap().time = time;
    for x in &mut t.transfers {
        x.time = time;
    }
    t
}

/// The notes of a trace that ends where address 2 paid 4,000 USDC to a labelled address of this category, with
/// these transactions on Base.
async fn said(category: &str, more: Option<(u8, u128)>, base: Vec<AccountTx>) -> Vec<SwapView> {
    said_with(category, more, base, Vec::new()).await
}

/// The same with transactions on OP Mainnet too.
async fn said_with(
    category: &str,
    more: Option<(u8, u128)>,
    base: Vec<AccountTx>,
    optimism: Vec<AccountTx>,
) -> Vec<SwapView> {
    let who = |n| on(Chain::Ethereum, n);
    let coin = usdc(Chain::Ethereum);
    let mut paid = vec![(who(2), who(7), coin.clone(), WHOLE)];
    // Something the same transaction gave the payer for it.
    paid.extend(more.map(|(n, raw)| {
        (
            who(7),
            who(2),
            Asset::token(Chain::Ethereum, who(n), "NEW", 18),
            raw,
        )
    }));
    let first = atx(
        40,
        HEIGHT - 50,
        0,
        &who(1),
        1,
        &[(who(1), who(2), coin.clone(), 5_000_000_000)],
    );
    let seed = ct_trace::account::AccountSeed {
        tx_hash: first.hash.clone(),
        to: who(2),
        token: coin.contract.clone(),
        more: Vec::new(),
    };
    let mut ethereum = MemoryAccount::new([first, atx(41, HEIGHT, 0, &who(2), 1, &paid)]);
    ethereum.prices = Some(Prices {
        own: 3_000.0,
        bitcoin: Some(90_000.0),
    });
    let text = format!(
        "[pack]\nid = \"r\"\ntitle = \"r\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"{category}\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"A Service\"\nethereum = [\"{}\"]\n",
        who(7)
    );
    let mut labels = LabelIndex::new();
    labels.add_pack_text(&text, "r.toml", "test").unwrap();
    let config = ct_trace::account::AccountTraceConfig::default();
    let report =
        ct_trace::account::trace_account(&ethereum, &labels, seed, config, &mut |_| {}).await;
    let found = endings(&report.unwrap(), &[]);
    let base = MemoryAccount::new(base).with_chain(Chain::Base);
    let optimism = MemoryAccount::new(optimism).with_chain(Chain::Optimism);
    let accounts: Vec<Box<dyn AccountProvider>> =
        vec![Box::new(ethereum), Box::new(base), Box::new(optimism)];
    let near = NearLedger::with_transport(Arc::new(NoOne));
    let thor = ThorNode::with_transport(Arc::new(NoOne));
    let bitcoin = MemoryBitcoin::new([]);
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
    };
    notes(&readers, found).await
}

fn what(v: &[SwapView]) -> Option<(u8, Confidence, &SwapOutView)> {
    match &v.first()?.record {
        SwapStatus::OwnAddress {
            percent,
            out,
            claim,
        } => Some((*percent, claim.confidence(), out)),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn nearly_the_same_sum_at_the_payers_own_address_is_likely_it() {
    let v = said("bridge", None, vec![on_base(1, 9, 2, 3_996_000_000, 12)]).await;
    let (percent, confidence, out) = what(&v).unwrap();
    assert!((95..100).contains(&percent), "{percent}");
    assert_eq!(confidence, Confidence::Medium);
    assert_eq!(
        (out.chain, &out.recipient),
        (Some(Chain::Base), &on(Chain::Base, 2).to_string())
    );
    assert_eq!((v[0].amount.as_str(), v[0].leads.len()), ("4000000000", 1));
    super::super::tests::as_the_demo_keeps_it("synthetic-swap_own_address", &v);
}

#[tokio::test]
async fn nothing_is_said_where_nothing_shows_it() {
    let fits = || on_base(1, 9, 2, 3_996_000_000, 12);
    let none = |v: Vec<SwapView>| assert!(v.is_empty(), "{v:?}");
    // Nothing there, half of it, somebody else's address, or brought by the address's own transaction.
    none(said("bridge", None, vec![]).await);
    none(said("bridge", None, vec![on_base(1, 9, 2, 2_000_000_000, 12)]).await);
    none(said("bridge", None, vec![on_base(1, 9, 3, 3_996_000_000, 12)]).await);
    none(said("bridge", None, vec![on_base(1, 2, 2, 3_996_000_000, 12)]).await);
    // Too long before; two that fit alike; an address that gets such sums all the time.
    none(said("bridge", None, vec![on_base(1, 9, 2, 3_996_000_000, -90)]).await);
    none(
        said(
            "bridge",
            None,
            vec![fits(), on_base(2, 9, 2, 3_996_000_000, 15)],
        )
        .await,
    );
    let often = (1..20).map(|n| on_base(n, 9, 2, 3_996_000_000, i64::from(n) * 60));
    none(said("bridge", None, often.collect()).await);
    // At an exchange, and where the payment bought another coin.
    none(said("exchange", None, vec![fits()]).await);
    none(said("dex", Some((0xaa, 5_000)), vec![fits()]).await);
}

#[tokio::test]
async fn money_that_arrived_on_op_mainnet_is_found_and_counts_against_the_others() {
    let there = || paid_on(Chain::Optimism, 3, 9, 2, 3_996_000_000, 12);
    let v = said_with("bridge", None, vec![], vec![there()]).await;
    assert_eq!(what(&v).unwrap().2.chain, Some(Chain::Optimism));
    // One that fits as well on another chain: which of the two it was is not known.
    let both = vec![on_base(1, 9, 2, 3_996_000_000, 12)];
    assert!(
        said_with("bridge", None, both, vec![there()])
            .await
            .is_empty()
    );
}

#[test]
fn one_receipt_is_never_named_for_two_payments() {
    let note = |tx: &str| {
        let d = Deposit {
            tx: tx.into(),
            address: on(Chain::Ethereum, 7),
            asset: usdc(Chain::Ethereum),
            whole: WHOLE,
            traced: WHOLE,
            leads: vec![0],
            labelled: false,
        };
        view(OWN_ADDRESS, &d, SwapStatus::NoRecord)
    };
    let mut two = vec![note("a"), note("b")];
    one_for_one(&mut two);
    assert!(two.is_empty());
    let mut one = vec![note("a")];
    one_for_one(&mut one);
    assert_eq!(one.len(), 1);
}

#[test]
fn ether_paid_beside_a_token_is_the_fee() {
    let who = |n| on(Chain::Ethereum, n);
    let ether = Asset::native(Chain::Ethereum);
    let (coin, a) = (usdc(Chain::Ethereum), who(2));
    let fee = (a.clone(), who(7), ether.clone(), 1_000_000_000_000_000);
    let paid = atx(
        1,
        HEIGHT,
        0,
        &a,
        1,
        &[(a.clone(), who(7), coin.clone(), WHOLE), fee.clone()],
    );
    assert_eq!(gave(&paid), Some((coin, WHOLE)));
    assert_eq!(
        gave(&atx(1, HEIGHT, 0, &a, 1, &[fee])),
        Some((ether, 1_000_000_000_000_000))
    );
}
