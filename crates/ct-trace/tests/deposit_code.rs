//! A deposit contract known by its code (TRACING.md §4.1a, rule 14a, ADR-0127), on in-memory data.

use ct_core::{
    AccountTx, Chain, Claim, CodeFamily, Confidence, EntityCategory, Label, LabelLookup,
};
use ct_heuristics::account::{
    DEPOSIT_CODE_MEDIUM_PAYING, DEPOSIT_CODE_MIN_PAYING, SAFE_PROXY_CODE_HASHES,
};
use ct_trace::account::testing::{
    AccountRecorder, AccountReplay, MemoryAccount, atx, eth, hash, token,
};
use ct_trace::account::{
    AccountLead, AccountSeed, AccountTraceConfig, AccountTraceReport, trace_account,
};
use ct_trace::{Direction, LeadKind, MemoryLabels, NoLabels};

/// The code of the deposit contracts in these tests.
const CODE: &str = "0x7a3670f78c75958f13f8579474b348612a80af61fa9b61b2c81c415523f17059";
const HEURISTIC: &str = "account.deposit_code";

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

/// 1 pays 2, who pays contract 7; the contract has the listed code and has paid nobody yet.
fn into_contract() -> MemoryAccount {
    MemoryAccount::new([pays(1, 1, 2), pays(2, 2, 7)]).with_code(&eth(7), CODE)
}

fn family(paying: u64) -> CodeFamily {
    CodeFamily {
        pays: eth(50),
        contracts: 952_460,
        paying,
        source: "list-033".into(),
        as_of: Some("2026-12-22".into()),
    }
}

fn label(n: u16, entity: &str, category: EntityCategory, confidence: Confidence) -> Label {
    Label {
        address: eth(n),
        entity: entity.into(),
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

/// The listed code with `paying` contracts seen paying wallet 50, and these labels.
fn labels(paying: u64, labels: impl IntoIterator<Item = Label>) -> MemoryLabels {
    MemoryLabels::new(labels).with_code(Chain::Ethereum, CODE, family(paying))
}

fn exchange(confidence: Confidence) -> Label {
    label(50, "Bitso", EntityCategory::Exchange, confidence)
}

async fn trace(
    p: &dyn ct_providers::AccountProvider,
    l: &dyn LabelLookup,
    tx: u32,
    to: u16,
    direction: Direction,
) -> AccountTraceReport {
    let seed = AccountSeed {
        tx_hash: hash(tx),
        to: eth(to),
        token: Some(eth(500)),
        more: Vec::new(),
    };
    let config = AccountTraceConfig {
        min_amount: Some(1),
        direction,
        ..Default::default()
    };
    let r = trace_account(p, l, seed, config, &mut |_| {})
        .await
        .expect("trace runs");
    assert_eq!(r.accounted(), r.seed_amount + r.stats.over_allocated);
    r
}

/// The one lead of a forward trace that ends at contract 7.
async fn end(p: &MemoryAccount, l: &dyn LabelLookup) -> (AccountLead, AccountTraceReport) {
    let r = trace(p, l, 1, 2, Direction::Forward).await;
    assert_eq!(r.leads.len(), 1, "{r:#?}");
    let lead = r.leads[0].clone();
    assert_eq!(lead.address, Some(eth(7)));
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(lead.amount, 100_000_000);
    (lead, r)
}

fn inference(l: &AccountLead) -> (&str, Confidence, &[String]) {
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = &l.claim
    else {
        panic!("not an inference: {l:#?}")
    };
    assert_eq!(l.confidence, *confidence);
    (heuristic, *confidence, evidence)
}

#[tokio::test]
async fn a_deposit_contract_is_named_by_the_wallet_its_kind_pays() {
    let (l, r) = end(&into_contract(), &labels(465, [exchange(Confidence::High)])).await;
    assert_eq!(l.title, "Likely Bitso (exchange): deposit address");
    assert_eq!(l.category, Some(EntityCategory::Exchange));
    let (heuristic, confidence, evidence) = inference(&l);
    assert_eq!(heuristic, HEURISTIC);
    // Never High, whatever the label: the count is of the contracts seen paying.
    assert_eq!(confidence, Confidence::Medium);
    let all = evidence.join("\n");
    for part in [
        "that of 952,460 contracts on Ethereum (list list-033, counted 2026-12-22)",
        "465 of them were seen paying out, most often to 0x0000000000000000000000000000000000000032",
        "labelled Bitso by test-pack",
    ] {
        assert!(all.contains(part), "{part:?} in {all}");
    }
    // The label the name comes from is among those the trace shows, with its own source.
    assert!(
        r.labels_seen
            .iter()
            .any(|s| s.address == eth(50) && s.entity == "Bitso")
    );
    // Without the list the same trace ends at a contract nobody knows, as before.
    let (before, _) = end(
        &into_contract(),
        &MemoryLabels::new([exchange(Confidence::High)]),
    )
    .await;
    assert_eq!(before.title, "Sent to a contract (not identified)");
    assert_eq!(inference(&before).0, "account.contract");
}

/// The level is the lower of the two: what was counted and the label of the wallet.
#[tokio::test]
async fn a_name_that_is_not_sure_enough_is_a_possibility_only() {
    for (paying, sure, why) in [
        (
            DEPOSIT_CODE_MEDIUM_PAYING - 1,
            Confidence::High,
            "too few of these contracts",
        ),
        (
            DEPOSIT_CODE_MIN_PAYING,
            Confidence::Low,
            "too few of these contracts",
        ),
        (
            465,
            Confidence::Low,
            "the label of the wallet they pay is not sure enough",
        ),
    ] {
        let (l, r) = end(&into_contract(), &labels(paying, [exchange(sure)])).await;
        assert_eq!(l.title, "Sent to a contract (not identified)");
        assert_eq!(l.category, Some(EntityCategory::UnknownService));
        let (heuristic, _, evidence) = inference(&l);
        assert_eq!(heuristic, "account.contract");
        let said = evidence.iter().find(|e| e.contains("possibly")).unwrap();
        assert!(
            said.starts_with("possibly a deposit address of Bitso (exchange): not named, since")
                && said.contains(why),
            "{said}"
        );
        assert!(r.labels_seen.is_empty(), "{:?}", r.labels_seen);
    }
    // A trace told to stop at High names only: enough were seen paying, but a name from the code
    // is never High.
    let p = into_contract();
    let seed = AccountSeed {
        tx_hash: hash(1),
        to: eth(2),
        token: Some(eth(500)),
        more: Vec::new(),
    };
    let config = AccountTraceConfig {
        min_amount: Some(1),
        stop_confidence: Confidence::High,
        ..Default::default()
    };
    let l = labels(8_000, [exchange(Confidence::High)]);
    let r = trace_account(&p, &l, seed, config, &mut |_| {})
        .await
        .unwrap();
    let (_, _, evidence) = inference(&r.leads[0]);
    let said = evidence.iter().find(|e| e.contains("possibly")).unwrap();
    assert!(said.contains("never more than medium"), "{said}");
    // A trace told to stop at Low names takes it, at Low.
    let p = into_contract();
    let seed = AccountSeed {
        tx_hash: hash(1),
        to: eth(2),
        token: Some(eth(500)),
        more: Vec::new(),
    };
    let config = AccountTraceConfig {
        min_amount: Some(1),
        stop_confidence: Confidence::Low,
        ..Default::default()
    };
    let l = labels(465, [exchange(Confidence::Low)]);
    let r = trace_account(&p, &l, seed, config, &mut |_| {})
        .await
        .unwrap();
    assert_eq!(r.leads[0].title, "Likely Bitso (exchange): deposit address");
    assert_eq!(r.leads[0].confidence, Confidence::Low);
}

#[tokio::test]
async fn without_a_label_a_busy_wallet_makes_it_a_service_and_a_quiet_one_nothing() {
    let busy = into_contract().with_activity(&eth(50), 50_000, 80_000);
    let (l, _) = end(&busy, &labels(465, [])).await;
    assert_eq!(l.title, "Likely service: deposit address");
    assert_eq!(l.category, Some(EntityCategory::UnknownService));
    let (heuristic, confidence, evidence) = inference(&l);
    assert_eq!((heuristic, confidence), (HEURISTIC, Confidence::Medium));
    assert!(evidence.iter().any(|e| e.ends_with("is a busy wallet")));

    let (l, _) = end(&into_contract(), &labels(465, [])).await;
    assert_eq!(l.title, "Sent to a contract (not identified)");
    let (_, _, evidence) = inference(&l);
    assert!(evidence.iter().any(|e| e.starts_with("465 of them")));
    assert!(!evidence.iter().any(|e| e.contains("possibly")));

    // Few seen paying: the wallet's facts are not even read.
    let p = into_contract().with_activity(&eth(50), 50_000, 80_000);
    let (l, _) = end(&p, &labels(DEPOSIT_CODE_MIN_PAYING, [])).await;
    assert_eq!(l.title, "Sent to a contract (not identified)");
}

/// Contracts that always pay a pool or a mixer are no customers' deposit addresses; a wallet a
/// label ties to a thief or a person names no service.
#[tokio::test]
async fn only_a_service_that_takes_deposits_names_a_contract() {
    for category in [
        EntityCategory::Dex,
        EntityCategory::Defi,
        EntityCategory::Mixer,
        EntityCategory::Hack,
        EntityCategory::Individual,
    ] {
        let l = labels(465, [label(50, "Name", category, Confidence::High)]);
        let (l, _) = end(&into_contract(), &l).await;
        assert_eq!(
            l.title, "Sent to a contract (not identified)",
            "{category:?}"
        );
        assert!(!inference(&l).2.iter().any(|e| e.contains("possibly")));
    }
    let bridge = label(50, "Chainflip", EntityCategory::Bridge, Confidence::High);
    let (l, _) = end(&into_contract(), &labels(562, [bridge])).await;
    assert_eq!(l.title, "Likely Chainflip (bridge): deposit address");
    assert_eq!(l.category, Some(EntityCategory::Bridge));
}

#[tokio::test]
async fn the_contracts_own_label_and_a_contract_wallet_come_first() {
    let own = label(7, "Kraken", EntityCategory::Exchange, Confidence::High);
    let l = labels(465, [exchange(Confidence::High), own]);
    let (l, _) = end(&into_contract(), &l).await;
    assert_eq!(l.title, "Kraken (exchange)");
    assert!(matches!(l.claim, Claim::Attribution { .. }));

    // A Safe holds its owners' funds and is followed, whatever a list says of its code.
    let safe = SAFE_PROXY_CODE_HASHES[0];
    let p =
        MemoryAccount::new([pays(1, 1, 2), pays(2, 2, 7), pays(3, 7, 9)]).with_code(&eth(7), safe);
    let l = MemoryLabels::new([exchange(Confidence::High)]).with_code(
        Chain::Ethereum,
        safe,
        family(465),
    );
    let r = trace(&p, &l, 1, 2, Direction::Forward).await;
    assert_eq!(r.leads[0].address, Some(eth(9)), "{r:#?}");
}

/// The start address itself, and a trace back to where the money came from.
#[tokio::test]
async fn the_start_and_a_trace_back_are_named_too() {
    let l = labels(465, [exchange(Confidence::High)]);
    let r = trace(&into_contract(), &l, 2, 7, Direction::Forward).await;
    assert_eq!(r.leads.len(), 1);
    assert_eq!(r.leads[0].title, "Likely Bitso (exchange): deposit address");

    let p =
        MemoryAccount::new([pays(1, 1, 7), pays(2, 7, 2), pays(3, 2, 3)]).with_code(&eth(7), CODE);
    let r = trace(&p, &l, 3, 3, Direction::Backward).await;
    assert_eq!(r.leads.len(), 1, "{r:#?}");
    assert_eq!(r.leads[0].address, Some(eth(7)));
    assert_eq!(r.leads[0].title, "Likely Bitso (exchange): deposit address");
}

/// A recording keeps what the trace was told of a code, so its replay needs no list; one made
/// before a trace asked replays as it ran.
#[tokio::test]
async fn a_recording_keeps_the_answer() {
    let p = into_contract();
    let l = labels(465, [exchange(Confidence::High)]);
    let recorder = AccountRecorder::new(&p);
    let live = trace(&recorder, &recorder.labels(&l), 1, 2, Direction::Forward).await;
    let mut recording = recorder.into_recording();
    assert_eq!(
        recording.codes.as_ref().unwrap().get(CODE),
        Some(&Some(family(465)))
    );
    let text = serde_json::to_string(&recording).unwrap();
    let replay = AccountReplay::new(serde_json::from_str(&text).unwrap());
    let again = trace(&replay, &replay.labels(&NoLabels), 1, 2, Direction::Forward).await;
    assert_eq!(replay.misses(), Vec::<String>::new());
    assert_eq!(
        serde_json::to_value(&again).unwrap(),
        serde_json::to_value(&live).unwrap()
    );

    recording.codes = None;
    let old = AccountReplay::new(recording);
    let r = trace(&old, &old.labels(&l), 1, 2, Direction::Forward).await;
    assert_eq!(r.leads[0].title, "Sent to a contract (not identified)");
}
