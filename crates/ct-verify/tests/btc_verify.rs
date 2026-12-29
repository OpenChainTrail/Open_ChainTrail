//! The verifier on a real recorded trace (the Colonial Pipeline golden case) against real
//! responses saved from mempool.space and blockstream.info: it proves the untouched record,
//! and catches every kind of wrong fact planted in it, and sources that misbehave.
//!
//! Record missing responses once (live, one test at a time so the file is written in turn):
//! `CT_RECORD_FIXTURES=1 cargo test -p ct-verify --test btc_verify -- --test-threads=1`

use std::path::PathBuf;
use std::sync::Arc;

use ct_core::{Address, AddressSummary, Chain};
use ct_providers::Transport;
use ct_trace::testing::Recording;
use ct_verify::btc::{EsploraProofs, ProofSource, verify_recording};
use ct_verify::{Severity, Verification};

mod common;
use common::{Altered, Fixtures};

fn colonial() -> Recording {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ct-trace/tests/golden/colonial-pipeline-2021.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

const SEED: &str = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const SEIZURE: &str = "8fe2131dd4b4be77034c3af4928415c2daffed950572d270d5e9dd1aa6b71088";
const HOP_1: &str = "0677781a5079eae8e5cbd5e6d9dcc5c02da45351a3638b85c88e5e3ecdc105a7";

fn sources(t: Arc<dyn Transport>, u: Arc<dyn Transport>) -> (EsploraProofs, EsploraProofs) {
    (
        EsploraProofs::new("mempool.space", "https://mempool.space/api", t),
        EsploraProofs::new("blockstream.info", "https://blockstream.info/api", u),
    )
}

async fn verify_with(
    rec: &Recording,
    tip: Option<u64>,
    a: &EsploraProofs,
    b: &EsploraProofs,
) -> Verification {
    let s: [&dyn ProofSource; 2] = [a, b];
    verify_recording(rec, tip, &s, 0, &mut |_| {}).await
}

async fn verify(rec: &Recording, tip: Option<u64>) -> Verification {
    let f = Fixtures::open("colonial");
    let (a, b) = sources(f.clone(), f);
    verify_with(rec, tip, &a, &b).await
}

fn mismatch_on<'a>(v: &'a Verification, subject: &str) -> Vec<&'a str> {
    v.findings
        .iter()
        .filter(|f| f.severity == Severity::Mismatch && f.subject.starts_with(subject))
        .map(|f| f.detail.as_str())
        .collect()
}

#[tokio::test]
async fn the_recorded_trace_is_proved() {
    let v = verify(&colonial(), None).await;
    assert!(v.passed(), "{:#?}", v.findings);
    assert_eq!(v.transactions.checked, 6);
    assert_eq!(v.transactions.proved, 6);
    assert_eq!(v.spends.checked, 9);
    assert_eq!(v.spends.mismatched, 0);
    assert!(v.spends.proved >= 5, "{:?}", v.spends);
}

#[tokio::test]
async fn changed_amounts_addresses_and_fees_are_caught() {
    let mut rec = colonial();
    let t = rec.txs.get_mut(HOP_1).unwrap();
    t.outputs[0].value += 1;
    t.inputs[1].value -= 1;
    t.fee += 7;
    let elsewhere = rec.txs[SEED].outputs[1].address.clone();
    let t = rec.txs.get_mut(HOP_1).unwrap();
    t.outputs[1].address = elsewhere;
    let v = verify(&rec, None).await;
    assert!(!v.passed());
    let wrong = mismatch_on(&v, HOP_1).join(" | ");
    assert!(wrong.contains("output 0:"), "{wrong}");
    assert!(wrong.contains("input 1:"), "{wrong}");
    assert!(wrong.contains("fee"), "{wrong}");
    assert!(wrong.contains("output 1: address"), "{wrong}");
    assert_eq!(v.transactions.mismatched, 1);
}

/// A fee one satoshi off is wrong in either direction: a trace that under-states a fee must
/// fail as surely as one that over-states it (`==` loosened to `>=`
/// survived every test). Only the fee is changed, so nothing else can catch it.
#[tokio::test]
async fn a_fee_one_satoshi_off_either_way_is_caught() {
    for delta in [-1i64, 1] {
        let mut rec = colonial();
        let t = rec.txs.get_mut(HOP_1).unwrap();
        let chain = t.fee;
        t.fee = t.fee.checked_add_signed(delta).unwrap();
        let v = verify(&rec, None).await;
        assert!(!v.passed(), "a fee {delta:+} sat passed");
        let wrong = mismatch_on(&v, HOP_1);
        assert_eq!(
            wrong,
            [format!(
                "fee {} sats (chain: {chain})",
                chain as i64 + delta
            )],
            "{:#?}",
            v.findings
        );
        assert_eq!(v.transactions.mismatched, 1);
    }
}

/// An output or input value one satoshi off is wrong in either direction: a trace that states
/// less than the chain holds must fail as surely as one that states more. Only the one value is
/// changed, so no other comparison can catch it.
#[tokio::test]
async fn a_value_one_satoshi_off_either_way_is_caught() {
    for delta in [-1i64, 1] {
        let mut rec = colonial();
        let t = rec.txs.get_mut(HOP_1).unwrap();
        let chain = t.outputs[0].value;
        t.outputs[0].value = chain.checked_add_signed(delta).unwrap();
        let v = verify(&rec, None).await;
        assert!(!v.passed(), "an output {delta:+} sat passed");
        let wrong = mismatch_on(&v, HOP_1).join(" | ");
        assert!(
            wrong.contains(&format!(
                "output 0: {} sats (chain: {chain})",
                chain as i64 + delta
            )),
            "{wrong}"
        );

        let mut rec = colonial();
        let t = rec.txs.get_mut(HOP_1).unwrap();
        t.inputs[1].value = t.inputs[1].value.checked_add_signed(delta).unwrap();
        let v = verify(&rec, None).await;
        assert!(!v.passed(), "an input {delta:+} sat passed");
        let wrong = mismatch_on(&v, HOP_1).join(" | ");
        assert!(wrong.contains("input 1:"), "{wrong}");
    }
}

/// Each field the verifier compares with the chain's bytes, changed alone, is reported wrong
/// on its own transaction, with what the chain says (a sweep of planted bugs found
/// each of these comparisons could be removed with no test failing).
#[tokio::test]
async fn each_compared_field_changed_alone_is_caught() {
    type Change = fn(&mut ct_core::UtxoTx);
    let cases: [(&str, &str, Change); 14] = [
        (HOP_1, "version 3 (chain: 2)", |t| t.version += 1),
        (HOP_1, "locktime 1 (chain: 0)", |t| t.locktime += 1),
        (HOP_1, "size 209 vB (chain: 208 vB)", |t| t.vsize += 1),
        (HOP_1, "1 outputs (chain: 2)", |t| {
            t.outputs.pop();
        }),
        (HOP_1, "output 0 is numbered 7", |t| t.outputs[0].index = 7),
        (HOP_1, "output 0: script type P2pkh (chain: P2wpkh)", |t| {
            t.outputs[0].script_type = ct_core::ScriptType::P2pkh
        }),
        (HOP_1, "output 0: a different script", |t| {
            t.outputs[0].script_pubkey = t.outputs[1].script_pubkey.clone()
        }),
        (HOP_1, "1 inputs (chain: 2)", |t| {
            t.inputs.pop();
        }),
        (HOP_1, "input 0: coinbase true (chain: false)", |t| {
            t.inputs[0].is_coinbase = true
        }),
        (
            HOP_1,
            "input 0: sequence 4294967294 (chain: 4294967295)",
            |t| t.inputs[0].sequence -= 1,
        ),
        (
            HOP_1,
            "input 0 spends 915fb4f0a030937f2c1d2210996e8eb32b5a41b331965c7ec78961923775bd62:1 (chain: 915fb4f0a030937f2c1d2210996e8eb32b5a41b331965c7ec78961923775bd62:0)",
            |t| t.inputs[0].prev_vout += 1,
        ),
        // The seed spends a P2PKH output: there is no witness, so no witness script.
        (SEED, "input 0: no witness script on chain", |t| {
            t.inputs[0].witness_script = Some("OP_TRUE".into())
        }),
        (SEED, "input 0: a first signature of another kind", |t| {
            t.inputs[0].signature = Some(ct_core::SignatureKind::Other)
        }),
        (
            HOP_1,
            "input 0: another answer to what its signature covers",
            |t| t.inputs[0].signed_alone = Some(true),
        ),
    ];
    for (subject, said, change) in cases {
        let mut rec = colonial();
        change(rec.txs.get_mut(subject).unwrap());
        let v = verify(&rec, None).await;
        assert!(!v.passed(), "{said}: passed");
        let wrong = mismatch_on(&v, subject).join(" | ");
        assert!(wrong.contains(said), "{said}: {wrong}");
    }
}

/// A transaction kept under another transaction's id is wrong, whatever its own data says.
#[tokio::test]
async fn a_transaction_under_another_id_is_caught() {
    let mut rec = colonial();
    let t = rec.txs.remove(HOP_1).unwrap();
    let elsewhere = "1".repeat(64);
    rec.txs.insert(elsewhere.clone(), t);
    let v = verify(&rec, None).await;
    assert!(!v.passed());
    assert_eq!(
        mismatch_on(&v, &elsewhere),
        [format!(
            "recorded under {elsewhere} but its data is for {HOP_1}"
        )]
    );
}

/// A spend that every source names is proved only by the spending transaction's own bytes:
/// sources that agree with the trace on a spender whose input spends something else are
/// contradicted by that input (here the seed's output 1, said to be spent by the first hop's
/// input 0, which spends another output).
#[tokio::test]
async fn a_spend_the_spenders_bytes_contradict_is_caught() {
    let f = Fixtures::open("colonial");
    let outspends = format!("/tx/{SEED}/outspends");
    let moved = move |url: &str, body: String| {
        if url.ends_with(&outspends) {
            body.replace(r#""vin":1"#, r#""vin":0"#)
        } else {
            body
        }
    };
    let lying: Arc<dyn Transport> = Arc::new(Altered {
        inner: f,
        change: Box::new(moved),
    });
    let mut rec = colonial();
    rec.outspends.get_mut(SEED).unwrap()[1].spending_vin = Some(0);
    let (a, b) = sources(lying.clone(), lying);
    let v = verify_with(&rec, None, &a, &b).await;
    assert!(!v.passed());
    assert_eq!(
        mismatch_on(&v, &format!("{SEED}:1")),
        [format!("{HOP_1} input 0 does not spend {SEED}:1")],
        "{:#?}",
        v.findings
    );
}

/// The same where the spender does spend this transaction, but another output of it: the first hop's
/// input 1 spends the seed's output 1, and every source says it spends output 0.
#[tokio::test]
async fn a_spend_of_another_output_of_the_same_transaction_is_caught() {
    let f = Fixtures::open("colonial");
    let outspends = format!("/tx/{SEED}/outspends");
    let moved = move |url: &str, body: String| {
        if !url.ends_with(&outspends) {
            return body;
        }
        let mut all: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
        all[0] = all[1].clone();
        serde_json::to_string(&all).unwrap()
    };
    let lying: Arc<dyn Transport> = Arc::new(Altered {
        inner: f,
        change: Box::new(moved),
    });
    let mut rec = colonial();
    let spends = rec.outspends.get_mut(SEED).unwrap();
    spends[0] = spends[1].clone();
    let (a, b) = sources(lying.clone(), lying);
    let v = verify_with(&rec, None, &a, &b).await;
    assert!(!v.passed());
    assert_eq!(
        mismatch_on(&v, &format!("{SEED}:0")),
        [format!("{HOP_1} input 1 does not spend {SEED}:0")],
        "{:#?}",
        v.findings
    );
    assert!(mismatch_on(&v, &format!("{SEED}:1")).is_empty());
}

/// Spends the trace read from the spending transactions themselves (ADR-0119) are proved from
/// those transactions' bytes, without asking a source for a list; a wrong one is caught.
#[tokio::test]
async fn a_spend_shown_by_the_spending_transaction_is_proved_from_its_bytes() {
    let mut rec = colonial();
    let mut shown = std::collections::BTreeMap::new();
    for (txid, spends) in std::mem::take(&mut rec.outspends) {
        for (vout, s) in spends.into_iter().enumerate() {
            shown.insert(format!("{txid}:{vout}"), s);
        }
    }
    let read = |s: &ct_core::OutputSpend| {
        let by = s.spending_txid.as_ref();
        by.is_some_and(|t| rec.txs.contains_key(t))
    };
    // One whose spending transaction the trace did not read: every source is asked.
    let elsewhere = shown.iter().find(|(_, s)| s.spent && !read(s));
    let elsewhere = elsewhere.map(|(k, _)| k.clone()).unwrap();
    shown.retain(|k, s| read(s) || *k == elsewhere);
    let proved = shown.len() - 1;
    assert!(proved >= 3);
    rec.shown_spends = shown;
    let v = verify(&rec, None).await;
    assert!(v.passed(), "{:#?}", v.findings);
    assert_eq!((v.spends.proved as usize, v.spends.agreed), (proved, 1));

    let seed = format!("{SEED}:1");
    for (what, change) in [
        (
            "does not spend",
            (|s| s.spending_vin = Some(0)) as fn(&mut ct_core::OutputSpend),
        ),
        ("another block", |s| s.block.as_mut().unwrap().height += 1),
        ("not the spend", |s| s.spent = false),
    ] {
        let mut wrong = rec.clone();
        change(wrong.shown_spends.get_mut(&seed).unwrap());
        let v = verify(&wrong, None).await;
        assert!(
            mismatch_on(&v, &seed)[0].contains(what),
            "{:#?}",
            v.findings
        );
    }
    let mut wrong = rec.clone();
    let s = wrong.shown_spends.get_mut(&elsewhere).unwrap();
    s.spending_vin = Some(s.spending_vin.unwrap() + 1);
    let v = verify(&wrong, None).await;
    assert!(mismatch_on(&v, &elsewhere)[0].contains("spent by"));
}

/// A check of the answer alone proves only the transactions the answer names: the block of a spend by
/// another one is then compared with the sources, not taken from the trace's own data twice.
#[tokio::test]
async fn a_check_of_the_answer_checks_the_block_of_a_spend_by_a_transaction_beside_it() {
    let mut rec = colonial();
    let spend = rec.outspends[SEED][1].clone();
    let by = spend.spending_txid.clone().unwrap();
    rec.outspends.clear();
    rec.shown_spends = [(format!("{SEED}:1"), spend)].into();
    let answer = ct_verify::AnswerFacts {
        txs: [SEED.to_string()].into(),
        ..Default::default()
    };
    let check = async |rec: &Recording| {
        let f = Fixtures::open("colonial");
        let (a, b) = sources(f.clone(), f);
        let s: [&dyn ProofSource; 2] = [&a, &b];
        let stop = std::sync::atomic::AtomicBool::new(false);
        ct_verify::btc::verify_recording_with(rec, None, &s, 0, &mut |_| {}, &stop, Some(&answer))
            .await
    };
    let v = check(&rec).await;
    assert_eq!(v.spends.proved, 1, "{:#?}", v.findings);
    // The trace's data names a wrong block, for the spend and for the transaction alike.
    let height = |b: &mut Option<ct_core::BlockRef>| b.as_mut().unwrap().height += 1;
    height(&mut rec.txs.get_mut(&by).unwrap().block);
    height(&mut rec.shown_spends.values_mut().next().unwrap().block);
    let v = check(&rec).await;
    let said = mismatch_on(&v, &format!("{SEED}:1"));
    assert!(
        said.len() == 1 && said[0].contains("spent in block"),
        "{:#?}",
        v.findings
    );
}

const COLLECTS: &str = "b0e381d02d966acbcd9224817e3db50b2bc3566e0060db36a6a17ee163152dd7";

/// A transaction the trace only compared with a payment (ADR-0123) is proved from its own bytes
/// and its block, without the 24 transactions its inputs spend; each wrong fact is caught.
#[tokio::test]
async fn a_compared_transaction_is_proved_from_its_own_bytes() {
    let mut rec = colonial();
    let whole = ct_verify::btc::work(&rec, None, 2);
    let t = rec.txs.remove(COLLECTS).unwrap();
    rec.habits
        .insert(COLLECTS.into(), ct_core::TxHabits::from(&t));
    // Two of the 24 are proved anyway: the trace read them. Its bytes prove no spend now.
    assert_eq!(whole - ct_verify::btc::work(&rec, None, 2), 24 - 3);
    let f = Fixtures::open("colonial");
    let own_bytes = Altered {
        inner: f,
        change: Box::new(|url: &str, body: String| {
            let read = |id: &str| url.ends_with(&format!("/tx/{id}/hex"));
            assert!(!read("93fa77bd"), "{url}");
            body
        }),
    };
    let own_bytes: Arc<dyn Transport> = Arc::new(own_bytes);
    let (a, b) = sources(own_bytes.clone(), own_bytes);
    let v = verify_with(&rec, None, &a, &b).await;
    assert!(v.passed(), "{:#?}", v.findings);
    assert_eq!((v.transactions.checked, v.transactions.proved), (6, 6));

    type Change = fn(&mut ct_core::TxHabits);
    let cases: [(&str, Change); 5] = [
        ("version 1 (chain: 2)", |h| h.version = 1),
        ("locktime 0 (chain: 683473)", |h| h.locktime = 0),
        ("23 inputs (chain: 24)", |h| {
            h.inputs.pop();
        }),
        ("input 3: sequence 7 (chain:", |h| h.inputs[3].0 = 7),
        ("input 0: a first signature of another kind", |h| {
            h.inputs[0].1 = Some(ct_core::SignatureKind::Other)
        }),
    ];
    for (said, change) in cases {
        let mut wrong = rec.clone();
        change(wrong.habits.get_mut(COLLECTS).unwrap());
        let v = verify(&wrong, None).await;
        let found = mismatch_on(&v, COLLECTS).join(" | ");
        assert!(found.starts_with(said), "{said}: {found}");
        assert_eq!(v.transactions.mismatched, 1);
    }
}

const GENESIS_HEADER: &str = "0100000000000000000000000000000000000000000000000000000000000000000000003ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a29ab5f49ffff001d1dac2b7c";

/// Serves the genesis block's header, whichever block is asked for; the rest as saved.
struct GenesisHeaders(Arc<Fixtures>);

#[async_trait::async_trait]
impl Transport for GenesisHeaders {
    async fn get_text(&self, source_name: &str, url: &str) -> ct_providers::Result<String> {
        if url.ends_with("/header") {
            return Ok(GENESIS_HEADER.into());
        }
        self.0.get_text(source_name, url).await
    }

    async fn post_json_text(
        &self,
        source_name: &str,
        url: &str,
        body: &str,
    ) -> ct_providers::Result<String> {
        self.0.post_json_text(source_name, url, body).await
    }
}

/// A source that serves a real header, with real proof of work, of another block than the one
/// asked for is not believed: the header must hash to the block the trace names.
#[tokio::test]
async fn a_header_of_another_block_is_not_used() {
    let other: Arc<dyn Transport> = Arc::new(GenesisHeaders(Fixtures::open("colonial")));
    let (a, b) = sources(other.clone(), other);
    let v = verify_with(&colonial(), None, &a, &b).await;
    // Nothing is proved, and nothing is called wrong: the trace's data is not.
    assert_eq!(v.count(Severity::Mismatch), 0, "{:#?}", v.findings);
    assert_eq!(v.transactions.proved, 0, "{:?}", v.transactions);
    assert!(
        v.findings.iter().any(|f| f.severity == Severity::Unverified
            && f.detail.contains(
                "served header 000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
            )),
        "{:#?}",
        v.findings
    );
}

#[tokio::test]
async fn a_changed_block_is_caught() {
    let mut rec = colonial();
    rec.txs.get_mut(SEED).unwrap().block.as_mut().unwrap().time += 600;
    let b = rec.txs.get_mut(SEIZURE).unwrap().block.as_mut().unwrap();
    b.height += 1;
    let v = verify(&rec, None).await;
    assert!(
        mismatch_on(&v, SEED)[0].contains("block"),
        "{:#?}",
        v.findings
    );
    assert!(!mismatch_on(&v, SEIZURE).is_empty(), "{:#?}", v.findings);
}

/// A block time is wrong whichever way it is moved, and by one second.
#[tokio::test]
async fn a_block_time_off_by_a_second_either_way_is_caught() {
    for earlier in [true, false] {
        let mut rec = colonial();
        let time = &mut rec.txs.get_mut(SEED).unwrap().block.as_mut().unwrap().time;
        *time = if earlier { *time - 1 } else { *time + 1 };
        let v = verify(&rec, None).await;
        assert!(
            mismatch_on(&v, SEED)
                .iter()
                .any(|m| m.contains("in its header")),
            "earlier: {earlier}: {:#?}",
            v.findings
        );
    }
}

#[tokio::test]
async fn wrong_spends_are_caught() {
    let mut rec = colonial();
    // Spent in block 682,787: called unspent by a trace whose data reaches block 705,969.
    let s = &mut rec.outspends.get_mut(HOP_1).unwrap()[0];
    s.spent = false;
    s.spending_txid = None;
    s.spending_vin = None;
    s.block = None;
    // And another output said to be spent by a different transaction.
    rec.outspends.get_mut(HOP_1).unwrap()[1].spending_txid = Some(SEED.to_string());
    let v = verify(&rec, None).await;
    assert!(
        mismatch_on(&v, &format!("{HOP_1}:0"))[0].contains("before"),
        "{:#?}",
        v.findings
    );
    assert!(
        mismatch_on(&v, &format!("{HOP_1}:1"))[0].contains("spent by"),
        "{:#?}",
        v.findings
    );
    // With the tip recorded after the spend instead, it is a note: spent since.
    let mut rec = colonial();
    let s = &mut rec.outspends.get_mut(HOP_1).unwrap()[0];
    s.spent = false;
    s.spending_txid = None;
    s.spending_vin = None;
    s.block = None;
    let v = verify(&rec, Some(682_700)).await;
    assert!(v.passed(), "{:#?}", v.findings);
    assert_eq!(v.count(Severity::Note), 1);
}

/// The right spender in the wrong block: one block off either way is a wrong fact (the time a route's
/// step is given comes from it).
#[tokio::test]
async fn a_spend_in_another_block_is_caught() {
    for off in [-1i64, 1] {
        let mut rec = colonial();
        let s = &mut rec.outspends.get_mut(HOP_1).unwrap()[0];
        let b = s.block.as_mut().unwrap();
        b.height = b.height.checked_add_signed(off).unwrap();
        let v = verify(&rec, None).await;
        assert!(
            mismatch_on(&v, &format!("{HOP_1}:0"))[0].starts_with("spent in block "),
            "{:#?}",
            v.findings
        );
    }
}

#[tokio::test]
async fn inflated_activity_counts_are_caught() {
    let mut rec = colonial();
    let addr: Address = rec.txs[SEIZURE].outputs[0].address.clone().unwrap();
    let mut s = AddressSummary {
        address: addr.clone(),
        tx_count: 1,
        received_outputs: 1,
        received: 0,
        spent_outputs: 0,
        spent: 0,
        unconfirmed_tx_count: 0,
        unconfirmed_delta: 0,
    };
    rec.summaries.insert(addr.as_str().to_string(), s.clone());
    let v = verify(&rec, None).await;
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
    s.tx_count = 1_000_000;
    rec.summaries.insert(addr.as_str().to_string(), s);
    let v = verify(&rec, None).await;
    assert_eq!(v.addresses.mismatched, 1, "{:#?}", v.findings);
    assert_eq!(addr.chain(), Chain::Bitcoin);
}

#[tokio::test]
async fn a_source_serving_altered_bytes_is_not_trusted() {
    let f = Fixtures::open("colonial");
    // mempool.space serves a changed byte in the seed transaction: its hash no longer
    // matches, so blockstream.info's bytes are used and the trace is still proved.
    let flip = |url: &str, body: String| {
        if url.ends_with(&format!("/tx/{SEED}/hex")) {
            let mut b = body.into_bytes();
            b[100] = if b[100] == b'0' { b'1' } else { b'0' };
            String::from_utf8(b).unwrap()
        } else {
            body
        }
    };
    let bad: Arc<dyn Transport> = Arc::new(Altered {
        inner: f.clone(),
        change: Box::new(flip),
    });
    let (a, b) = sources(bad.clone(), f.clone());
    let v = verify_with(&colonial(), None, &a, &b).await;
    assert!(v.passed(), "{:#?}", v.findings);
    // Both sources altered: nothing proves the seed transaction, so it is not verified, nor
    // the next transaction, whose input it funds. Neither is called wrong: the data is not.
    let (a, b) = sources(bad.clone(), bad);
    let v = verify_with(&colonial(), None, &a, &b).await;
    assert!(!v.passed());
    let unverified: Vec<&str> = v
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Unverified)
        .map(|f| f.subject.as_str())
        .collect();
    assert_eq!(unverified, [HOP_1, SEED], "{:#?}", v.findings);
    assert_eq!(v.count(Severity::Mismatch), 0);
}

#[tokio::test]
async fn sources_naming_different_blocks_leave_it_unverified() {
    let f = Fixtures::open("colonial");
    let other = |url: &str, body: String| {
        if url.ends_with("/block-height/682603") {
            "0000000000000000000000000000000000000000000000000000000000000001".into()
        } else {
            body
        }
    };
    let lagging: Arc<dyn Transport> = Arc::new(Altered {
        inner: f.clone(),
        change: Box::new(other),
    });
    let (a, b) = sources(f, lagging);
    let v = verify_with(&colonial(), None, &a, &b).await;
    assert_eq!(v.transactions.unverified, 1, "{:#?}", v.findings);
    assert_eq!(v.count(Severity::Mismatch), 0, "{:#?}", v.findings);
}

/// Two real transactions spending P2WSH outputs (a Lightning mutual close and a
/// segwit/taproot spend), as the provider parsed Esplora's JSON: their witness scripts are
/// checked against the script on chain.
fn witness_recording() -> Recording {
    let mut rec = Recording::default();
    for f in [
        "../ct-providers/tests/fixtures/esplora/tx_segwit_taproot.json",
        "../ct-heuristics/tests/fixtures/btc/lightning_mutual_close.json",
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(f);
        let t =
            ct_providers::esplora::parse_tx_json(&std::fs::read_to_string(path).unwrap()).unwrap();
        rec.txs.insert(t.txid.clone(), t);
    }
    rec
}

#[tokio::test]
async fn witness_scripts_are_checked_against_the_chain() {
    let f = Fixtures::open("witness");
    let (a, b) = sources(f.clone(), f);
    let rec = witness_recording();
    assert_eq!(
        rec.txs
            .values()
            .flat_map(|t| &t.inputs)
            .filter(|i| i.witness_script.is_some())
            .count(),
        2
    );
    let v = verify_with(&rec, None, &a, &b).await;
    assert!(v.passed(), "{:#?}", v.findings);
    assert_eq!(v.transactions.proved, 2);

    let mut rec = witness_recording();
    let close = "4f5e53ecd90bf9ee30a6b97f0b4a52ab6df71e1e28db348914c4bf26ec6e1a9d";
    let w = rec.txs.get_mut(close).unwrap().inputs[0]
        .witness_script
        .as_mut()
        .unwrap();
    *w = w.replace(
        "OP_PUSHNUM_2 OP_CHECKMULTISIG",
        "OP_PUSHNUM_3 OP_CHECKMULTISIG",
    );
    let v = verify_with(&rec, None, &a, &b).await;
    assert!(
        mismatch_on(&v, close)[0].contains("witness script"),
        "{:#?}",
        v.findings
    );
}

/// Both sources serve the seed's Merkle proof with `change` applied: the proof no longer leads
/// to the block's root, so the seed is not proved (and the trace does not pass). Each kind of
/// bad proof is refused, not only honest ones accepted.
async fn seed_with_bad_proof(change: fn(serde_json::Value) -> serde_json::Value) -> Verification {
    seed_placed(change, |_| Some(0)).await
}

/// [`seed_with_bad_proof`], the sources placing the seed `placed(source)` blocks above the block
/// the trace names (`None`: that source does not answer).
async fn seed_placed(
    change: fn(serde_json::Value) -> serde_json::Value,
    placed: fn(&str) -> Option<u64>,
) -> Verification {
    let t: Arc<dyn Transport> = Arc::new(BadProof {
        inner: Fixtures::open("colonial"),
        change,
        placed,
    });
    // Both sources read mempool.space's saved answers (the seed's proof is saved from one host:
    // the other was never asked, as the first proof already proved it).
    let a = EsploraProofs::new("mempool.space", "https://mempool.space/api", t.clone());
    let b = EsploraProofs::new("second source", "https://mempool.space/api", t);
    verify_with(&colonial(), None, &a, &b).await
}

/// Serves the seed's Merkle proof changed. Asked where the seed is (only after its proof
/// failed), it answers the block the trace names, as both real hosts do, so that a refused proof
/// is what leaves the seed unproved (this one answer is not a saved response).
struct BadProof {
    inner: Arc<Fixtures>,
    change: fn(serde_json::Value) -> serde_json::Value,
    placed: fn(&str) -> Option<u64>,
}

#[async_trait::async_trait]
impl Transport for BadProof {
    async fn get_text(&self, source_name: &str, url: &str) -> ct_providers::Result<String> {
        if url.ends_with(&format!("/tx/{SEED}/status")) {
            let Some(above) = (self.placed)(source_name) else {
                return Err(ct_providers::ProviderError::Unavailable {
                    source_name: source_name.into(),
                    detail: "down".into(),
                });
            };
            let mut b = colonial().txs[SEED].block.clone().unwrap();
            if above > 0 {
                b.height += above;
                b.hash = "ab".repeat(32);
            }
            return Ok(serde_json::json!({
                "confirmed": true, "block_height": b.height, "block_hash": b.hash, "block_time": b.time
            })
            .to_string());
        }
        let body = self.inner.get_text(source_name, url).await?;
        if url.ends_with(&format!("/tx/{SEED}/merkle-proof")) {
            return Ok((self.change)(serde_json::from_str(&body).unwrap()).to_string());
        }
        Ok(body)
    }

    async fn post_json_text(
        &self,
        source_name: &str,
        url: &str,
        body: &str,
    ) -> ct_providers::Result<String> {
        self.inner.post_json_text(source_name, url, body).await
    }
}

fn assert_seed_not_proved(v: &Verification) {
    assert!(!v.passed(), "a bad Merkle proof passed: {:#?}", v.findings);
    assert!(
        v.findings
            .iter()
            .any(|f| f.subject.starts_with(SEED) && f.severity != Severity::Note),
        "{:#?}",
        v.findings
    );
    assert!(
        v.transactions.proved < v.transactions.checked,
        "{:?}",
        v.transactions
    );
}

#[tokio::test]
async fn a_merkle_branch_with_one_sibling_changed_is_refused() {
    let v = seed_with_bad_proof(|mut p| {
        let s = p["merkle"][0].as_str().unwrap().to_string();
        let first = if s.starts_with('0') { "1" } else { "0" };
        let flipped = format!("{first}{}", s.get(1..).unwrap());
        p["merkle"][0] = flipped.into();
        p
    })
    .await;
    assert_seed_not_proved(&v);
}

/// The branch itself still leads to the block's root: only the height it is given for is another.
#[tokio::test]
async fn a_merkle_proof_given_for_another_height_is_refused() {
    let higher = seed_with_bad_proof(|mut p| {
        p["block_height"] = (p["block_height"].as_u64().unwrap() + 1).into();
        p
    })
    .await;
    assert_seed_not_proved(&higher);
    let lower = seed_with_bad_proof(|mut p| {
        p["block_height"] = (p["block_height"].as_u64().unwrap() - 1).into();
        p
    })
    .await;
    assert_seed_not_proved(&lower);
}

/// Without a proof, only every source placing the transaction in another block makes the trace
/// wrong: with one of them down, what the other says is not enough.
#[tokio::test]
async fn a_transaction_is_wrong_only_when_every_source_places_it_elsewhere() {
    let no_proof = |mut p: serde_json::Value| {
        p["block_height"] = 1.into();
        p
    };
    let wrong = |v: &Verification| {
        let of_seed = v.findings.iter().filter(|f| f.subject.starts_with(SEED));
        of_seed
            .into_iter()
            .any(|f| f.severity == Severity::Mismatch)
    };
    let one = seed_placed(no_proof, |s| (s == "mempool.space").then_some(1)).await;
    assert_seed_not_proved(&one);
    assert!(!wrong(&one), "{:#?}", one.findings);
    let every = seed_placed(no_proof, |_| Some(1)).await;
    assert!(wrong(&every), "{:#?}", every.findings);
}

#[tokio::test]
async fn a_merkle_branch_at_the_wrong_position_is_refused() {
    let v = seed_with_bad_proof(|mut p| {
        let pos = p["pos"].as_u64().unwrap();
        p["pos"] = (pos ^ 1).into();
        p
    })
    .await;
    assert_seed_not_proved(&v);
}

#[tokio::test]
async fn another_transactions_merkle_branch_is_refused() {
    // The seizure transaction's real branch, served as the seed's (same height claimed).
    let saved: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/colonial.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let body = saved[format!("https://mempool.space/api/tx/{SEIZURE}/merkle-proof")]
        .as_str()
        .unwrap();
    let other: serde_json::Value = serde_json::from_str(body).unwrap();
    static OTHER: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    OTHER.set(other).unwrap();
    let v = seed_with_bad_proof(|mut p| {
        let o = OTHER.get().unwrap();
        p["merkle"] = o["merkle"].clone();
        p["pos"] = o["pos"].clone();
        p
    })
    .await;
    assert_seed_not_proved(&v);
}
