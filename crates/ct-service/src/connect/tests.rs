//! The comparison on made-up chain data, and the UI's demo answer made by it.

use ct_trace::testing::{MemoryBitcoin, addr, memory_history, tx, txid};

use super::*;

/// Blocks of 2024 on the test builder's clock, which counts from block 0.
const AT: u64 = 860_000;
const START: u64 = 1_725_000_000;

/// The chain these transactions make, each address with its own activity.
fn chain(txs: Vec<UtxoTx>) -> MemoryBitcoin {
    let txs: Vec<UtxoTx> = txs
        .into_iter()
        .map(|mut t| {
            let b = t.block.as_mut().unwrap();
            b.time = START + b.height * 600;
            b.height += AT;
            t
        })
        .collect();
    let addresses: BTreeSet<Address> = txs
        .iter()
        .flat_map(|t| {
            let out = t.outputs.iter().filter_map(|o| o.address.clone());
            out.chain(t.inputs.iter().filter_map(|i| i.address.clone()))
        })
        .collect();
    let counts: Vec<(Address, u64)> = addresses
        .into_iter()
        .map(|a| {
            let n = memory_history(txs.iter(), &a).len() as u64;
            (a, n)
        })
        .collect();
    counts.iter().fold(MemoryBitcoin::new(txs), |m, (a, n)| {
        m.with_summary(a, *n, 1)
    })
}

/// `from` sends everything it had to `to`.
fn empties(n: u32, height: u64, from: &Address, to: &Address, value: u64) -> UtxoTx {
    tx(
        &txid(n),
        height,
        &[(&txid(n + 1_000), 0, from, value)],
        &[(to, value - 500)],
    )
}

/// `from` pays `to` and keeps the change at an address of its own.
fn pays(n: u32, height: u64, from: &Address, to: &Address, value: u64) -> UtxoTx {
    tx(
        &txid(n),
        height,
        &[(&txid(n + 1_000), 0, from, value + 90_000)],
        &[(to, value), (from, 89_000)],
    )
}

fn labels(address: &Address) -> LabelIndex {
    let mut index = LabelIndex::new();
    let text = format!(
        "[pack]\nid = \"demo\"\ntitle = \"Demo\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"exchange\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"Example Exchange\"\n\
         bitcoin = [\"{address}\"]\n"
    );
    index.add_pack_text(&text, "demo.toml", "test").unwrap();
    index
}

async fn compared(
    provider: &MemoryBitcoin,
    labels: &LabelIndex,
    asked: &[String],
) -> Result<ConnectView> {
    compare(
        provider,
        labels,
        asked,
        ConnectLimits::default(),
        &mut |_| {},
        &AtomicBool::new(false),
    )
    .await
}

async fn ask(provider: &MemoryBitcoin, labels: &LabelIndex, asked: &[&Address]) -> ConnectView {
    let asked: Vec<String> = asked.iter().map(ToString::to_string).collect();
    compared(provider, labels, &asked).await.unwrap()
}

#[tokio::test]
async fn wallets_emptied_into_one_quiet_address_need_a_second_sign() {
    let (a, b, c, to) = (addr(1), addr(2), addr(3), addr(9));
    let mut txs = vec![
        empties(1, 100, &a, &to, 50_000),
        empties(2, 102, &b, &to, 70_000),
        empties(3, 103, &c, &to, 90_000),
    ];
    // Two victims of one thief do the same: it joins nobody, and the third is offered nowhere.
    let v = ask(&chain(txs.clone()), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::Weak);
    assert_eq!(v.links[0].kind, LinkKind::EmptiedTogether);
    assert_eq!(v.links[0].claim.confidence(), Confidence::Low);
    assert!(!serde_json::to_string(&v).unwrap().contains(&c.to_string()));

    txs.push(pays(4, 50, &a, &b, 20_000));
    let v = ask(&chain(txs), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::All);
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    assert!(!v.groups[0].maybe_service);
    assert_eq!(v.waves[0].count, 3);
    assert!(v.addresses.iter().all(|x| x.whole));
}

#[tokio::test]
async fn the_wave_is_found_when_its_receiver_is_asked_about_too() {
    let (a, b, to) = (addr(1), addr(2), addr(9));
    let provider = chain(vec![
        empties(1, 100, &a, &to, 50_000),
        empties(2, 102, &b, &to, 70_000),
        pays(3, 50, &a, &b, 20_000),
    ]);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b, &to]).await;
    assert_eq!(v.answer, ConnectAnswer::Some, "the receiver stays out");
    assert_eq!(v.waves[0].to, to.to_string());
    assert_eq!(v.groups[0].members, [a.to_string(), b.to_string()]);
}

#[tokio::test]
async fn a_busy_or_named_receiver_joins_nobody() {
    let (a, b, to) = (addr(1), addr(2), addr(9));
    let txs = vec![
        empties(1, 100, &a, &to, 50_000),
        empties(2, 102, &b, &to, 70_000),
    ];
    let busy = chain(txs.clone()).with_summary(&to, CONNECT_QUIET_MAX_TXS + 1, 1);
    let v = ask(&busy, &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    assert!(
        matches!(&v.set_aside[0], ConnectSetAsideView::Busy { used_by, .. } if used_by.len() == 2)
    );

    let v = ask(&chain(txs), &labels(&to), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    assert!(
        matches!(&v.set_aside[0], ConnectSetAsideView::Named { entity, .. } if entity == "Example Exchange")
    );
}

#[tokio::test]
async fn one_payer_of_both_is_set_aside_and_a_payment_is_only_weak() {
    let (a, b, payer) = (addr(1), addr(2), addr(9));
    let paid = tx(
        &txid(1),
        100,
        &[(&txid(1_001), 0, &payer, 500_000)],
        &[(&a, 100_000), (&b, 200_000), (&payer, 199_000)],
    );
    let v = ask(&chain(vec![paid.clone()]), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    assert!(
        v.links.is_empty(),
        "what the payer did is not a link of theirs"
    );
    assert!(
        matches!(&v.set_aside[0], ConnectSetAsideView::Payer { used_by, .. } if used_by.len() == 2)
    );

    let provider = chain(vec![paid, pays(2, 200, &a, &b, 10_000)]);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::Weak);
    assert!(v.groups.is_empty());
    assert_eq!(v.links[0].claim.confidence(), Confidence::Low);
}

#[tokio::test]
async fn a_purchase_joins_nobody_and_is_said() {
    let (seller, buyer) = (addr(1), addr(2));
    // The buyer pays 80,000 for a coin of 546 sats.
    let sale = tx(
        &txid(1),
        100,
        &[
            (&txid(1_001), 0, &seller, 546),
            (&txid(1_002), 0, &buyer, 90_000),
        ],
        &[(&buyer, 546), (&seller, 80_000), (&buyer, 9_000)],
    );
    let v = ask(&chain(vec![sale]), &LabelIndex::new(), &[&seller, &buyer]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    assert!(matches!(
        v.set_aside[..],
        [ConnectSetAsideView::Trade { .. }]
    ));
}

#[tokio::test]
async fn a_labelled_or_busy_member_warns_of_a_service() {
    let (a, b) = (addr(1), addr(2));
    let both = tx(
        &txid(1),
        100,
        &[(&txid(1_001), 0, &a, 50_000), (&txid(1_002), 0, &b, 60_000)],
        &[(&addr(9), 109_000)],
    );
    let v = ask(&chain(vec![both]), &labels(&a), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::All);
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    assert!(v.groups[0].maybe_service);
}

#[tokio::test]
async fn coins_swept_into_a_busy_address_are_possibly_a_services() {
    let (a, b, hot) = (addr(1), addr(2), addr(9));
    let sweep = |outs: &[(&Address, u64)]| {
        let ins = [
            (&*txid(1_001), 0, &a, 50_000),
            (&*txid(1_002), 0, &b, 60_000),
        ];
        chain(vec![tx(&txid(1), 100, &ins, outs)]).with_summary(&hot, 30_000, 1)
    };
    let v = ask(&sweep(&[(&hot, 109_000)]), &LabelIndex::new(), &[&a, &b]).await;
    let swept = v.groups[0].swept_into.as_ref().unwrap();
    assert_eq!((swept.tx_count, &swept.address), (30_000, &hot.to_string()));
    // A payment to a busy address with change back is anyone's.
    let paid = sweep(&[(&hot, 9_000), (&addr(8), 100_000)]);
    let v = ask(&paid, &LabelIndex::new(), &[&a, &b]).await;
    assert!(v.groups[0].swept_into.is_none());
    // So is a move into a quiet address.
    let v = ask(&chain(times(1, &[&a, &b])), &LabelIndex::new(), &[&a, &b]).await;
    assert!(v.groups[0].swept_into.is_none());
}

#[tokio::test]
async fn many_wallets_emptied_in_one_go_are_possibly_a_services() {
    let (a, b) = (addr(1), addr(2));
    // Emptied together twice, each time into another address and beside `more` wallets.
    let twice = |more: u32| {
        let mut txs = Vec::new();
        for go in [0, 1] {
            let to = addr(100 + go as u8);
            for w in 0..2 + more {
                let from = addr(1 + w as u8);
                let n = 1 + go * 100 + w;
                txs.push(empties(
                    n,
                    100 + u64::from(go) * 500,
                    &from,
                    &to,
                    50_000 + u64::from(n),
                ));
            }
        }
        chain(txs)
    };
    let v = ask(&twice(18), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    assert_eq!(v.groups[0].emptied_among, Some(20));
    let Claim::Inference { evidence, .. } = &v.links[0].claim else {
        panic!("an inference")
    };
    assert!(evidence[2].ends_with("emptied together a second time, into another address"));
    let v = ask(&twice(17), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.groups[0].emptied_among, None);
}

/// `from` spent together `n` times, a day apart.
fn times(n: u32, from: &[&Address]) -> Vec<UtxoTx> {
    let coin = |t: u32, k: usize| txid(1_000 + 100 * t + k as u32);
    (1..=n)
        .map(|t| {
            let ids: Vec<String> = (0..from.len()).map(|k| coin(t, k)).collect();
            let ins: Vec<_> = from
                .iter()
                .enumerate()
                .map(|(k, a)| (ids[k].as_str(), 0, *a, 50_000 + k as u64 * 1_111))
                .collect();
            let to = addr(100 + t as u8);
            tx(&txid(t), 100 + u64::from(t) * 144, &ins, &[(&to, 90_000)])
        })
        .collect()
}

#[tokio::test]
async fn one_transaction_is_one_sign_and_only_a_second_makes_it_high() {
    let of: Vec<Address> = (1..=5).map(addr).collect();
    let all: Vec<&Address> = of.iter().collect();
    let v = ask(&chain(times(1, &all)), &LabelIndex::new(), &all).await;
    assert_eq!(v.answer, ConnectAnswer::All);
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    assert_eq!(v.links.len(), 1, "ten pairs, one transaction");
    assert_eq!((v.links[0].wallets.len(), v.links[0].tx_count), (5, 1));

    let v = ask(&chain(times(3, &all)), &LabelIndex::new(), &all).await;
    assert_eq!(v.groups[0].claim.confidence(), Confidence::High);
    assert_eq!((v.links.len(), v.links[0].tx_count), (1, 3));
    assert_eq!(v.links[0].claim.confidence(), Confidence::High);

    // Two of them twice, the others once: the group is as sure as the others.
    let mut txs = times(2, &all[..2]);
    txs.push(tx(
        &txid(9),
        900,
        &[
            (&txid(901), 0, &of[0], 50_000),
            (&txid(902), 0, &of[1], 61_000),
            (&txid(903), 0, &of[2], 72_000),
        ],
        &[(&addr(200), 180_000)],
    ));
    let v = ask(&chain(txs), &LabelIndex::new(), &all[..3]).await;
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    let signs: Vec<_> = v
        .links
        .iter()
        .map(|l| (l.wallets.len(), l.tx_count, l.claim.confidence()))
        .collect();
    assert_eq!(
        signs,
        [(2, 2, Confidence::High), (3, 1, Confidence::Medium)]
    );
}

#[tokio::test]
async fn sales_between_the_same_two_are_one_entry() {
    let (seller, buyer) = (addr(1), addr(2));
    let sale = |n: u32| {
        tx(
            &txid(n),
            100 + u64::from(n),
            &[
                (&txid(1_000 + n), 0, &seller, 546),
                (&txid(2_000 + n), 0, &buyer, 90_000),
            ],
            &[(&buyer, 546), (&seller, 80_000), (&buyer, 9_000)],
        )
    };
    let provider = chain((1..=12).map(sale).collect());
    let v = ask(&provider, &LabelIndex::new(), &[&seller, &buyer]).await;
    assert!(matches!(
        &v.set_aside[..],
        [ConnectSetAsideView::Trade { txids, tx_count: 12, .. }]
            if txids.len() == MAX_TXIDS && txids[0] == txid(1)
    ));
}

#[test]
fn every_wrong_address_is_named_and_a_slip_is_told_from_another_chain() {
    let said = |list: &[&str]| {
        let list: Vec<String> = list.iter().map(ToString::to_string).collect();
        parse(Chain::Bitcoin, &list).unwrap_err().message
    };
    let slip = [
        "bc1qhca6ef4ylkrc8lucarqtravqamgk0s307ak25h",
        "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb",
    ];
    let m = said(&slip);
    assert!(
        slip.iter().all(|a| m.contains(a)) && m.contains("copy it again"),
        "{m}"
    );
    let m = said(&["0x00000000219ab540356cBB839Cbe05303d7705Fa", slip[0]]);
    assert!(
        m.contains("Not a Bitcoin address") && m.contains("one chain at a time"),
        "{m}"
    );
    // One address in capitals and in small letters is one address.
    let good = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    let m = said(&[good, &good.to_uppercase()]);
    assert!(m.contains("two different"), "{m}");
}

#[tokio::test]
async fn what_was_not_read_is_said() {
    let (a, b) = (addr(1), addr(2));
    let provider = chain(vec![pays(1, 100, &a, &b, 10_000)]).with_summary(&a, 5_000, 2_500);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b]).await;
    let row = &v.addresses[0];
    assert_eq!((row.tx_count, row.read, row.whole), (5_000, 1, false));
    // One address given twice, one alone, a wrong one: refused in words.
    for wrong in [
        vec![a.to_string()],
        vec![a.to_string(); 2],
        vec!["0xabc".into(), a.to_string()],
    ] {
        let e = compared(&provider, &LabelIndex::new(), &wrong)
            .await
            .unwrap_err();
        assert!(matches!(e.kind, ErrorKind::InvalidInput), "{wrong:?}");
    }
}

#[tokio::test]
async fn it_says_how_far_it_is_and_stops_when_told() {
    let (a, b, to) = (addr(1), addr(2), addr(9));
    let provider = chain(vec![
        empties(1, 100, &a, &to, 50_000),
        empties(2, 102, &b, &to, 70_000),
    ]);
    let (asked, labels) = ([a.to_string(), b.to_string()], LabelIndex::new());
    let (stop, mut seen) = (AtomicBool::new(false), Vec::new());
    let mut said = |p: Progress| {
        seen.push((p.txs_examined, p.pending));
        stop.store(seen.len() == 2, Ordering::Relaxed);
    };
    let e = compare(
        &provider,
        &labels,
        &asked,
        ConnectLimits::default(),
        &mut said,
        &stop,
    )
    .await
    .unwrap_err();
    assert!(matches!(e.kind, ErrorKind::Cancelled));
    assert_eq!(seen, [(0, 2), (1, 1)]);
}

/// The demo's answer (`app/ui/fixtures/synthetic-btc_connect.json`), made by this code on a
/// made-up chain: three of five wallets emptied into one address among nine, a fourth
/// joined to one of them through two wallets nobody asked about, a fifth joined to none of
/// them but to a wallet of its own. `CT_WRITE_UI_FIXTURES=1` writes it.
#[tokio::test]
async fn the_demo_answer_is_what_the_service_gives() {
    let [a, b, c, d, e] = [11, 12, 13, 14, 15].map(addr);
    let [p, q, r] = [17, 18, 19].map(addr);
    let (to, exchange) = (addr(30), addr(40));
    let mut txs = vec![
        pays(1, 100, &exchange, &a, 2_000_000),
        pays(2, 130, &exchange, &b, 3_000_000),
        pays(3, 190, &exchange, &e, 5_000_000),
        pays(4, 260, &e, &d, 400_000),
        together(5, 300, [&a, &p], 51),
        together(6, 310, [&p, &q], 52),
        together(7, 320, [&q, &d], 53),
        together(8, 330, [&e, &r], 54),
        pays(9, 340, &a, &b, 150_000),
        pays(30, 350, &b, &c, 120_000),
    ];
    let others = (21..27).map(addr);
    for (n, from) in [a.clone(), b.clone(), c.clone()]
        .iter()
        .chain(&others.collect::<Vec<_>>())
        .enumerate()
    {
        let n = n as u32;
        txs.push(empties(
            10 + n,
            400 + u64::from(n / 3),
            from,
            &to,
            310_000 + u64::from(n) * 41_000,
        ));
    }
    let mut v = ask(&chain(txs), &labels(&exchange), &[&a, &b, &c, &d, &e]).await;
    v.source = "made-up demo data".into();
    assert_eq!(v.answer, ConnectAnswer::Some);
    assert_eq!(v.groups[0].members.len(), 4);
    assert_eq!(v.groups[0].between.len(), 2);
    assert_eq!(v.waves[0].count, 9);
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/fixtures/synthetic-btc_connect.json");
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "run with CT_WRITE_UI_FIXTURES=1 to write the UI's demo answer again"
    );
}

/// Coins of `from` spent in one transaction, the change kept at a new address.
fn together(n: u32, height: u64, from: [&Address; 2], change: u8) -> UtxoTx {
    tx(
        &txid(n),
        height,
        &[
            (&txid(n + 1_000), 0, from[0], 50_000),
            (&txid(n + 2_000), 0, from[1], 61_000),
        ],
        &[(&addr(change + 100), 70_000), (&addr(change), 40_000)],
    )
}

#[tokio::test]
async fn wallets_are_joined_through_others_nobody_asked_about() {
    // 1 with 11, 11 with 12, 12 with 2; 3 only with 13.
    let [a, b, c] = [1, 2, 3].map(addr);
    let [x, y, z] = [11, 12, 13].map(addr);
    let provider = chain(vec![
        together(1, 100, [&a, &x], 31),
        together(2, 200, [&x, &y], 34),
        together(4, 300, [&y, &b], 32),
        together(5, 400, [&c, &z], 33),
    ]);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b, &c]).await;
    assert_eq!(v.answer, ConnectAnswer::Some);
    assert_eq!(v.groups[0].members, [a.to_string(), b.to_string()]);
    let between: BTreeSet<&String> = v.groups[0].between.iter().collect();
    assert_eq!(between, BTreeSet::from([&x.to_string(), &y.to_string()]));
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    let s = v.search.unwrap();
    assert_eq!(s.end, ConnectSearchEnd::NothingLeft);
    // What belongs to the third is said, though it leads to none of the others.
    let third = s.others.iter().find(|o| o.of == [c.to_string()]).unwrap();
    assert_eq!(third.others, [z.to_string()]);
    assert_eq!(third.kinds, [LinkKind::SpentTogether]);
    assert_eq!(third.claim.confidence(), Confidence::Medium);
    assert_eq!(
        v.links.len(),
        3,
        "every link of the group is there to be drawn"
    );

    // Spent together all the way: still Medium, each step can be wrong.
    let provider = chain(vec![
        together(1, 100, [&a, &x], 31),
        together(2, 200, [&x, &y], 32),
        together(3, 300, [&y, &b], 33),
    ]);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::All);
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    assert_eq!(v.search.unwrap().end, ConnectSearchEnd::Joined);

    // One of the wallets on the way emptied beside another: that alone leads nowhere.
    let to = addr(20);
    let provider = chain(vec![
        together(1, 100, [&a, &x], 31),
        empties(2, 200, &x, &to, 50_000),
        empties(3, 201, &y, &to, 70_000),
        together(4, 300, [&y, &b], 32),
    ]);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    assert!(v.search.unwrap().others.iter().all(|o| o.count == 1));

    // The same way through a busy wallet, or a named service's, joins nobody.
    let txs = vec![
        together(1, 100, [&a, &x], 31),
        together(2, 200, [&x, &y], 32),
        together(3, 300, [&y, &b], 33),
    ];
    let busy = chain(txs.clone()).with_summary(&y, CONNECT_QUIET_MAX_TXS + 1, 1);
    let v = ask(&busy, &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    let v = ask(&chain(txs), &labels(&y), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
}

#[tokio::test]
async fn stop_and_the_limit_keep_the_answer_found_so_far() {
    let (a, b) = (addr(1), addr(2));
    // A chain of wallets longer than is followed.
    let txs: Vec<UtxoTx> = (0..8)
        .map(|n| {
            let one = if n == 0 { a.clone() } else { addr(10 + n) };
            together(
                u32::from(1 + n),
                100 + u64::from(n),
                [&one, &addr(11 + n)],
                40 + n,
            )
        })
        .collect();
    let provider = chain(txs);
    let v = ask(&provider, &LabelIndex::new(), &[&a, &b]).await;
    let s = v.search.unwrap();
    // More of them follow, further out than the usual three steps.
    assert_eq!((s.end, s.read), (ConnectSearchEnd::StepLimit, 9));
    assert_eq!((s.max_wallets, s.max_steps), (60, 3));

    let stop = AtomicBool::new(false);
    let v = compare(
        &provider,
        &LabelIndex::new(),
        &[a.to_string(), b.to_string()],
        ConnectLimits::default(),
        &mut |p| {
            if p.txs_examined == 3 {
                stop.store(true, Ordering::Relaxed);
            }
        },
        &stop,
    )
    .await
    .unwrap();
    let s = v.search.unwrap();
    assert_eq!(s.end, ConnectSearchEnd::Stopped);
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
}

/// A limit reached on the way between two wallets takes nothing from two others already joined.
#[tokio::test]
async fn one_more_wallet_never_loses_a_link() {
    let (a, b, c, d) = (addr(1), addr(2), addr(3), addr(4));
    let x = |n: u8| addr(20 + n);
    let ways = [
        (a.clone(), x(1)),
        (x(1), x(2)),
        (x(2), x(3)),
        (x(3), x(4)),
        (x(4), b.clone()),
        (c.clone(), x(5)),
        (x(5), x(6)),
        (x(6), d.clone()),
    ];
    let provider = chain(
        ways.iter()
            .zip(1u8..)
            .map(|((p, q), n)| together(n.into(), 100 + u64::from(n), [p, q], 40 + n))
            .collect(),
    );
    for wallets in 4..=14 {
        for asked in [[&a, &b, &c, &d], [&c, &d, &a, &b]] {
            let v = ask_within(&provider, &asked, Some(wallets), None).await;
            assert_ne!(v.answer, ConnectAnswer::NoneFound, "{wallets}");
            assert!(v.groups[0].between.len() >= 2, "{wallets}");
        }
    }
    // The last wallet allowed joins them all: joined, not cut off.
    let free = ask_within(&provider, &[&a, &b], None, None).await;
    let needed = free.search.unwrap();
    assert_eq!(needed.end, ConnectSearchEnd::Joined);
    let v = ask_within(&provider, &[&a, &b], Some(needed.read), None).await;
    let s = v.search.unwrap();
    assert_eq!((s.end, s.read), (ConnectSearchEnd::Joined, needed.read));
}

/// `ask` with the limits a person chose.
async fn ask_within(
    provider: &MemoryBitcoin,
    asked: &[&Address],
    max_wallets: Option<u32>,
    max_steps: Option<u32>,
) -> ConnectView {
    let req = ConnectRequest {
        addresses: asked.iter().map(ToString::to_string).collect(),
        max_wallets,
        max_steps,
    };
    compare(
        provider,
        &LabelIndex::new(),
        &req.addresses,
        req.limits().unwrap(),
        &mut |_| {},
        &AtomicBool::new(false),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn the_person_sets_how_far_it_looks() {
    // Nine wallets between the two: the middle one is five steps from both.
    let (a, b) = (addr(1), addr(2));
    let way = |n: u8| match n {
        0 => a.clone(),
        10 => b.clone(),
        n => addr(10 + n),
    };
    let provider = chain(
        (0..10)
            .map(|n| {
                together(
                    u32::from(1 + n),
                    100 + u64::from(n),
                    [&way(n), &way(n + 1)],
                    40 + n,
                )
            })
            .collect(),
    );
    let v = ask_within(&provider, &[&a, &b], None, None).await;
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
    assert_eq!(v.search.unwrap().end, ConnectSearchEnd::StepLimit);

    let v = ask_within(&provider, &[&a, &b], None, Some(5)).await;
    assert_eq!(v.answer, ConnectAnswer::All);
    assert_eq!(v.groups[0].between.len(), 9);
    // Further than the search was tried on known wallets: Low, and it says so.
    let claim = &v.groups[0].claim;
    assert_eq!(claim.confidence(), Confidence::Low);
    let Claim::Inference { evidence, .. } = claim else {
        panic!("a conclusion is never a fact");
    };
    assert!(evidence.iter().any(|e| e.contains("more than 3 steps out")));

    let v = ask_within(&provider, &[&a, &b], Some(4), Some(5)).await;
    let s = v.search.unwrap();
    assert_eq!((s.end, s.read), (ConnectSearchEnd::Limit, 4));
    assert_eq!(v.answer, ConnectAnswer::NoneFound);
}

#[test]
fn limits_out_of_range_are_refused() {
    let limits = |max_wallets, max_steps| {
        ConnectRequest {
            addresses: Vec::new(),
            max_wallets,
            max_steps,
        }
        .limits()
    };
    assert_eq!(limits(None, None).unwrap(), ConnectLimits::default());
    assert!(limits(Some(MAX_WALLETS), Some(MAX_STEPS)).is_ok());
    for (w, s) in [
        (Some(0), None),
        (Some(MAX_WALLETS + 1), None),
        (None, Some(0)),
        (None, Some(MAX_STEPS + 1)),
    ] {
        assert!(matches!(limits(w, s), Err(e) if e.kind == ErrorKind::InvalidInput));
    }
}

/// `from` pays 0.1 bitcoin to `to` and keeps the change, at `change`.
fn with_change(n: u32, height: u64, from: &Address, to: &Address, change: &Address) -> UtxoTx {
    tx(
        &txid(n),
        height,
        &[(&txid(n + 1_000), 0, from, 23_456_789)],
        &[(to, 10_000_000), (change, 13_455_123)],
    )
}

#[tokio::test]
async fn a_wallet_is_joined_to_the_change_of_its_payment() {
    let [a, b, shop] = [1, 2, 3].map(addr);
    let txs = vec![with_change(1, 100, &a, &shop, &b)];
    let v = ask(&chain(txs.clone()), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::All);
    assert_eq!(v.groups[0].claim.confidence(), Confidence::Medium);
    assert_eq!((v.links.len(), v.links[0].kind), (1, LinkKind::Change));
    assert_eq!(v.links[0].change, Some(b.to_string()));
    assert_eq!(v.links[0].via, None);
    // The one paid is not.
    let v = ask(&chain(txs.clone()), &LabelIndex::new(), &[&a, &shop]).await;
    assert_eq!(v.answer, ConnectAnswer::Weak);
    // An address used before took no change.
    let mut used = txs.clone();
    used.push(pays(5, 50, &addr(9), &b, 20_000));
    let v = ask(&chain(used), &LabelIndex::new(), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::Weak);
    // Nor did a service's.
    let v = ask(&chain(txs), &labels(&b), &[&a, &b]).await;
    assert_eq!(v.answer, ConnectAnswer::Weak);
}

#[tokio::test]
async fn three_changes_in_a_row_are_only_possibly_one_owner() {
    let way = [1, 2, 3, 4].map(addr);
    let txs: Vec<UtxoTx> = (0..3)
        .map(|n| {
            let (from, change) = (&way[n], &way[n + 1]);
            with_change(
                1 + n as u32,
                100 + n as u64,
                from,
                &addr(20 + n as u8),
                change,
            )
        })
        .collect();
    let two = ask(&chain(txs.clone()), &LabelIndex::new(), &[&way[0], &way[2]]).await;
    assert_eq!(two.groups[0].claim.confidence(), Confidence::Medium);
    assert_eq!(two.groups[0].between, [way[1].to_string()]);
    let three = ask(&chain(txs), &LabelIndex::new(), &[&way[0], &way[3]]).await;
    assert_eq!(three.answer, ConnectAnswer::All);
    assert_eq!(three.groups[0].claim.confidence(), Confidence::Low);
}
