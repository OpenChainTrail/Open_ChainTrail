//! An account named by its key (TRACING.md §3.7, ADR-0133), on in-memory data.

use ct_core::{
    AccountTx, Address, Chain, Claim, Confidence, EntityCategory, Label, LabelLookup, SignedTx,
};
use ct_trace::account::testing::{
    AccountRecorder, AccountReplay, MemoryAccount, atx, eth, hash, token,
};
use ct_trace::account::{AccountSeed, AccountTraceConfig, AccountTraceReport, trace_account};
use ct_trace::same_key::account_twins;
use ct_trace::{LeadKind, MemoryLabels, NoLabels};

const HEURISTIC: &str = "label.same_key";

/// `n` pays 100 tokens to `to` in transaction `tx`.
fn pays(tx: u32, n: u16, to: u16) -> AccountTx {
    atx(
        tx,
        100 + u64::from(tx),
        0,
        &eth(n),
        0,
        &[(eth(n), eth(to), token(500), 100_000_000)],
    )
}

/// The address of `n`'s key on `chain`.
fn on(chain: Chain, n: u16) -> Address {
    let mut twins = account_twins(&eth(n)).into_iter();
    twins.find(|a| a.chain() == chain).unwrap()
}

fn label(address: Address, category: EntityCategory, confidence: Confidence) -> Label {
    Label {
        address,
        entity: "Gate".into(),
        category,
        claim: Claim::Attribution {
            source: "test-pack".into(),
            confidence,
            as_of: None,
            url: None,
        },
        note: None,
    }
}

fn exchange(address: Address, confidence: Confidence) -> MemoryLabels {
    MemoryLabels::new([label(address, EntityCategory::Exchange, confidence)])
}

async fn trace(p: &dyn ct_providers::AccountProvider, l: &dyn LabelLookup) -> AccountTraceReport {
    let seed = AccountSeed {
        tx_hash: hash(1),
        to: eth(2),
        token: Some(eth(500)),
        more: Vec::new(),
    };
    let config = AccountTraceConfig {
        min_amount: Some(1),
        ..Default::default()
    };
    let r = trace_account(p, l, seed, config, &mut |_| {})
        .await
        .unwrap();
    let total: u128 = r.leads.iter().map(|l| l.seed_equivalent).sum();
    assert_eq!(total + r.stats.below_threshold, 100_000_000);
    r
}

/// 1 pays 2, who pays 7, whose own key has signed: 7 paid 8.
fn chain() -> MemoryAccount {
    MemoryAccount::new([pays(1, 1, 2), pays(2, 2, 7), pays(3, 7, 9)])
}

fn named(r: &AccountTraceReport) -> Option<Confidence> {
    let l = r.leads.iter().find(|l| l.address == Some(eth(7)))?;
    match &l.claim {
        Claim::Inference {
            heuristic,
            confidence,
            ..
        } if heuristic == HEURISTIC => {
            assert_eq!(l.kind, LeadKind::Endpoint);
            assert_eq!(l.title, "Likely Gate (exchange)");
            Some(*confidence)
        }
        _ => None,
    }
}

#[tokio::test]
async fn an_unnamed_end_takes_the_name_of_its_key_on_another_chain() {
    assert_eq!(named(&trace(&chain(), &NoLabels).await), None);
    let from_tron = exchange(on(Chain::Tron, 7), Confidence::High);
    let r = trace(&chain(), &from_tron).await;
    assert_eq!(named(&r), Some(Confidence::Medium));
    let from_base = exchange(on(Chain::Base, 7), Confidence::High);
    let r = trace(&chain(), &from_base).await;
    assert_eq!(named(&r), Some(Confidence::High));
    assert!(r.labels_seen.is_empty(), "it carries no label itself");
}

#[tokio::test]
async fn an_account_that_never_signed_keeps_no_name() {
    let p = MemoryAccount::new([pays(1, 1, 2), pays(2, 2, 7)]);
    let l = exchange(on(Chain::Base, 7), Confidence::High);
    assert_eq!(named(&trace(&p, &l).await), None);
}

#[tokio::test]
async fn a_contract_with_the_same_digits_is_no_account_of_the_key() {
    let p = MemoryAccount::new([pays(1, 1, 2), pays(2, 2, 7)]).with_contract(&eth(7), None);
    let l = exchange(on(Chain::Base, 7), Confidence::High);
    let r = trace(&p, &l).await;
    assert_eq!(named(&r), None);
    assert_eq!(p.calls.lock().unwrap().get("own_signature"), None);
}

/// Nothing is asked where no other chain names the digits, and once where one does.
#[tokio::test]
async fn the_proof_is_asked_for_only_where_there_is_a_name() {
    let p = chain();
    trace(&p, &NoLabels).await;
    assert_eq!(p.calls.lock().unwrap().get("own_signature"), None);
    trace(&p, &exchange(on(Chain::Tron, 7), Confidence::High)).await;
    assert_eq!(p.calls.lock().unwrap().get("own_signature"), Some(&1));
}

#[tokio::test]
async fn a_tron_account_run_by_another_key_keeps_no_name() {
    let l = exchange(on(Chain::Base, 7), Confidence::High);
    let signed = |key: u16| {
        let mut p = chain().with_chain(Chain::Tron);
        let tx = SignedTx {
            time: 1,
            tx_hash: hash(3),
            key: eth(key),
        };
        p.signed.insert(eth(7), vec![tx]);
        p
    };
    assert_eq!(named(&trace(&signed(7), &l).await), Some(Confidence::High));
    assert_eq!(named(&trace(&signed(8), &l).await), None);
}

/// The address's own label comes first, unless it is a weak one of a service.
#[tokio::test]
async fn an_addresss_own_label_comes_first() {
    let twin = || {
        label(
            on(Chain::Base, 7),
            EntityCategory::Exchange,
            Confidence::High,
        )
    };
    let own =
        |category, confidence| MemoryLabels::new([label(eth(7), category, confidence), twin()]);
    let r = trace(&chain(), &own(EntityCategory::Exchange, Confidence::Medium)).await;
    assert_eq!(named(&r), None);
    let r = trace(&chain(), &own(EntityCategory::Exchange, Confidence::Low)).await;
    assert_eq!(named(&r), Some(Confidence::High));
    let r = trace(&chain(), &own(EntityCategory::Scam, Confidence::Low)).await;
    assert_eq!(named(&r), None);
}

/// A deposit address is named after the wallet it pays, also where only another chain names it.
#[tokio::test]
async fn a_deposit_address_is_named_by_the_key_of_the_wallet_it_pays() {
    let p = MemoryAccount::new([
        pays(1, 1, 2),
        pays(2, 2, 5),
        pays(3, 5, 7),
        pays(4, 3, 5),
        pays(5, 5, 7),
        pays(6, 7, 9),
    ]);
    let r = trace(&p, &exchange(on(Chain::Tron, 7), Confidence::High)).await;
    let deposit = r.leads.iter().find(|l| l.address == Some(eth(5)));
    let l = deposit.expect("the deposit address ends the trace");
    assert_eq!(l.title, "Likely Gate (exchange): deposit address");
    assert!(l.claim.confidence() <= Confidence::Medium);
}

/// An address named by its key whose own history shows a deposit address is still said to be one:
/// by the deposit rule where that has a name, else with the key's name.
#[tokio::test]
async fn a_named_address_that_forwards_everything_is_still_a_deposit_address() {
    let txs = || {
        MemoryAccount::new([
            pays(1, 1, 2),
            pays(2, 2, 7),
            pays(3, 7, 9),
            pays(4, 3, 7),
            pays(5, 7, 9),
        ])
    };
    let end = |r: &AccountTraceReport| {
        let l = r.leads.iter().find(|l| l.address == Some(eth(7))).unwrap();
        let Claim::Inference {
            heuristic,
            evidence,
            ..
        } = &l.claim
        else {
            panic!("{l:?}");
        };
        (l.title.clone(), heuristic.clone(), evidence.join("; "))
    };
    let twin = || {
        let c = EntityCategory::Exchange;
        label(on(Chain::Base, 7), c, Confidence::High)
    };
    let title = "Likely Gate (exchange): deposit address";
    // The wallet it pays has a label.
    let wallet = label(eth(9), EntityCategory::Exchange, Confidence::High);
    let r = trace(&txs(), &MemoryLabels::new([twin(), wallet])).await;
    let (t, rule, _) = end(&r);
    assert_eq!(
        (t.as_str(), rule.as_str()),
        (title, "account.deposit_address")
    );
    // It has none, but is busy: the deposit rule alone would name nobody.
    let busy = || txs().with_activity(&eth(9), 20_000, 0);
    let r = trace(&busy(), &NoLabels).await;
    assert_eq!(end(&r).0, "Likely service: deposit address");
    let r = trace(&busy(), &MemoryLabels::new([twin()])).await;
    let (t, rule, evidence) = end(&r);
    assert_eq!((t.as_str(), rule.as_str()), (title, HEURISTIC));
    assert!(evidence.contains("own key signed") && evidence.contains("forwarded"));
}

/// A saved trace makes the same result again from what it kept, without the labels of today.
#[tokio::test]
async fn a_recorded_trace_replays_with_the_name() {
    let p = chain();
    let l = exchange(on(Chain::Base, 7), Confidence::High);
    let rec = AccountRecorder::new(&p);
    let live = trace(&rec, &rec.labels(&l)).await;
    let recording = rec.into_recording();
    assert_eq!(recording.own_keys[&eth(7).to_string()], hash(3));
    assert_eq!(recording.twins.len(), 1);
    let replay = AccountReplay::new(recording);
    let again = trace(&replay, &replay.labels(&NoLabels)).await;
    assert_eq!(
        serde_json::to_value(&again).unwrap(),
        serde_json::to_value(&live).unwrap()
    );
    assert!(replay.misses().is_empty(), "{:?}", replay.misses());
}
