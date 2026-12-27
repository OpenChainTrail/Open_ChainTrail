//! A wallet that pays many people, one small batch after another (TRACING.md §3.4b, ADR-0156):
//! where a trace stops at one, whom it names, and what it leaves as before.

use ct_core::{Address, Claim, Confidence, EntityCategory, Label, OutputSpend, ScriptType, UtxoTx};
use ct_providers::ahead::ReadAhead;
use ct_providers::{BitcoinProvider, ProviderError};
use ct_trace::testing::{MemoryBitcoin, Recorder, Replay, addr, tx, txid, with_funding};
use ct_trace::{
    LabelLookup, Lead, LeadKind, Seed, StopReason, TraceConfig, TraceReport, trace_bitcoin,
};

const DEPOSIT: u64 = 500_000_000;

/// The person's coin at address 2, paid to address 3 (the deposit), and the wallet's payments
/// from there: `sizes` people in each, the change of one spent by the next.
fn wallet(sizes: &[u8]) -> Vec<UtxoTx> {
    let mut txs = vec![
        tx(
            &txid(1),
            100,
            &[(&txid(90), 0, &addr(1), DEPOSIT + 2_000)],
            &[(&addr(2), DEPOSIT + 1_000)],
        ),
        tx(
            &txid(2),
            110,
            &[(&txid(1), 0, &addr(2), DEPOSIT + 1_000)],
            &[(&addr(3), DEPOSIT)],
        ),
    ];
    let (mut from, mut left, mut who) = ((txid(2), 0), DEPOSIT, 40);
    for (k, size) in (0..).zip(sizes) {
        let paid: Vec<(Address, u64)> = (0..*size)
            .map(|i| (addr(who + i), 100_000 + 700 * u64::from(who + i)))
            .collect();
        who += size;
        let next = left - 3_000 - paid.iter().map(|p| p.1).sum::<u64>();
        let mut outs: Vec<(&Address, u64)> = paid.iter().map(|(a, v)| (a, *v)).collect();
        let (own, change) = (addr(3 + k), addr(4 + k));
        outs.push((&change, next));
        let id = txid(10 + u32::from(k));
        let mut t = tx(
            &id,
            120 + u64::from(k),
            &[(&from.0, from.1, &own, left)],
            &outs,
        );
        for o in t.outputs.iter_mut().take(usize::from(*size)).step_by(3) {
            o.script_type = ScriptType::P2wpkh;
        }
        txs.push(t);
        (from, left) = ((id, u32::from(*size)), next);
    }
    txs
}

struct Labels(Vec<(Address, &'static str, EntityCategory, Confidence)>);

impl LabelLookup for Labels {
    fn lookup(&self, address: &Address) -> Option<Label> {
        let (_, entity, category, confidence) = self.0.iter().find(|l| l.0 == *address)?;
        Some(Label {
            address: address.clone(),
            entity: (*entity).into(),
            category: *category,
            claim: Claim::Attribution {
                source: "test pack".into(),
                url: None,
                as_of: Some("2026-12-27".into()),
                confidence: *confidence,
            },
            note: None,
        })
    }
}

const NOBODY: Labels = Labels(Vec::new());

fn on() -> TraceConfig {
    TraceConfig {
        batch_runs: true,
        ..TraceConfig::default()
    }
}

fn start() -> Seed {
    Seed::Output {
        txid: txid(1),
        vout: 0,
    }
}

/// The trace, the same from its recording alone and with answers read ahead.
async fn trace(p: &dyn BitcoinProvider, labels: &Labels, config: TraceConfig) -> TraceReport {
    let rec = Recorder::new(p);
    let r = trace_bitcoin(&rec, labels, start(), config.clone(), &mut |_| {})
        .await
        .unwrap();
    let again = Replay::new(rec.into_recording());
    let ahead = ReadAhead::new(p);
    let sources: [&dyn BitcoinProvider; 2] = [&again, &ahead];
    for source in sources {
        let same = trace_bitcoin(source, labels, start(), config.clone(), &mut |_| {})
            .await
            .unwrap();
        let of = |r: &TraceReport| serde_json::to_value(r).unwrap();
        assert_eq!(of(&same).get("leads"), of(&r).get("leads"));
    }
    let sum: u64 = r.leads.iter().map(|l| l.amount).sum();
    assert_eq!(sum + r.stats.fees + r.stats.below_threshold, r.seed_amount);
    r
}

fn found(r: &TraceReport) -> Option<&Lead> {
    r.leads.iter().find(|l| {
        matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic.ends_with(".batch_run"))
    })
}

async fn stops(txs: Vec<UtxoTx>) -> bool {
    let p = MemoryBitcoin::new(with_funding(txs));
    found(&trace(&p, &NOBODY, on()).await).is_some()
}

#[tokio::test]
async fn a_deposit_spent_on_many_people_in_batches_ends_there_without_a_name() {
    let p = MemoryBitcoin::new(with_funding(wallet(&[20, 20, 12])));
    let r = trace(&p, &NOBODY, on()).await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(
        lead.title,
        "Likely a wallet that pays many people in batches"
    );
    assert_eq!(lead.address, Some(addr(3)));
    assert_eq!(lead.amount, DEPOSIT);
    assert_eq!(lead.confidence, Confidence::Medium);
    assert_eq!(lead.category, Some(EntityCategory::UnknownService));
    // Never a service or an exchange, as a fact or otherwise.
    let said = serde_json::to_string(&lead.claim).unwrap();
    assert!(
        !said.contains("exchange") && !said.contains("a service"),
        "{said}"
    );
    assert!(
        said.contains("pay 52 different addresses, at most 20 in one"),
        "{said}"
    );

    // Off, as in every trace recorded before the rule: the coins are followed to the people paid.
    let r = trace(&p, &NOBODY, TraceConfig::default()).await;
    assert!(found(&r).is_none());
    assert!(r.leads.iter().any(|l| l.address == Some(addr(6))));
    assert!(!serde_json::to_string(&r).unwrap().contains("batch_runs"));
    // As where the person wants a stop only at High.
    let config = TraceConfig {
        stop_confidence: Confidence::High,
        ..on()
    };
    assert!(found(&trace(&p, &NOBODY, config).await).is_none());
}

#[tokio::test]
async fn too_few_people_or_another_wallets_payment_is_no_such_wallet() {
    assert!(stops(wallet(&[20, 20, 10])).await);
    assert!(!stops(wallet(&[20, 20, 9])).await);
    // A payment to four addresses, change included, breaks the run.
    assert!(stops(wallet(&[24, 4, 24])).await);
    assert!(!stops(wallet(&[24, 3, 24])).await);
    let changed = |change: fn(&mut UtxoTx)| {
        let mut txs = wallet(&[20, 20, 12]);
        change(&mut txs[3]);
        stops(txs)
    };
    assert!(changed(|_| ()).await);
    assert!(!changed(|t| t.version = 1).await);
    assert!(!changed(|t| t.locktime = 100).await);
    assert!(!changed(|t| t.inputs[0].sequence = 0).await);
    assert!(changed(|t| t.block.as_mut().unwrap().time += 23 * 3_600).await);
    assert!(!changed(|t| t.block.as_mut().unwrap().time += 24 * 3_600).await);
    assert!(!changed(|t| t.outputs.last_mut().unwrap().script_type = ScriptType::P2tr).await);
}

#[tokio::test]
async fn nine_payments_are_read_at_most() {
    assert!(stops(wallet(&[5, 5, 5, 5, 5, 5, 5, 5, 10])).await);
    // Forty-five in any nine of them; the tenth would make fifty.
    assert!(!stops(wallet(&[5; 11])).await);
}

/// One person dividing their own money pays round shares, or addresses of their own wallet's type.
#[tokio::test]
async fn what_one_holder_may_have_made_is_followed() {
    let mut equal = wallet(&[20, 20, 12]);
    for t in &mut equal[2..] {
        let n = t.outputs.len() - 1;
        let mut more = 0;
        for o in t.outputs.iter_mut().take(n).step_by(2) {
            more += o.value - 90_000;
            o.value = 90_000;
        }
        t.fee += more;
    }
    assert!(!stops(equal).await);
    let mut one_type = wallet(&[20, 20, 12]);
    for o in one_type[2..].iter_mut().flat_map(|t| &mut t.outputs) {
        o.script_type = ScriptType::P2pkh;
    }
    assert!(!stops(one_type).await);
}

#[tokio::test]
async fn a_label_on_a_later_coin_names_the_wallet() {
    use EntityCategory::{Exchange, Mixer, PaymentProcessor, Scam};
    let p = MemoryBitcoin::new(with_funding(wallet(&[20, 20, 12])));
    let with = |l: Vec<(u8, &'static str, EntityCategory, Confidence)>| {
        Labels(
            l.into_iter()
                .map(|(n, e, c, s)| (addr(n), e, c, s))
                .collect(),
        )
    };
    let one = with(vec![(5, "Example Exchange", Exchange, Confidence::High)]);
    let r = trace(&p, &one, on()).await;
    assert_eq!(r.leads.len(), 1);
    assert_eq!(
        r.leads[0].title,
        "Likely Example Exchange (exchange): wallet that pays many people in batches"
    );
    assert_eq!(r.leads[0].category, Some(Exchange));
    assert_eq!(r.leads[0].confidence, Confidence::Medium);

    // Two names, or one that can stand on other people's addresses, name nobody.
    for labels in [
        with(vec![
            (4, "Example Exchange", Exchange, Confidence::High),
            (5, "Other Pay", PaymentProcessor, Confidence::High),
        ]),
        with(vec![(5, "Some mixer", Mixer, Confidence::High)]),
        with(vec![(5, "Example Exchange", Exchange, Confidence::Low)]),
    ] {
        let r = trace(&p, &labels, on()).await;
        assert_eq!(
            found(&r).map(|l| l.title.as_str()),
            Some("Likely a wallet that pays many people in batches")
        );
    }
    // A name past the payment that reaches fifty people is read too, up to nine payments in all.
    let longer = MemoryBitcoin::new(with_funding(wallet(&[20, 20, 12, 6, 6])));
    for (at, title) in [
        (
            7,
            "Likely Example Exchange (exchange): wallet that pays many people in batches",
        ),
        (8, "Likely a wallet that pays many people in batches"),
    ] {
        let later = with(vec![(at, "Example Exchange", Exchange, Confidence::High)]);
        let r = trace(&longer, &later, on()).await;
        assert_eq!(found(&r).map(|l| l.title.as_str()), Some(title), "{at}");
        let said = serde_json::to_string(&found(&r).unwrap().claim).unwrap();
        assert_eq!(said.contains("a later one of the same wallet"), at == 7);
        assert!(said.contains("pay 52 different addresses"), "{said}");
    }
    // A perpetrator's own payments are followed.
    let own = with(vec![(5, "A scam", Scam, Confidence::High)]);
    assert!(found(&trace(&p, &own, on()).await).is_none());
}

/// The payment that ends the run gathers its change with a coin of a labelled address.
#[tokio::test]
async fn the_payment_that_ends_the_run_can_name_the_wallet() {
    let gathered = |change: fn(&mut Vec<UtxoTx>)| {
        let mut txs = wallet(&[20, 20, 12]);
        let last = txs.last().unwrap();
        let on = last.outputs.last().unwrap();
        let (id, vout, own, left) = (
            last.txid.clone(),
            on.index,
            on.address.clone().unwrap(),
            on.value,
        );
        txs.push(tx(
            &txid(30),
            130,
            &[
                (&id, vout, &own, left),
                (&txid(91), 0, &addr(200), 9_000_000),
            ],
            &[(&addr(201), left), (&addr(202), 8_990_000)],
        ));
        change(&mut txs);
        MemoryBitcoin::new(with_funding(txs))
    };
    let known = Labels(vec![(
        addr(200),
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let title = |r: &TraceReport| found(r).unwrap().title.clone();
    let r = trace(&gathered(|_| ()), &known, on()).await;
    assert_eq!(
        title(&r),
        "Likely Example Exchange (exchange): wallet that pays many people in batches"
    );
    let said = serde_json::to_string(&found(&r).unwrap().claim).unwrap();
    assert!(
        said.contains(&format!("payment {}, which spends the largest", txid(30))),
        "{said}"
    );
    for change in [
        (|t| t.last_mut().unwrap().version = 1) as fn(&mut Vec<UtxoTx>),
        |t| t.last_mut().unwrap().block.as_mut().unwrap().time += 3 * 24 * 3_600,
        |t| t.last_mut().unwrap().inputs[1].signed_alone = Some(true),
        // One output alone: the change may be swept with other customers' deposits.
        |t| {
            let t = t.last_mut().unwrap();
            t.fee += t.outputs.pop().unwrap().value;
        },
    ] {
        let r = trace(&gathered(change), &known, on()).await;
        assert_eq!(
            title(&r),
            "Likely a wallet that pays many people in batches"
        );
    }
}

#[tokio::test]
async fn the_starts_own_payments_are_followed() {
    // Address 3 is the start: its own batches say nothing about whose money it is.
    let p = MemoryBitcoin::new(with_funding(wallet(&[20, 30])));
    let seed = Seed::Output {
        txid: txid(2),
        vout: 0,
    };
    let r = trace_bitcoin(&p, &NOBODY, seed, on(), &mut |_| {})
        .await
        .unwrap();
    assert!(found(&r).is_none());
}

/// Fails on one payment's own page.
struct Unread(MemoryBitcoin, String);

#[async_trait::async_trait]
impl BitcoinProvider for Unread {
    fn name(&self) -> &str {
        self.0.name()
    }
    async fn tx(&self, id: &str) -> Result<UtxoTx, ProviderError> {
        if id == self.1 {
            return Err(ProviderError::NotFound(format!("transaction {id}")));
        }
        self.0.tx(id).await
    }
    async fn outspends(&self, id: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        self.0.outspends(id).await
    }
    async fn address_start(
        &self,
        a: &Address,
    ) -> Result<ct_providers::bitcoin::AddressStart, ProviderError> {
        self.0.address_start(a).await
    }
    async fn address_txs(
        &self,
        a: &Address,
        after: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        self.0.address_txs(a, after).await
    }
    async fn address_summary(&self, a: &Address) -> Result<ct_core::AddressSummary, ProviderError> {
        self.0.address_summary(a).await
    }
    async fn tip_height(&self) -> Result<u64, ProviderError> {
        self.0.tip_height().await
    }
}

/// Not reading a payment is said, never taken for an answer; running out of the allowance leaves
/// the trace as it is without the rule.
#[tokio::test]
async fn a_payment_that_cannot_be_read_is_said() {
    let p = Unread(
        MemoryBitcoin::new(with_funding(wallet(&[20, 20, 12]))),
        txid(12),
    );
    let r = trace_bitcoin(&p, &NOBODY, start(), on(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let LeadKind::Unexplored {
        stop: StopReason::Error(why),
    } = &r.leads[0].kind
    else {
        panic!("{:#?}", r.leads[0])
    };
    assert!(
        why.starts_with("could not read the next payments of the wallet that spent this: "),
        "{why}"
    );
    let small = TraceConfig { max_txs: 4, ..on() };
    let p = MemoryBitcoin::new(with_funding(wallet(&[5; 9])));
    assert!(found(&trace(&p, &NOBODY, small).await).is_none());
}
