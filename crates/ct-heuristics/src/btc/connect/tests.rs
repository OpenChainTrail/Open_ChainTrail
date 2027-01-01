use super::*;
use crate::btc::fixtures;
use ct_core::{BlockRef, Chain, ScriptType, TxInput, TxOutput};

/// A few valid addresses, told apart by a number.
fn at(n: usize) -> Address {
    const A: [&str; 8] = [
        "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        "12t9YDPgwueZ9NyMgw519p7AA8isjr6SMw",
        "13AM4VW2dhxYgXeQepoHkHSQuy6NgaEb94",
        "115p7UMMngoj1pMvkpHijcRdfJNXj6LrLn",
        "1NDyJtNTjmwk5xPNhjgAMu4HDHigtobu1s",
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
        "1FeexV6bAHb8ybZjqQMjJrcCrHGW9sb6uF",
        "3D2oetdNuZUqQHPJmcMDDHYoqkyNVsFk9r",
    ];
    Address::parse(Chain::Bitcoin, A[n]).unwrap()
}

const HEIGHT: u64 = 800_000;

/// `ins` and `outs`: (address, sats). `minute`: block time; a block every ten minutes.
fn tx(id: &str, minute: u64, ins: &[(usize, u64)], outs: &[(usize, u64)]) -> UtxoTx {
    UtxoTx {
        chain: Chain::Bitcoin,
        txid: id.into(),
        block: Some(BlockRef {
            height: HEIGHT + minute / 10,
            hash: String::new(),
            time: 1_690_000_000 + minute * 60,
        }),
        version: 2,
        locktime: 0,
        inputs: ins
            .iter()
            .map(|&(a, value)| TxInput {
                prev_txid: Some("00".repeat(32)),
                prev_vout: 0,
                address: Some(at(a)),
                value,
                script_type: Some(ScriptType::P2pkh),
                is_coinbase: false,
                sequence: 0,
                witness_script: None,
                signed_alone: None,
                signature: None,
                keys: None,
            })
            .collect(),
        outputs: outs
            .iter()
            .enumerate()
            .map(|(n, &(a, value))| TxOutput {
                index: n as u32,
                address: Some(at(a)),
                value,
                script_type: ScriptType::P2pkh,
                script_pubkey: String::new(),
            })
            .collect(),
        fee: 200,
        vsize: 200,
    }
}

fn known<'a>(txs: &'a [UtxoTx], ours: &[usize], quiet: &[usize], whole: &[usize]) -> Known<'a> {
    let set = |l: &[usize]| l.iter().map(|&n| at(n)).collect();
    Known {
        change: BTreeMap::new(),
        addresses: set(ours),
        quiet: set(quiet),
        whole: set(whole),
        txs: txs.iter().map(|t| (t.txid.as_str(), t)).collect(),
    }
}

fn kinds(k: &Known<'_>) -> Vec<LinkKind> {
    links(k).into_iter().map(|l| l.kind).collect()
}

#[test]
fn spent_together_is_one_owner_and_high_only_when_seen_again() {
    let txs = [tx(
        "t",
        0,
        &[(1, 50_000), (2, 70_000)],
        &[(3, 100_000), (4, 19_000)],
    )];
    let k = known(&txs, &[1, 2], &[], &[]);
    let l = links(&k);
    assert_eq!(l.len(), 1);
    assert_eq!(
        (l[0].kind, l[0].txids.as_slice()),
        (LinkKind::SpentTogether, &["t".to_string()][..])
    );
    // Once: two people can build one together in a shape no rule knows.
    let g = groups(&k.addresses, &l);
    assert_eq!(g, vec![(k.addresses.clone(), Confidence::Medium)]);

    // Twice, or once and another strong sign of the same two.
    let once = txs[0].clone();
    let level = |txs: &[UtxoTx], quiet: &[usize]| {
        let k = known(txs, &[1, 2], quiet, &[]);
        groups(&k.addresses, &links(&k))[0].1
    };
    let twice = tx("u", 9, &[(1, 5_000), (2, 7_000)], &[(3, 11_000)]);
    assert_eq!(level(&[once.clone(), twice], &[]), Confidence::High);
    let emptied = [
        once,
        tx("a", 100, &[(1, 10_200)], &[(5, 10_000)]),
        tx("b", 101, &[(2, 7_200)], &[(5, 7_000)]),
    ];
    assert_eq!(level(&emptied, &[5]), Confidence::High);
    assert_eq!(level(&emptied, &[]), Confidence::Medium);
}

#[test]
fn a_purchase_joins_nobody() {
    // The seller (2) puts in the collectible and is paid its price in the same transaction.
    let sale = tx(
        "t",
        0,
        &[(1, 900_000), (2, 546)],
        &[(1, 546), (2, 700_000), (1, 199_000)],
    );
    assert_eq!(joint(&sale), Some(JointKind::Trade));
    assert!(counterparties(&at(1), &sale).is_empty());
    // Paid at another address of theirs: told by the coin passing at its own value.
    let elsewhere = tx(
        "u",
        0,
        &[(1, 900_000), (2, 546)],
        &[(1, 546), (3, 700_000), (1, 199_000)],
    );
    assert_eq!(joint(&elsewhere), Some(JointKind::Trade));
    let txs = [sale, elsewhere.clone()];
    assert!(kinds(&known(&txs, &[1, 2], &[], &[])).is_empty());
    // Before inscriptions existed the same shape was a small payment.
    let mut old = elsewhere;
    old.block.as_mut().unwrap().height = CONNECT_CARRIED_FROM_HEIGHT - 1;
    assert_eq!(joint(&old), None);
    old.block.as_mut().unwrap().height = CONNECT_CARRIED_FROM_HEIGHT;
    assert_eq!(joint(&old), Some(JointKind::Trade));
}

#[test]
fn a_carried_coin_is_small_and_goes_to_another_address() {
    let at_value = |v: u64, to: usize| {
        joint(&tx(
            "t",
            0,
            &[(1, 900_000), (2, v)],
            &[(to, v), (3, 899_000)],
        ))
    };
    assert_eq!(
        at_value(CONNECT_CARRIED_MAX_SATS, 4),
        Some(JointKind::Trade)
    );
    assert_eq!(at_value(CONNECT_CARRIED_MAX_SATS + 1, 4), None);
    // A larger one is sold only where a price and change stand beside it.
    let larger = |outs: &[(usize, u64)]| joint(&tx("t", 0, &[(1, 900_000), (2, 60_000)], outs));
    assert_eq!(larger(&[(4, 60_000), (3, 899_000)]), None);
    assert_eq!(
        larger(&[(4, 60_000), (5, 500_000), (3, 399_000)]),
        Some(JointKind::Trade)
    );
    assert_eq!(
        at_value(546, 2),
        None,
        "back to where it was: nothing changed hands"
    );
    // Getting back exactly what one put in is no price.
    assert_eq!(
        joint(&tx(
            "t",
            0,
            &[(1, 90_000), (2, 50_000)],
            &[(1, 90_000), (3, 49_000)]
        )),
        None
    );
}

/// Two real sales on a marketplace (blocks 858,000 and 856,000) that were once joined: the
/// seller is paid at another address, and the coin handed over is not passed on at its value.
#[test]
fn a_listing_completed_by_a_stranger_joins_nobody() {
    for name in ["sale_signed_alone_9a8eb67d", "sale_signed_alone_34302e3b"] {
        let real = fixtures::tx(name);
        assert_eq!(joint(&real), Some(JointKind::Trade), "{name}");
        let k = Known {
            addresses: real.input_addresses().into_iter().cloned().collect(),
            txs: BTreeMap::from([(real.txid.as_str(), &real)]),
            ..Known::default()
        };
        assert_eq!(k.addresses.len(), 2);
        assert!(links(&k).is_empty(), "{name}");
        // Only how it is signed tells it.
        let mut all = real.clone();
        for i in &mut all.inputs {
            i.signed_alone = Some(false);
        }
        assert_eq!(joint(&all), None, "{name}");
    }
}

/// Four real transactions of an order-book trade (blocks 970,901 to 981,451): the buyer spends the
/// seller's one-time coin of 330 sats beside their own. In the third another data output comes
/// first; the fourth takes an order back.
#[test]
fn an_order_taken_by_a_buyer_joins_nobody() {
    for name in ["e169f337", "962a1c44", "98415ebb", "82ee13d3"] {
        let real = fixtures::tx(&format!("shord_{name}"));
        assert_eq!(joint(&real), Some(JointKind::Trade), "{name}");
        assert_eq!(joint_but_for_price(&real), Some(JointKind::Trade), "{name}");
        // Every way to push the same data, and nothing that only holds the letters further on.
        for (script, trade) in [
            ("6a0753484f52440104", true),
            ("6a4c0753484f52440104", true),
            ("6a4d070053484f52440104", true),
            ("6a080053484f52440104", false),
            ("6a0753484f5245", false),
            ("6a", false),
            ("6a4c", false),
            ("0753484f52440104", false),
        ] {
            let mut other = real.clone();
            for o in &mut other.outputs {
                if o.script_pubkey.starts_with("6a") {
                    o.script_pubkey = script.into();
                }
            }
            // The other two show another sign besides: a coin passed on, a price got back.
            let told = trade || ["98415ebb", "82ee13d3"].contains(&name);
            assert_eq!(joint(&other).is_some(), told, "{name} {script}");
        }
    }
    // Both sellers' orders were taken by one buyer: that says nothing about the two.
    let taken = ["e169f337", "962a1c44"].map(|n| fixtures::tx(&format!("shord_{n}")));
    let k = Known {
        addresses: taken
            .iter()
            .flat_map(|t| t.input_addresses())
            .cloned()
            .collect(),
        txs: taken.iter().map(|t| (t.txid.as_str(), t)).collect(),
        ..Known::default()
    };
    assert_eq!(k.addresses.len(), 3);
    assert!(links(&k).is_empty());
}

/// A real two-party round (block 298,332): two equal outputs, and each input's own change.
#[test]
fn a_coinjoin_of_two_joins_nobody() {
    let real = fixtures::tx("coinjoin_two_party");
    assert_eq!(detect_coinjoin(&real), None);
    assert_eq!(joint(&real), Some(JointKind::CoinJoin));

    let of = |outs: &[(usize, u64)]| joint(&tx("t", 0, &[(1, 670_000), (2, 560_000)], outs));
    let round = [(3, 100_000), (4, 569_900), (5, 100_000), (6, 459_900)];
    assert_eq!(of(&round), Some(JointKind::CoinJoin));
    // The whole fee (200) may come off one of them, and not one satoshi more.
    let one_pays = |change| of(&[(3, 100_000), (4, change), (5, 100_000), (6, 460_000)]);
    assert_eq!(one_pays(569_800), Some(JointKind::CoinJoin));
    assert_eq!(one_pays(569_799), None);
    // One change output for both, change no input explains, or both equal ones to one address:
    // an ordinary payment.
    assert_eq!(of(&[(3, 100_000), (5, 100_000), (6, 1_029_800)]), None);
    assert_eq!(
        of(&[(3, 100_000), (4, 561_000), (5, 100_000), (6, 468_800)]),
        None
    );
    assert_eq!(
        of(&[(3, 100_000), (4, 569_900), (3, 100_000), (6, 459_900)]),
        None
    );
    // One of them put in the round amount and the fee, and keeps nothing back.
    assert_eq!(
        joint(&tx(
            "t",
            0,
            &[(1, 100_200), (2, 560_000)],
            &[(3, 100_000), (5, 100_000), (6, 460_000)]
        )),
        Some(JointKind::CoinJoin)
    );
    // One put in the round amount alone: the other paid the whole fee (200), and not one satoshi more.
    let other_pays = |change| {
        let outs = [(3, 100_000), (5, 100_000), (6, change)];
        joint(&tx(
            "t",
            0,
            &[(1, 60_000), (1, 40_000), (2, 560_000)],
            &outs,
        ))
    };
    assert_eq!(other_pays(459_800), Some(JointKind::CoinJoin));
    assert_eq!(other_pays(459_799), None);
}

/// Real deposits that open a trade on Bisq: one of 2020 with the contract's hash (P2WSH), one of
/// 2020 in the older script form (P2SH), and one of 2025 without the hash.
#[test]
fn the_deposit_of_two_traders_joins_nobody() {
    for name in [
        "bisq_deposit_2020_p2wsh",
        "bisq_deposit_2020_p2sh",
        "bisq_deposit_2025",
    ] {
        let real = fixtures::tx(name);
        assert_eq!(joint(&real), Some(JointKind::Deposit), "{name}");
        // An ordinary wallet's lock time or sequence: its owner's own move.
        let mut other = real.clone();
        other.locktime = 800_000;
        assert_eq!(joint(&other), None, "{name}");
        let mut other = real.clone();
        other.inputs[0].sequence = u32::MAX - 2;
        assert_eq!(joint(&other), None, "{name}");
        let mut other = real;
        other.version = 2;
        assert_eq!(joint(&other), None, "{name}");
    }
    // The older form without the hash is any payment to such an address.
    let mut plain = fixtures::tx("bisq_deposit_2020_p2sh");
    plain.outputs.retain(|o| o.script_type.is_spendable());
    assert_eq!(joint(&plain), None);
    // One trader's change may follow, no more.
    let mut more = fixtures::tx("bisq_deposit_2025");
    let change = TxOutput {
        script_type: ScriptType::P2wpkh,
        ..more.outputs[0].clone()
    };
    more.outputs.push(change.clone());
    assert_eq!(joint(&more), Some(JointKind::Deposit));
    more.outputs.push(change);
    assert_eq!(joint(&more), None);
}

/// Two people who bring coins of several addresses each.
#[test]
fn a_coinjoin_of_two_with_several_coins_each_joins_nobody() {
    let of = |outs: &[(usize, u64)]| {
        let ins = [(1, 70_000), (2, 80_000), (7, 300_000)];
        joint(&tx("t", 0, &ins, outs))
    };
    // 150,000 and 300,000 in: 100,000 to each, 49,900 and 199,900 back.
    let round = [(3, 100_000), (4, 49_900), (5, 100_000), (6, 199_900)];
    assert_eq!(of(&round), Some(JointKind::CoinJoin));
    // Change that no sharing out of the coins explains, or both equal ones to one address.
    let no = [(3, 100_000), (4, 69_900), (5, 100_000), (6, 179_900)];
    assert_eq!(of(&no), None);
    let one = [(3, 100_000), (4, 49_900), (3, 100_000), (6, 199_900)];
    assert_eq!(of(&one), None);
}

#[test]
fn emptied_within_the_hour_into_a_quiet_address() {
    let mins = CONNECT_WINDOW_SECS / 60;
    let run = |second: u64, value: u64, quiet: &[usize]| {
        let txs = [
            tx("a", 0, &[(1, 10_200)], &[(3, 10_000)]),
            tx("b", second, &[(2, value + 200)], &[(3, value)]),
        ];
        kinds(&known(&txs, &[1, 2], quiet, &[]))
    };
    assert_eq!(run(mins, 7_000, &[3]), [LinkKind::EmptiedTogether]);
    assert_eq!(run(mins + 1, 7_000, &[3]), [LinkKind::SharedReceiver]);
    // The same amount from both reads as a price.
    assert_eq!(run(5, 10_000, &[3]), [LinkKind::SharedReceiver]);
    // A busy or named address in between says nothing at all.
    assert!(run(5, 7_000, &[]).is_empty());
}

#[test]
fn a_payment_with_change_empties_nothing() {
    let txs = [
        tx("a", 0, &[(1, 30_200)], &[(3, 10_000), (1, 20_000)]),
        tx("b", 5, &[(2, 7_200)], &[(3, 7_000)]),
    ];
    let k = known(&txs, &[1, 2], &[3], &[]);
    assert_eq!(kinds(&k), [LinkKind::SharedReceiver]);
    assert!(
        groups(&k.addresses, &links(&k)).is_empty(),
        "Low joins no group"
    );
}

#[test]
fn a_wave_names_everyone_in_it_once() {
    let txs = [
        tx("a", 0, &[(1, 10_200)], &[(3, 10_000)]),
        tx("b", 5, &[(2, 7_200)], &[(3, 7_000)]),
        tx("c", 6, &[(2, 6_200)], &[(3, 6_000)]),
        tx("d", 9, &[(4, 5_200)], &[(3, 5_000)]),
        tx("e", 500, &[(5, 5_200)], &[(3, 5_000)]),
    ];
    let w = waves(&at(3), &txs);
    assert_eq!(w.len(), 1);
    assert_eq!(
        w[0].from.iter().map(|e| e.from.clone()).collect::<Vec<_>>(),
        [at(1), at(2), at(4)]
    );
}

/// Two strangers can pay one receiver in the same hour by chance: where most of what it was paid
/// came one by one, a pair says nothing.
#[test]
fn a_pair_among_many_single_payers_is_no_wave() {
    let of = |singles: usize| {
        let mut txs = vec![
            tx("a", 0, &[(1, 10_200)], &[(3, 10_000)]),
            tx("b", 5, &[(2, 7_200)], &[(3, 7_000)]),
            // Its own payments with change back do not count as others'.
            tx("own", 7, &[(3, 9_000)], &[(4, 1_000), (3, 7_900)]),
        ];
        txs.extend((0..singles).map(|n| {
            let at = 1_000 + 100 * n as u64;
            tx(
                &format!("s{n}"),
                at,
                &[(4, 9_000)],
                &[(3, 5_000), (4, 3_800)],
            )
        }));
        waves(&at(3), &txs).len()
    };
    assert_eq!((of(0), of(2), of(3)), (1, 1, 0));
}

#[test]
fn only_a_whole_history_shows_an_address_used_to_pass_a_coin_back() {
    let there = tx("a", 0, &[(1, 2_000)], &[(2, 698), (1, 1_100)]);
    let back = tx("b", 0, &[(2, 698)], &[(1, 546)]);
    let txs = [there.clone(), back.clone()];
    let k = known(&txs, &[1, 2], &[], &[2]);
    let l = links(&k);
    assert_eq!(l[0].kind, LinkKind::PassThrough);
    assert_eq!(l[0].txids, ["a", "b"]);
    assert!(l[1].kind == LinkKind::Paid && l[1].both_ways);
    assert_eq!(groups(&k.addresses, &l)[0].1, Confidence::Medium);
    assert_eq!(kinds(&known(&txs, &[1, 2], &[], &[])), [LinkKind::Paid]);
    // A block later it may be a refund.
    let late = [there.clone(), tx("b", 10, &[(2, 698)], &[(1, 546)])];
    assert_eq!(kinds(&known(&late, &[1, 2], &[], &[2])), [LinkKind::Paid]);
    // Anyone else in its history: an address of its own.
    let more = [there, back, tx("c", 50, &[(4, 900)], &[(2, 700)])];
    assert_eq!(kinds(&known(&more, &[1, 2], &[], &[2])), [LinkKind::Paid]);
}

#[test]
fn one_payment_is_a_link_in_money_only() {
    let txs = [tx("a", 0, &[(1, 90_000)], &[(2, 50_000), (1, 39_000)])];
    let k = known(&txs, &[1, 2], &[2], &[]);
    let l = links(&k);
    assert_eq!(l.len(), 1);
    assert!(l[0].kind == LinkKind::Paid && !l[0].both_ways);
    assert_eq!(l[0].payer, Some(at(1)));
    // The other way round, whatever the order of the addresses.
    let back = [tx("b", 0, &[(2, 90_000)], &[(1, 50_000), (2, 39_000)])];
    let l2 = links(&known(&back, &[1, 2], &[1], &[]));
    assert_eq!(l2[0].payer, Some(at(2)));
    assert!(groups(&k.addresses, &l).is_empty());
}

#[test]
fn a_group_is_as_sure_as_its_weakest_needed_link() {
    let txs = [
        tx("a", 0, &[(1, 50_000), (2, 70_000)], &[(6, 119_000)]),
        tx("b", 100, &[(2, 10_200)], &[(3, 10_000)]),
        tx("c", 101, &[(4, 7_200)], &[(3, 7_000)]),
        tx("d", 900, &[(5, 7_200)], &[(3, 7_000)]),
        tx("e", 50, &[(2, 9_000)], &[(4, 3_000), (2, 5_800)]),
    ];
    // Emptied together alone joins nobody; with a payment between the two it does.
    let k = known(&txs[..4], &[1, 2, 4, 5], &[3], &[]);
    let g = groups(&k.addresses, &links(&k));
    assert_eq!(
        g,
        vec![(BTreeSet::from([at(1), at(2)]), Confidence::Medium)]
    );
    let k = known(&txs, &[1, 2, 4, 5], &[3], &[]);
    let g = groups(&k.addresses, &links(&k));
    assert_eq!(
        g,
        vec![(BTreeSet::from([at(1), at(2), at(4)]), Confidence::Medium)]
    );
}

#[test]
fn how_others_were_met() {
    let t = tx(
        "a",
        0,
        &[(1, 50_000), (2, 70_000)],
        &[(3, 100_000), (1, 19_000)],
    );
    assert_eq!(
        counterparties(&at(1), &t),
        BTreeSet::from([(at(2), Met::With), (at(3), Met::PaidBy)])
    );
    assert_eq!(
        counterparties(&at(3), &t),
        BTreeSet::from([(at(1), Met::Payer), (at(2), Met::Payer)])
    );
    assert!(counterparties(&at(4), &t).is_empty());
}

#[test]
fn a_way_leads_through_wallets_nobody_asked_about_but_never_through_a_closed_one() {
    use super::web::{Web, between, events};
    // 0 with 2, 2 with 3, 3 with 1: nothing joins 0 and 1 directly.
    let txs = [
        tx("a", 0, &[(0, 50_000), (2, 60_000)], &[(7, 100_000)]),
        tx("b", 100, &[(2, 50_000), (3, 60_000)], &[(7, 100_000)]),
        tx("c", 200, &[(3, 50_000), (1, 60_000)], &[(7, 100_000)]),
    ];
    let mut web = Web::default();
    for (n, of) in [(0, &txs[..1]), (1, &txs[2..]), (2, &txs[..2])] {
        for e in events(&at(n), of, false) {
            web.add(e);
        }
    }
    let reach = web.reach(&at(0));
    assert_eq!(reach[&at(1)].steps, 3);
    assert_eq!(between(&reach, &at(1)).unwrap(), [at(2), at(3)]);
    assert_eq!(between(&reach, &at(2)).unwrap(), []);
    assert!(!reach.contains_key(&at(7)), "being paid joins nobody");
    web.close(&at(3));
    let reach = web.reach(&at(0));
    assert!(reach.contains_key(&at(3)) && !reach.contains_key(&at(1)));
    assert_eq!(between(&reach, &at(1)), None);
}

/// Two forms of one key's address are one holder's, whichever of them shows the key and
/// whatever else is in the transaction (ADR-0133).
#[test]
fn two_forms_of_one_key_are_joined_by_the_key_alone() {
    const KEY: &str = "02d714a52f5e70b65f8f5a7d787f0f733c8c47ff3b4676393fa49c724e79dca694";
    let linked = |key: &str| {
        let forms = one_key::Key::parse(key).unwrap().bitcoin();
        let mut spend = tx("t", 0, &[(1, 50_000)], &[(3, 49_000)]);
        spend.inputs[0].address = Some(forms[0].clone());
        spend.inputs[0].keys = Some(ct_core::ShownKeys::one(key.into()));
        let txs = [spend];
        let mut k = known(&txs, &[1], &[], &[]);
        k.addresses.extend([forms[0].clone(), forms[3].clone()]);
        let l = links(&k);
        let g = groups(&k.addresses, &l);
        (l, g)
    };
    let (l, g) = linked(KEY);
    assert_eq!(l.len(), 1);
    assert_eq!(
        (l[0].kind, l[0].confidence()),
        (LinkKind::OneKey, Confidence::High)
    );
    assert_eq!(l[0].txids, ["t"]);
    assert_eq!((g.len(), g[0].0.len(), g[0].1), (1, 2, Confidence::High));
    // Emptied together as well: one sign bears out the other.
    let forms = one_key::Key::parse(KEY).unwrap().bitcoin();
    let mut txs = [
        tx("a", 0, &[(1, 10_200)], &[(3, 10_000)]),
        tx("b", 10, &[(2, 7_200)], &[(3, 7_000)]),
    ];
    for (t, form) in txs.iter_mut().zip([&forms[0], &forms[3]]) {
        t.inputs[0].address = Some(form.clone());
        t.inputs[0].keys = Some(ct_core::ShownKeys::one(KEY.into()));
    }
    let mut k = known(&txs, &[], &[3], &[]);
    k.addresses.extend([forms[0].clone(), forms[3].clone()]);
    let both: Vec<_> = links(&k).iter().map(|l| (l.kind, l.confidence())).collect();
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(both.contains(&(LinkKind::EmptiedTogether, Confidence::Medium)));
    // The private key 1 is everybody's.
    let (l, _) = linked("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798");
    assert!(l.is_empty());
}

/// The weekly search with damaged answers found it: amounts near the largest number add up past it.
#[test]
fn amounts_too_large_to_add_up_are_no_fault() {
    const HUGE: u64 = u64::MAX - 1;
    let same_address = [(0, HUGE), (0, HUGE), (1, HUGE)];
    let outs = [(3, HUGE), (3, HUGE), (4, 5)];
    let _ = joint(&tx("a", 0, &same_address, &outs));
    // Four outputs of which two are equal: the sums a round of two is told by.
    let round = [(3, HUGE), (4, HUGE), (5, 7), (6, HUGE - 1)];
    let _ = joint(&tx("b", 0, &[(0, HUGE), (1, HUGE), (2, HUGE)], &round));
}
