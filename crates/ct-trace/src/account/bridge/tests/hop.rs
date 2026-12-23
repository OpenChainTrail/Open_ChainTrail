//! Records without a depositor, paired by amount (Hop, ADR-0031).

use super::*;

// Hop's ether bridge and DAI bridge (one entity), as the `hop-bridge` pack labels them.
const HOP_ETH: &str = "0xb8901acb165ed027e32754e0ffe830802919727f";
const HOP_DAI: &str = "0x3d4cc8a61c7528fd86c55cfe061a78dcba48edd1";
const ROUTER: &str = "0x86350bde995f5f6a174ddef3cd02f22e44764e41";

fn hop_labels() -> MemoryLabels {
    MemoryLabels::new([
        label(HOP_ETH, "Hop Protocol (bridge)"),
        label(HOP_DAI, "Hop Protocol (bridge)"),
    ])
}

/// Hop's record of `amount` of ether, `fee` of it the relayer's: no depositor named.
fn hop_record(amount: u128, fee: u128) -> BridgeDeposit {
    BridgeDeposit {
        index: 362,
        protocol: BridgeProtocol::Hop,
        contract: eth(HOP_ETH),
        relay: None,
        depositor: None,
        recipient: USER.into(),
        token: None,
        remote_token: None,
        amount: amount - fee,
        fee: ct_core::DepositFee {
            stated: (fee > 0).then_some(fee),
            ..Default::default()
        },
        arrival: None,
        to_chain: Some(ct_core::ToChain {
            id: 42170,
            contract: None,
            numbering: Default::default(),
        }),
        withdrawal: None,
        swap: None,
        cctp: None,
        wormhole: None,
    }
}

fn hop_outcome(t: &AccountTx, from: &str, amount: u128) -> BridgeOutcome {
    let native = Asset::native(Chain::Ethereum);
    match_deposit(t, &eth(from), &eth(HOP_ETH), &native, amount, &hop_labels())
}

#[test]
fn a_record_without_a_depositor_is_paired_by_amount() {
    let mut t = tx(vec![hop_record(100, 10)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100)];
    let o = hop_outcome(&t, USER, 100);
    let BridgeOutcome::Recorded {
        deposit, identical, ..
    } = &o
    else {
        panic!("{o:?}")
    };
    assert_eq!((deposit.depositor.as_ref(), *identical), (None, 0));
    // Whoever sent it: a router passing the caller's ether on.
    let mut t = tx(vec![hop_record(100, 0)]);
    t.transfers = vec![ether(USER, ROUTER, 100), ether(ROUTER, HOP_ETH, 100)];
    assert!(matches!(
        hop_outcome(&t, ROUTER, 100),
        BridgeOutcome::Recorded { .. }
    ));
    // The amount still has to be the record's with its fee.
    let mut t = tx(vec![hop_record(100, 10)]);
    t.transfers = vec![ether(USER, HOP_ETH, 90)];
    assert!(matches!(
        hop_outcome(&t, USER, 90),
        BridgeOutcome::NotRecorded { .. }
    ));
}

/// The record of `hop_record`, for `recipient` on chain `chain`.
fn hop_to(amount: u128, recipient: &str, chain: u64) -> BridgeDeposit {
    let mut d = hop_record(amount, 0);
    d.recipient = recipient.into();
    d.to_chain = Some(ct_core::ToChain {
        id: chain,
        contract: None,
        numbering: Default::default(),
    });
    d
}

#[test]
fn two_records_without_a_depositor_are_paired_by_their_amounts() {
    // A batch of two deposits of ether: each transfer is the record of its amount.
    let other = "0x00000000000000000000000000000000000000aa";
    let mut t = tx(vec![hop_to(100, USER, 10), hop_to(50, other, 8453)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 50)];
    for (from, amount, recipient) in [(USER, 100, USER), (other, 50, other)] {
        let o = hop_outcome(&t, from, amount);
        let BridgeOutcome::Recorded {
            deposit, identical, ..
        } = &o
        else {
            panic!("{o:?}")
        };
        assert_eq!((deposit.recipient.as_str(), *identical), (recipient, 0));
    }
    // Two of the same amount saying the same: identical, either is this transfer's.
    let mut t = tx(vec![hop_to(100, USER, 10), hop_to(100, USER, 10)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
    assert!(matches!(
        hop_outcome(&t, other, 100),
        BridgeOutcome::Recorded { identical: 1, .. }
    ));
    // Two of the same amount to different recipients, or to different chains: which one
    // is this transfer's is not known.
    for (b, recipients) in [
        (hop_to(100, other, 10), vec![other, USER]),
        (hop_to(100, USER, 8453), vec![USER]),
    ] {
        let mut t = tx(vec![hop_to(100, USER, 10), b]);
        t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
        assert_eq!(
            hop_outcome(&t, USER, 100),
            BridgeOutcome::Ambiguous {
                recipients: recipients.into_iter().map(String::from).collect()
            }
        );
    }
    // Two fee splits of one amount differ too.
    let mut t = tx(vec![hop_record(100, 10), hop_record(100, 5)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
    assert!(matches!(
        hop_outcome(&t, USER, 100),
        BridgeOutcome::Ambiguous { .. }
    ));
    // So do two asking for different swaps there (ADR-0032), or one for none.
    let ask = |min_out: &str| {
        let mut d = hop_to(100, USER, 10);
        d.swap = Some(ct_core::SwapAsk {
            indexes: None,
            min_out: min_out.into(),
            deadline: "9".into(),
        });
        d
    };
    for b in [ask("6"), hop_to(100, USER, 10)] {
        let mut t = tx(vec![ask("5"), b]);
        t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
        assert_eq!(
            hop_outcome(&t, USER, 100),
            BridgeOutcome::Ambiguous {
                recipients: vec![USER.into()]
            }
        );
    }
    let mut t = tx(vec![ask("5"), ask("5")]);
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
    assert!(matches!(
        hop_outcome(&t, USER, 100),
        BridgeOutcome::Recorded { identical: 1, .. }
    ));
}

#[test]
fn records_without_a_depositor_need_as_many_transfers_of_their_amount() {
    let not = |t: &AccountTx, from: &str| {
        let o = hop_outcome(t, from, 100);
        let BridgeOutcome::NotRecorded { reason } = o else {
            panic!("{o:?}")
        };
        reason
    };
    // Two transfers in, of which the record could be either's.
    let other = "0x00000000000000000000000000000000000000aa";
    let mut t = tx(vec![hop_record(100, 0)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
    let reason = not(&t, USER);
    assert!(
        reason.contains("1 deposit(s)") && reason.contains("2 transfer(s)"),
        "{reason}"
    );
    // One of that amount into another of the bridge's contracts counts too.
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_DAI, 100)];
    assert!(not(&t, USER).contains("2 transfer(s)"));
    // One of another amount into the contract that recorded: it took more than its records.
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 7)];
    assert!(not(&t, USER).contains("not one of each"));
    // Two records of the amount, one transfer.
    let mut t = tx(vec![hop_record(100, 0), hop_to(100, other, 10)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100)];
    let reason = not(&t, USER);
    assert!(
        reason.contains("2 deposit(s)") && reason.contains("1 transfer(s)"),
        "{reason}"
    );
    // The transaction's one transfer in is not this one (the transfer was not read).
    let mut t = tx(vec![hop_record(100, 0)]);
    t.transfers = vec![ether(other, HOP_ETH, 100)];
    assert!(not(&t, USER).contains("not among"));
    // Ether moved by contracts not listed: how many went in is not known.
    let mut t = tx(vec![hop_record(100, 0)]);
    t.transfers = vec![ether(USER, HOP_ETH, 100)];
    t.internal_unlisted = true;
    assert!(not(&t, USER).contains("not known"));
    // A record that names neither the depositor nor the fee is no one's.
    let mut t = tx(vec![hop_record(100, 0)]);
    t.bridge_deposits.as_mut().unwrap()[0].fee.unstated = true;
    t.transfers = vec![ether(USER, HOP_ETH, 100)];
    assert!(not(&t, USER).contains("neither"));
    // Records naming the depositor and records naming none of one amount: not decided.
    let mut named = hop_record(100, 0);
    named.depositor = Some(eth(other));
    let mut t = tx(vec![hop_record(100, 0), named]);
    t.transfers = vec![ether(USER, HOP_ETH, 100), ether(other, HOP_ETH, 100)];
    assert!(not(&t, USER).contains("others that do not"));
    // A token transfer does not count for ether, nor a transfer out of the bridge.
    let mut t = tx(vec![hop_record(100, 0)]);
    let mut dai = ether(other, HOP_ETH, 100);
    dai.asset = pendle();
    t.transfers = vec![ether(USER, HOP_ETH, 100), dai, ether(HOP_ETH, other, 100)];
    assert!(matches!(
        hop_outcome(&t, USER, 100),
        BridgeOutcome::Recorded { .. }
    ));
    // Nor one between its own contracts (ADR-0032): here one of them paid the recording
    // contract from what it held, which then took more than its record.
    t.transfers.push(ether(HOP_DAI, HOP_ETH, 100));
    assert!(not(&t, USER).contains("not one of each"));
}

/// The transfer of `amount` of the bridge's contract `bridge` paid, sent by `from`, read
/// with the Hop labels.
fn hop_into(t: &AccountTx, from: &str, bridge: &str, amount: u128) -> BridgeOutcome {
    let native = Asset::native(Chain::Ethereum);
    match_deposit(t, &eth(from), &eth(bridge), &native, amount, &hop_labels())
}

#[test]
fn a_contract_of_the_bridge_passing_on_what_it_took_is_followed() {
    // The sender's ether into a zap of the bridge (here its DAI bridge), which passes it on
    // to the contract that records it: the sender's transfer is the one paired.
    let other = "0x00000000000000000000000000000000000000aa";
    let mut t = tx(vec![hop_record(100, 0)]);
    t.transfers = vec![ether(USER, HOP_DAI, 100), ether(HOP_DAI, HOP_ETH, 100)];
    assert!(matches!(
        hop_into(&t, USER, HOP_DAI, 100),
        BridgeOutcome::Recorded { .. }
    ));
    // A transfer to itself on the way moves nothing (a router calling itself with the
    // ether), nor does one by the recording contract count as its intake.
    t.transfers.insert(1, ether(HOP_DAI, HOP_DAI, 100));
    assert!(matches!(
        hop_into(&t, USER, HOP_DAI, 100),
        BridgeOutcome::Recorded { .. }
    ));
    let mut u = tx(vec![hop_record(100, 0)]);
    u.transfers = vec![
        ether(USER, HOP_DAI, 100),
        ether(HOP_DAI, other, 100),
        ether(HOP_ETH, HOP_ETH, 100),
    ];
    let o = hop_into(&u, USER, HOP_DAI, 100);
    let BridgeOutcome::NotRecorded { reason } = &o else {
        panic!("{o:?}")
    };
    assert!(reason.contains("received 0"), "{reason}");
    // Paid from what it held, and refilled by the sender later in the transaction: the
    // amounts agree, the order does not.
    let mut u = tx(vec![hop_record(100, 0)]);
    let (mut first, mut then) = (ether(HOP_DAI, HOP_ETH, 100), ether(USER, HOP_DAI, 100));
    (first.index, then.index) = (1, 2);
    u.transfers = vec![then, first];
    let o = hop_into(&u, USER, HOP_DAI, 100);
    let BridgeOutcome::NotRecorded { reason } = &o else {
        panic!("{o:?}")
    };
    assert!(reason.contains("not received before"), "{reason}");
    let not = |t: &AccountTx| {
        let o = hop_into(t, USER, HOP_DAI, 100);
        let BridgeOutcome::NotRecorded { reason } = o else {
            panic!("{o:?}")
        };
        reason
    };
    // It kept the sender's ether and paid the bridge from what it held, or passed on
    // another amount, or split it, or the record's amount reached the recording contract
    // in two parts from outside.
    for (out, why) in [
        (
            vec![ether(HOP_DAI, other, 100), ether(HOP_DAI, HOP_ETH, 100)],
            "did not pass on",
        ),
        (vec![ether(HOP_DAI, HOP_ETH, 90)], "not one of each"),
        (
            vec![ether(HOP_DAI, HOP_ETH, 60), ether(HOP_DAI, HOP_ETH, 40)],
            "not one of each",
        ),
        (
            vec![
                ether(HOP_DAI, other, 100),
                ether(other, HOP_ETH, 60),
                ether(other, HOP_ETH, 40),
            ],
            "not one of each",
        ),
    ] {
        let mut t = tx(vec![hop_record(100, 0)]);
        t.transfers = [vec![ether(USER, HOP_DAI, 100)], out].concat();
        let reason = not(&t);
        assert!(reason.contains(why), "{reason}: {:?}", t.transfers);
    }
    // A contract that made a record of the asset sent some of it on to another of the
    // bridge's contracts.
    let mut t = tx(vec![hop_record(100, 0)]);
    t.transfers = vec![ether(USER, HOP_DAI, 100), ether(HOP_DAI, HOP_ETH, 100)];
    t.bridge_deposits.as_mut().unwrap()[0].contract = eth(HOP_DAI);
    assert!(not(&t).contains("which made a record"), "{}", not(&t));
}

#[test]
fn a_recording_contract_must_receive_its_records_amounts() {
    // Two records of 100 by the ether bridge, two transfers of 100 into the entity from
    // outside, but only one reached the recording contract: the other went into a
    // recording contract of another asset (the DAI bridge, which recorded DAI).
    let other = "0x00000000000000000000000000000000000000aa";
    let mut dai = hop_to(7, other, 100);
    dai.contract = eth(HOP_DAI);
    dai.token = Some(eth(PENDLE));
    let mut t = tx(vec![hop_to(100, USER, 10), hop_to(100, USER, 10), dai]);
    let mut pendle_in = ether(other, HOP_DAI, 7);
    pendle_in.asset = pendle();
    t.transfers = vec![
        ether(USER, HOP_ETH, 100),
        ether(other, HOP_DAI, 100),
        pendle_in,
    ];
    let o = hop_outcome(&t, USER, 100);
    let BridgeOutcome::NotRecorded { reason } = &o else {
        panic!("{o:?}")
    };
    assert!(
        reason.contains("made 2 record(s)") && reason.contains("received 1"),
        "{reason}"
    );
}
