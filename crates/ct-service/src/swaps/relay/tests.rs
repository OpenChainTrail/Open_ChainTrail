//! On made-up payments: only the depository's address is a real one.

use std::sync::Arc;

use ct_core::{AccountTx, Amount};
use ct_providers::Transport;
use ct_trace::account::testing::{MemoryAccount, atx};
use ct_trace::testing::MemoryBitcoin;

use super::*;

mod measure;

const NUMBER: &str = "8c1f3b5d7e9a20c46f8b1d3e5a7c90b2d4f6e8a1c3b5970d2e4f6a8b1c3d5e7f";
/// The block of the payment into the depository, and its time in the made-up chain.
const HEIGHT: u64 = 24_000_000;
const AT: u64 = 1_700_000_000 + HEIGHT * 12;
const LATER: u64 = AT + 86_400;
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

fn usdc(chain: Chain) -> Asset {
    Asset::token(chain, on(chain, 0xc0), "USDC", 6)
}

fn depository() -> Address {
    Address::parse(Chain::Ethereum, RELAY_DEPOSITORY).unwrap()
}

/// 5,000 USDC to a wallet that pays 4,000 of them into the depository.
fn paid_in() -> Vec<AccountTx> {
    let who = |n| on(Chain::Ethereum, n);
    let coin = usdc(Chain::Ethereum);
    vec![
        atx(
            40,
            HEIGHT - 50,
            0,
            &who(1),
            1,
            &[(who(1), who(2), coin.clone(), 5_000_000_000)],
        ),
        atx(
            41,
            HEIGHT,
            0,
            &who(2),
            1,
            &[(who(2), depository(), coin, WHOLE)],
        ),
    ]
}

/// Transaction `n` on Base, `after` seconds after the payment, in which the service's wallet pays `to`.
fn pays_on_base(n: u32, to: u8, after: i64) -> AccountTx {
    let (from, to) = (on(Chain::Base, 0x5e), on(Chain::Base, to));
    let mut t = atx(
        n,
        HEIGHT,
        0,
        &from,
        1,
        &[(from.clone(), to, usdc(Chain::Base), 3_998_000_000)],
    );
    let time = AT.checked_add_signed(after).unwrap();
    t.chain = Chain::Base;
    t.block.as_mut().unwrap().time = time;
    for x in &mut t.transfers {
        x.time = time;
    }
    t
}

fn order(paid: u128) -> RelayOrder {
    RelayOrder {
        from: on(Chain::Ethereum, 2),
        token: usdc(Chain::Ethereum).contract,
        paid,
        number: NUMBER.into(),
    }
}

/// The notes of a trace of that payment, with these records of it and these answers on Base.
async fn said(orders: Vec<RelayOrder>, answers: Vec<AccountTx>, now: u64) -> Vec<SwapView> {
    let txs = paid_in();
    let text = format!(
        "[pack]\nid = \"r\"\ntitle = \"r\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"bridge\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"Relay\"\nethereum = [\"{RELAY_DEPOSITORY}\"]\n",
    );
    let mut labels = LabelIndex::new();
    labels.add_pack_text(&text, "r.toml", "test").unwrap();
    let seed = ct_trace::account::AccountSeed {
        tx_hash: txs[0].hash.clone(),
        to: on(Chain::Ethereum, 2),
        token: usdc(Chain::Ethereum).contract,
        more: Vec::new(),
    };
    let paid = txs[1].hash.clone();
    let mut ethereum = MemoryAccount::new(txs);
    ethereum.relays.insert(paid.clone(), orders);
    // The payment's own call data ends with the number too, as on the real chain.
    ethereum.relayed.insert(NUMBER.into(), vec![paid]);
    let config = ct_trace::account::AccountTraceConfig::default();
    let report =
        ct_trace::account::trace_account(&ethereum, &labels, seed, config, &mut |_| {}).await;
    let found = payments(&report.unwrap());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].paid.leads.len(), found[0].at), (1, Some(AT)));
    let hashes = answers.iter().map(|t| t.hash.clone()).collect();
    let mut base = MemoryAccount::new(answers).with_chain(Chain::Base);
    base.relayed.insert(NUMBER.into(), hashes);
    let accounts: Vec<Box<dyn AccountProvider>> = vec![Box::new(ethereum), Box::new(base)];
    let near = NearLedger::with_transport(Arc::new(NoOne));
    let thor = ThorNode::with_transport(Arc::new(NoOne));
    let bitcoin = MemoryBitcoin::new([]);
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    notes(&readers, found, now).await
}

fn out_of(v: &[SwapView]) -> &SwapOutView {
    match &v[0].record {
        SwapStatus::Recorded { memo, outs, .. } if outs.len() == 1 => {
            assert_eq!(memo, NUMBER);
            &outs[0]
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn the_payout_is_found_by_its_number_whoever_it_goes_to() {
    // To the payer's own address, minutes later, and to somebody else's within the seconds looked through.
    for (to, after) in [(2, 500), (9, 30), (9, -8)] {
        let v = said(vec![order(WHOLE)], vec![pays_on_base(1, to, after)], LATER).await;
        let o = out_of(&v);
        assert_eq!(o.chain, Some(Chain::Base));
        assert_eq!(o.recipient, on(Chain::Base, to).to_string());
        let SwapSeen::Paid {
            amount,
            traced,
            time,
            names_deposit,
            matched,
            ..
        } = &o.shown
        else {
            panic!("{o:?}")
        };
        assert_eq!(
            (amount.as_str(), traced.as_str()),
            ("3998000000", "3998000000")
        );
        assert_eq!(*time, AT.checked_add_signed(after));
        assert_eq!((*names_deposit, matched.is_none()), (Some(true), true));
        // Both halves go to "Verify facts".
        let [link] = &links(Chain::Ethereum, &v)[..] else {
            panic!()
        };
        assert_eq!(
            (link.paid_on, link.answered_on),
            (Chain::Ethereum, Chain::Base)
        );
        assert_eq!(
            (&link.paid_tx, link.number.as_str()),
            (&v[0].deposit_tx, NUMBER)
        );
        assert_eq!(Some(&link.answer_tx), o.tx.as_ref());
    }
}

#[tokio::test]
async fn nothing_is_named_without_one_answer() {
    let reason = |v: &[SwapView]| match &out_of(v).shown {
        SwapSeen::Unclear { reason } => reason.clone(),
        other => panic!("{other:?}"),
    };
    // Somebody else's, later than is looked through; then the chain has not got that far.
    let late = || vec![pays_on_base(1, 9, 60)];
    let v = said(vec![order(WHOLE)], late(), LATER).await;
    let why = reason(&v);
    assert!(why.starts_with("no transaction on Ethereum, Base carries its number"));
    assert!(why.contains("does not read"), "{why}");
    assert!(links(Chain::Ethereum, &v).is_empty());
    let v = said(vec![order(WHOLE)], late(), AT + 5).await;
    assert!(reason(&v).contains("yet; look again"));
    // Two that carry it.
    let two = vec![pays_on_base(1, 9, 3), pays_on_base(2, 9, 4)];
    let v = said(vec![order(WHOLE)], two, LATER).await;
    assert!(reason(&v).contains("more than one"));
    // One that does not show whom it paid: named, without a recipient.
    let mut bare = pays_on_base(1, 9, 3);
    let other = on(Chain::Base, 8);
    let mut second = bare.transfers[0].clone();
    second.to = other;
    second.amount = Amount::new(5, 6);
    bare.transfers.push(second);
    let v = said(vec![order(WHOLE)], vec![bare], LATER).await;
    assert!(reason(&v).contains("one address it paid"));
    assert!(out_of(&v).tx.is_some());
}

#[tokio::test]
async fn a_record_of_another_payment_or_twice_the_same_says_nothing() {
    for orders in [vec![], vec![order(WHOLE + 1)], vec![order(WHOLE); 2]] {
        let v = said(orders, vec![pays_on_base(1, 2, 3)], LATER).await;
        assert!(matches!(v[0].record, SwapStatus::NoRecord));
    }
}

/// The UI's demo of a payment through Relay.
#[tokio::test]
async fn the_demo_is_what_the_service_gives() {
    let v = said(vec![order(WHOLE)], vec![pays_on_base(1, 9, 3)], LATER).await;
    super::super::tests::as_the_demo_keeps_it("synthetic-swap_relay", &v);
}
