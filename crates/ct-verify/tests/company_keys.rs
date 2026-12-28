//! A shared-signature Bitcoin address named by its company's key (TRACING.md §3.6, ADR-0132)
//! on real payments: with the built-in labels, and through a whole trace.

use ct_core::{Address, Chain, Claim, Confidence, EntityCategory, Label, LabelLookup, UtxoTx};
use ct_labels::LabelIndex;
use ct_trace::btc::key_label;
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid, with_funding};
use ct_trace::{Direction, MemoryLabels, Seed, TraceConfig, TraceReport, trace_bitcoin};

/// The address whose label is Roobet's name in the list of keys.
const ROOBET: &str = "bc1qt9nvg8mwuqmjlruc8z9m4kns2hd3gk2ylsdryp";

fn saved(name: &str) -> UtxoTx {
    let path = format!(
        "{}/../ct-providers/tests/fixtures/esplora/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    ct_providers::esplora::parse_tx_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn label(address: &Address, entity: &str, confidence: Confidence) -> Label {
    Label {
        address: address.clone(),
        entity: entity.into(),
        category: EntityCategory::Gambling,
        claim: Claim::Attribution {
            source: "a list".into(),
            url: None,
            as_of: None,
            confidence,
        },
        note: None,
    }
}

/// The names the keys of `t` give its inputs' addresses.
fn names(labels: &dyn LabelLookup, t: &UtxoTx) -> Vec<Option<Label>> {
    t.inputs
        .iter()
        .map(|i| key_label(labels, i.address.as_ref()?, &i.shown_keys()?, &t.txid))
        .collect()
}

#[test]
fn real_payments_are_named_by_the_companys_key() {
    let mut labels = LabelIndex::with_builtin().unwrap();
    for (name, company) in [
        ("tx_shared_bitmex_36ab6548.json", "BitMEX"),
        ("tx_shared_bitmex_2d07777e.json", "BitMEX"),
        ("tx_shared_bitx_4cc9fd26.json", "Bit-x"),
    ] {
        for l in names(&labels, &saved(name)) {
            let l = l.unwrap_or_else(|| panic!("{name}"));
            assert_eq!(l.entity, company);
            assert_eq!(l.claim.confidence(), Confidence::Medium, "never surer");
            assert!(matches!(&l.claim, Claim::Inference { heuristic, .. }
                if heuristic == "label.company_key"));
        }
    }
    // The list names nobody: without a label on the address it points at, no name.
    let (roobet, bitflyer) = (
        saved("tx_shared_roobet_d1d27402.json"),
        saved("tx_shared_bitflyer_033bbbe2.json"),
    );
    let wallet = |x: &str| labels.by_key(x).unwrap().named_by;
    let roobets = wallet("a3af0f49a21d29106ebeef9b3c3d69fc375c856a7153d97156a5b7a161ca6c25");
    let bitflyers = wallet("c96d495bfdd5ba4145e3e046fee45e84a8a48ad05bd8dbb395c011a32cf9f880");
    assert_eq!(roobets.as_str(), ROOBET);
    for (t, at) in [(&roobet, &roobets), (&bitflyer, &bitflyers)] {
        if labels.lookup(at).is_none() {
            assert!(names(&labels, t).iter().all(Option::is_none));
        }
    }
    let mine = |a: &Address, entity: &str| {
        format!(
            "[pack]\nid = \"mine-{}\"\ntitle = \"t\"\nsource = \"https://example.org\"\nlicence = \"CC0\"\ncategory = \"gambling\"\nconfidence = \"high\"\n[[group]]\nentity = \"{entity}\"\nbitcoin = [\"{a}\"]\n",
            entity.to_lowercase()
        )
    };
    for (a, entity) in [(&roobets, "Roobet"), (&bitflyers, "bitFlyer")] {
        let pack = ct_labels::PackFile::parse(&mine(a, entity), "t.toml").unwrap();
        labels.add_pack(pack, "t.toml").unwrap();
    }
    let all = names(&labels, &roobet);
    assert_eq!(all.len(), 31);
    assert!(
        all.iter()
            .flatten()
            .all(|l| l.entity == "Roobet" && l.claim.confidence() == Confidence::Medium)
    );
    assert_eq!(all.iter().flatten().count(), 31);
    // Two of bitFlyer's three keys can sign without the one all its addresses have.
    let all = names(&labels, &bitflyer);
    assert_eq!(all.iter().flatten().count(), 28);
    assert!(
        all.iter()
            .flatten()
            .all(|l| l.claim.confidence() == Confidence::Low)
    );
}

#[test]
fn keys_that_are_not_the_addresss_name_nothing() {
    let labels = LabelIndex::with_builtin().unwrap();
    let t = saved("tx_shared_bitmex_36ab6548.json");
    let i = &t.inputs[0];
    let shown = i.shown_keys().unwrap();
    assert!(key_label(&labels, i.address.as_ref().unwrap(), &shown, &t.txid).is_some());
    // The same script said of another address, as a damaged answer could.
    assert!(key_label(&labels, &addr(7), &shown, &t.txid).is_none());
    // Another key in the customer's place makes another address.
    let mut other = shown.clone();
    other.keys[3] = other.keys[0].clone();
    assert!(key_label(&labels, i.address.as_ref().unwrap(), &other, &t.txid).is_none());
}

/// A payment that reaches one of Roobet's customers' addresses, which Roobet then empties with
/// thirty others in one real transaction.
fn to_roobet() -> (MemoryBitcoin, Address, u64) {
    let sweep = saved("tx_shared_roobet_d1d27402.json");
    let first = sweep.inputs[0].clone();
    let (customer, value) = (first.address.clone().unwrap(), first.value);
    let mut outputs = vec![(addr(9), 1_000); first.prev_vout as usize];
    outputs.push((customer.clone(), value));
    let total: u64 = outputs.iter().map(|o| o.1).sum();
    let height = sweep.block.as_ref().unwrap().height;
    let theft = tx(
        &txid(1),
        height - 20,
        &[(&txid(50), 0, &addr(1), total + 900)],
        &[(&addr(2), total + 500)],
    );
    let refs: Vec<(&Address, u64)> = outputs.iter().map(|(a, v)| (a, *v)).collect();
    let mut paid = tx(
        first.prev_txid.as_ref().unwrap(),
        height - 5,
        &[(&txid(1), 0, &addr(2), total + 500)],
        &refs,
    );
    paid.block.as_mut().unwrap().time = sweep.block.as_ref().unwrap().time - 3_000;
    (
        MemoryBitcoin::new(with_funding([theft, paid, sweep])),
        customer,
        value,
    )
}

async fn trace(
    p: &MemoryBitcoin,
    labels: &dyn LabelLookup,
    txid: String,
    vout: u32,
) -> TraceReport {
    let config = TraceConfig {
        direction: Direction::Forward,
        ..TraceConfig::default()
    };
    trace_bitcoin(p, labels, Seed::Output { txid, vout }, config, &mut |_| {})
        .await
        .unwrap()
}

#[tokio::test]
async fn a_trace_ends_at_the_company_whose_key_signed() {
    let (p, customer, value) = to_roobet();
    let index = LabelIndex::with_builtin().unwrap();
    let family = index
        .by_key("a3af0f49a21d29106ebeef9b3c3d69fc375c856a7153d97156a5b7a161ca6c25")
        .unwrap();
    let wallet = Address::parse(Chain::Bitcoin, ROOBET).unwrap();
    let end = |r: &TraceReport| {
        let l = r.leads.iter().find(|l| l.title.contains("Roobet"));
        l.unwrap_or_else(|| panic!("{:#?}", r.leads)).clone()
    };
    // Before: the money goes on into the wallet, mixed with that of thirty others.
    let known = [label(&wallet, "Roobet", Confidence::High)];
    let l = end(&trace(&p, &MemoryLabels::new(known.clone()), txid(1), 0).await);
    assert_eq!(
        (l.title.as_str(), l.address),
        ("Roobet (gambling)", Some(wallet))
    );
    assert!(l.mixed_in.is_some() && l.hops == 2);
    // After: it ends at the customer's address, all of it, before anything is mixed.
    let labels = MemoryLabels::new(known).with_keys(family.clone());
    let r = trace(&p, &labels, txid(1), 0).await;
    let l = end(&r);
    assert_eq!(l.title, "Likely Roobet (gambling)");
    assert_eq!((l.amount, l.certain, l.hops), (value, value, 1));
    assert_eq!((l.address, l.mixed_in), (Some(customer.clone()), None));
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = l.claim
    else {
        panic!("a name worked out is no source's");
    };
    assert_eq!(
        (heuristic.as_str(), confidence),
        ("label.company_key", Confidence::Medium)
    );
    assert!(
        evidence[0].contains("one of its keys is the same in all of 26,741 addresses"),
        "{}",
        evidence[0]
    );
    assert!(
        evidence[2].contains(ROOBET) && evidence[2].contains("a list"),
        "{}",
        evidence[2]
    );
    let total: u64 = r.leads.iter().map(|l| l.amount).sum();
    assert_eq!(
        total + r.stats.fees + r.stats.below_threshold,
        r.seed_amount
    );

    // A trace that starts at the customer's address does not stop there by its own name: it ends
    // there because the addresses swept with it are the company's (ADR-0162), and names one of
    // those. The report also says whose address it is.
    let sweep = saved("tx_shared_roobet_d1d27402.json");
    let i = &sweep.inputs[0];
    let r = trace(&p, &labels, i.prev_txid.clone().unwrap(), i.prev_vout).await;
    let seen = r.labels_seen.iter().find(|l| l.address == customer);
    assert_eq!(seen.map(|l| l.entity.as_str()), Some("Roobet"));
    let l = end(&r);
    assert_eq!(
        l.title,
        "Likely Roobet (gambling): spent from the same wallet"
    );
    assert_eq!((l.address, l.hops), (Some(customer.clone()), 1));
    assert_eq!((l.amount, l.certain, l.mixed_in), (value, value, None));
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = l.claim
    else {
        panic!("a name worked out is no source's");
    };
    assert_eq!(
        (heuristic.as_str(), confidence),
        ("label.same_wallet", Confidence::Medium)
    );
    assert!(
        !evidence[0].starts_with(&customer.to_string()),
        "{}",
        evidence[0]
    );
    assert!(evidence[0].contains("was spent together with the traced funds"));
}

/// Every company of the list has its wallet's label built in, so each of its rows names it.
#[test]
fn every_listed_key_names_its_company() {
    let labels = LabelIndex::with_builtin().unwrap();
    for (key, company) in [
        (
            "a3af0f49a21d29106ebeef9b3c3d69fc375c856a7153d97156a5b7a161ca6c25",
            "Roobet",
        ),
        (
            "c96d495bfdd5ba4145e3e046fee45e84a8a48ad05bd8dbb395c011a32cf9f880",
            "bitFlyer",
        ),
        (
            "e3685c39f554f7cc9e5630f2b26197ea5754581b844912bc2cd66fd341126f44",
            "SuperSlots",
        ),
    ] {
        let wallet = labels.by_key(key).unwrap().named_by;
        let l = labels
            .lookup(&wallet)
            .unwrap_or_else(|| panic!("{company}"));
        assert!(
            l.entity.to_lowercase().starts_with(&company.to_lowercase()),
            "{}",
            l.entity
        );
        assert!(l.category.is_endpoint());
    }
    let roobet = names(&labels, &saved("tx_shared_roobet_d1d27402.json"));
    assert!(roobet.iter().all(Option::is_some));
    let bitflyer = names(&labels, &saved("tx_shared_bitflyer_033bbbe2.json"));
    assert!(
        bitflyer
            .iter()
            .flatten()
            .all(|l| l.claim.confidence() == Confidence::Low)
    );
    assert_eq!(bitflyer.iter().flatten().count(), 28);
}
