//! On made-up payments: only the coins' contracts are real.

use std::ops::RangeInclusive;
use std::sync::Arc;

use ct_core::Confidence;
use ct_providers::Transport;
use ct_providers::alchemy::elsewhere::{Arrived, ArrivedReader};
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

/// A trace on this chain that ends where address 2 paid 4,000 USDC to a labelled address, and what it ended in.
async fn ended(
    chain: Chain,
    category: &str,
    more: Option<(u8, u128)>,
) -> (MemoryAccount, Vec<Ending>) {
    let who = |n| on(chain, n);
    let coin = usdc(chain);
    let mut paid = vec![(who(2), who(7), coin.clone(), WHOLE)];
    // Something the same transaction gave the payer for it.
    paid.extend(more.map(|(n, raw)| (who(7), who(2), Asset::token(chain, who(n), "NEW", 18), raw)));
    let mut first = atx(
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
    let mut last = atx(41, HEIGHT, 0, &who(2), 1, &paid);
    (first.chain, last.chain) = (chain, chain);
    let mut provider = MemoryAccount::new([first, last]).with_chain(chain);
    provider.prices = Some(Prices {
        own: 3_000.0,
        bitcoin: Some(90_000.0),
    });
    let text = format!(
        "[pack]\nid = \"r\"\ntitle = \"r\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"{category}\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"A Service\"\n{} = [\"{}\"]\n",
        chain.as_str(),
        who(7)
    );
    let mut labels = LabelIndex::new();
    labels.add_pack_text(&text, "r.toml", "test").unwrap();
    let config = ct_trace::account::AccountTraceConfig::default();
    let report =
        ct_trace::account::trace_account(&provider, &labels, seed, config, &mut |_| {}).await;
    let found = endings(&report.unwrap(), &[]);
    (provider, found)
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
    said_further(category, more, base, optimism, &[]).await
}

/// And on the chains read only for this.
async fn said_further(
    category: &str,
    more: Option<(u8, u128)>,
    base: Vec<AccountTx>,
    optimism: Vec<AccountTx>,
    further: &[Further],
) -> Vec<SwapView> {
    let (ethereum, found) = ended(Chain::Ethereum, category, more).await;
    let base = MemoryAccount::new(base).with_chain(Chain::Base);
    let optimism = MemoryAccount::new(optimism).with_chain(Chain::Optimism);
    let accounts: Vec<Box<dyn AccountProvider>> =
        vec![Box::new(ethereum), Box::new(base), Box::new(optimism)];
    noted(&accounts, further, found).await
}

/// What is said of these ends, with these chains to read.
async fn noted(
    accounts: &[Box<dyn AccountProvider>],
    further: &[Further],
    found: Vec<Ending>,
) -> Vec<SwapView> {
    let near = NearLedger::with_transport(Arc::new(NoOne));
    let thor = ThorNode::with_transport(Arc::new(NoOne));
    let bitcoin = MemoryBitcoin::new([]);
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts,
        further,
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

#[tokio::test]
async fn a_payment_that_leaves_each_of_the_traced_chains_is_followed() {
    for chain in [
        Chain::Ethereum,
        Chain::Arbitrum,
        Chain::Optimism,
        Chain::Base,
    ] {
        let (from, found) = ended(chain, "bridge", None).await;
        assert_eq!(found.len(), 1, "{chain:?}");
        let to = if chain == Chain::Ethereum {
            Chain::Base
        } else {
            Chain::Ethereum
        };
        let mut there =
            MemoryAccount::new([paid_on(to, 1, 9, 2, 3_996_000_000, 12)]).with_chain(to);
        // Asked of Ethereum.
        there.prices = from.prices;
        let accounts: Vec<Box<dyn AccountProvider>> = vec![Box::new(from), Box::new(there)];
        let v = noted(&accounts, &[], found).await;
        let (_, confidence, out) = what(&v).unwrap();
        assert_eq!(confidence, Confidence::Medium, "{chain:?}");
        let payer = on(to, 2).to_string();
        assert_eq!((out.chain, &out.recipient), (Some(to), &payer), "{chain:?}");
    }
}

/// Address 2 got this much of a contract `after` seconds after the payment, on the chain of that name, in a
/// transaction of `sender`; the other chains show nothing, or cannot be read.
struct OneChain {
    here: bool,
    paid: Arrived,
    sender: u8,
    /// What the jump of the balance shows.
    jump: Option<Arrived>,
}

#[async_trait::async_trait]
impl ArrivedReader for OneChain {
    async fn arrived(
        &self,
        address: &str,
        tokens: &[&str],
        from: u64,
        to: u64,
    ) -> Result<Vec<Arrived>, ProviderError> {
        assert!(address == on(Chain::Ethereum, 2).as_str() && (from..=to).contains(&AT));
        assert!(!tokens.is_empty());
        Ok(Vec::from_iter(self.here.then(|| self.paid.clone())))
    }

    async fn ether_jump(
        &self,
        _: &str,
        _: u64,
        wanted: RangeInclusive<u128>,
    ) -> Result<Option<Arrived>, ProviderError> {
        Ok(self.jump.clone().filter(|j| wanted.contains(&j.raw)))
    }

    async fn sender(&self, _: &str) -> Result<String, ProviderError> {
        Ok(on(Chain::Ethereum, self.sender).to_string())
    }
}

/// Not switched on for the key.
struct Off;

#[async_trait::async_trait]
impl ArrivedReader for Off {
    async fn arrived(
        &self,
        _: &str,
        _: &[&str],
        _: u64,
        _: u64,
    ) -> Result<Vec<Arrived>, ProviderError> {
        Err(ProviderError::Unsupported("off".into()))
    }

    async fn ether_jump(
        &self,
        _: &str,
        _: u64,
        _: RangeInclusive<u128>,
    ) -> Result<Option<Arrived>, ProviderError> {
        unreachable!()
    }

    async fn sender(&self, _: &str) -> Result<String, ProviderError> {
        unreachable!()
    }
}

/// On BNB Chain a dollar coin has 18 decimals.
fn bnb(sender: u8, raw: u128) -> Vec<Further> {
    Further::each(|of| {
        Box::new(OneChain {
            here: of.name == "BNB Chain",
            paid: Arrived {
                tx: format!("0x{}", "ab".repeat(32)),
                contract: Some("0x55d398326f99059ff775485246999027b3197955".into()),
                raw,
                time: AT + 12,
            },
            sender,
            jump: None,
        })
    })
}

#[tokio::test]
async fn money_that_arrived_on_a_chain_read_only_for_this_is_found_there() {
    const ARRIVED: u128 = 3_996_000_000_000_000_000_000;
    let found = said_further("bridge", None, vec![], vec![], &bnb(9, ARRIVED)).await;
    let (percent, confidence, out) = what(&found).unwrap();
    assert!((95..100).contains(&percent) && confidence == Confidence::Medium);
    assert_eq!((out.chain, out.chain_name.as_str()), (None, "BNB Chain"));
    let SwapSeen::Paid { asset, amount, .. } = &out.shown else {
        panic!("{out:?}")
    };
    assert_eq!((asset.symbol.as_str(), asset.decimals), ("USDT", 18));
    assert_eq!(amount, &ARRIVED.to_string());
    // Brought by its own transaction, half of it, or one that fits as well on Base.
    for further in [bnb(2, ARRIVED), bnb(9, ARRIVED / 2)] {
        let none = said_further("bridge", None, vec![], vec![], &further).await;
        assert!(none.is_empty(), "{none:?}");
    }
    let both = vec![on_base(1, 9, 2, 3_996_000_000, 12)];
    let none = said_further("bridge", None, both, vec![], &bnb(9, ARRIVED)).await;
    assert!(none.is_empty(), "{none:?}");
}

/// Ether that no list shows is found by the balance, for a payment in ether alone.
#[tokio::test]
async fn ether_a_contract_paid_is_found_by_the_balance() {
    let got = async |asset: Asset, sender: u8| {
        let (tx, whole) = (format!("0x{}", "ab".repeat(32)), 10u128.pow(18));
        let arrived = |raw| Arrived {
            tx: tx.clone(),
            contract: None,
            raw,
            time: AT + 12,
        };
        let there = Further::each(|_| {
            Box::new(OneChain {
                here: false,
                paid: arrived(0),
                sender,
                jump: Some(arrived(whole / 100 * 99)),
            })
        });
        let of = Ending {
            tx: tx.clone(),
            address: on(Chain::Ethereum, 7),
            asset: asset.clone(),
            traced: whole,
            lead: 0,
        };
        let payment = Payment {
            of: &of,
            payer: on(Chain::Ethereum, 2),
            asset,
            whole,
            at: AT,
            price: Prices {
                own: 1.0,
                bitcoin: None,
            },
        };
        let found = payment.jump_further(there.last().unwrap()).await.unwrap();
        Vec::from_iter(found.iter().map(|g| g.raw / 10u128.pow(16)))
    };
    let ether = Asset::native(Chain::Ethereum);
    assert_eq!(got(ether.clone(), 9).await, [99]);
    // The payer's own transaction is none.
    assert!(got(ether, 2).await.is_empty());
    assert!(got(usdc(Chain::Ethereum), 9).await.is_empty());
}

#[tokio::test]
async fn chains_the_key_does_not_read_are_named_in_one_line() {
    let off = Further::each(|_| Box::new(Off));
    let base = vec![on_base(1, 9, 2, 3_996_000_000, 12)];
    let found = said_further("bridge", None, base, vec![], &off).await;
    let SwapStatus::OwnAddress { claim, .. } = &found[0].record else {
        panic!("{found:?}")
    };
    let Claim::Inference { evidence, .. } = claim.as_ref() else {
        panic!("{claim:?}")
    };
    let said = "BNB Chain, Polygon, Avalanche, Linea, Unichain and Scroll could not be read: it may have arrived there";
    assert_eq!(evidence.last().unwrap(), said);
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
