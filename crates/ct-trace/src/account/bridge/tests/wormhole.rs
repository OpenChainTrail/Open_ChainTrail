//! Wormhole's token bridge (ADR-0033).

use super::*;
use crate::account::report::Wrap;

// Wormhole's token bridge and core (one entity), as the `wormhole` pack labels them.
const WH_BRIDGE: &str = "0x3ee18b2214aff97000d974cf647e7c347e8fa585";
const WH_CORE: &str = "0x98f3c9e6e3face36baad05fe09d375ef1464288b";
const UNIT: u128 = 10_000_000_000;

fn wormhole_labels() -> MemoryLabels {
    MemoryLabels::new([label(WH_BRIDGE, "Wormhole"), label(WH_CORE, "Wormhole")])
}

/// The token bridge's record of `amount` of `token` (with its `fee`), naming `depositor`
/// (a `TransferWithPayload`) or none (a `Transfer`); the core's message fee `message_fee`.
fn wh_record(
    token: &str,
    amount: u128,
    fee: u128,
    depositor: Option<&str>,
    message_fee: Option<u128>,
) -> BridgeDeposit {
    BridgeDeposit {
        index: 40,
        protocol: if depositor.is_some() {
            BridgeProtocol::WormholeWithPayload
        } else {
            BridgeProtocol::Wormhole
        },
        contract: eth(WH_BRIDGE),
        relay: Some(eth(WH_CORE)),
        depositor: depositor.map(eth),
        recipient: format!("0x{:0>64}", &USER[2..]),
        token: Some(eth(token)),
        remote_token: None,
        amount,
        fee: ct_core::DepositFee {
            stated: (fee > 0).then_some(fee),
            ..Default::default()
        },
        arrival: None,
        to_chain: Some(ct_core::ToChain {
            id: 23,
            contract: None,
            numbering: ct_core::ChainNumbering::Wormhole,
        }),
        withdrawal: None,
        swap: None,
        cctp: None,
        wormhole: Some(ct_core::WormholeMessage {
            sequence: 7,
            amount: amount / UNIT,
            fee: fee / UNIT,
            decimals: 18,
            origin: None,
            payload: depositor.map(|_| ct_core::WormholePayload {
                len: 1,
                keccak: "0x00".into(),
            }),
            message_fee,
        }),
    }
}

fn pendle_moved(from: &str, to: &str, amount: u128, index: u32) -> ct_core::Transfer {
    let mut t = ether(from, to, amount);
    t.asset = pendle();
    t.kind = ct_core::TransferKind::Token;
    t.index = index;
    t
}

fn wh_outcome(t: &AccountTx, from: &str, asset: &Asset, amount: u128) -> BridgeOutcome {
    match_deposit(
        t,
        &eth(from),
        &eth(WH_BRIDGE),
        asset,
        amount,
        &wormhole_labels(),
    )
}

fn wh_refused(t: &AccountTx, from: &str, asset: &Asset, amount: u128) -> String {
    let o = wh_outcome(t, from, asset, amount);
    let BridgeOutcome::NotRecorded { reason } = o else {
        panic!("{o:?}")
    };
    reason
}

#[test]
fn a_wormhole_transfer_of_a_token_is_paired_by_amount() {
    let k = 5 * UNIT;
    let mut t = tx(vec![wh_record(PENDLE, 4 * UNIT, UNIT, None, Some(0))]);
    t.transfers = vec![pendle_moved(USER, WH_BRIDGE, k, 3)];
    let o = wh_outcome(&t, USER, &pendle(), k);
    assert!(
        matches!(
            o,
            BridgeOutcome::Recorded {
                identical: 0,
                wrap: None,
                ..
            }
        ),
        "{o:?}"
    );
    // A Wormhole-wrapped token: pulled, then burned by the bridge.
    t.transfers.push(pendle_moved(WH_BRIDGE, ZERO, k, 4));
    assert!(matches!(
        wh_outcome(&t, USER, &pendle(), k),
        BridgeOutcome::Recorded { .. }
    ));
    // Another transfer of the amount into the bridge: which paid the record is not shown.
    t.transfers.push(pendle_moved(ZERO_ONE, WH_BRIDGE, k, 5));
    assert!(wh_refused(&t, USER, &pendle(), k).contains("2 transfer(s)"));
}

const ZERO: &str = "0x0000000000000000000000000000000000000000";
const ZERO_ONE: &str = "0x0000000000000000000000000000000000000001";

#[test]
fn a_wormhole_record_naming_its_caller_needs_as_many_of_its_transfers() {
    let k = 5 * UNIT;
    let mut t = tx(vec![wh_record(PENDLE, k, 0, Some(USER), Some(0))]);
    t.transfers = vec![pendle_moved(USER, WH_BRIDGE, k, 3)];
    assert!(matches!(
        wh_outcome(&t, USER, &pendle(), k),
        BridgeOutcome::Recorded { .. }
    ));
    // Naming another caller (a router that called the bridge): not this sender's.
    let mut other = t.clone();
    other.bridge_deposits.as_mut().unwrap()[0].depositor = Some(eth(ZERO_ONE));
    assert!(wh_refused(&other, USER, &pendle(), k).contains("none of"));
    // Not by the alias Arbitrum and OP Stack chains give an Ethereum contract.
    let alias = ct_core::l1_to_l2_alias(&eth(USER)).unwrap();
    other.bridge_deposits.as_mut().unwrap()[0].depositor = Some(eth(&alias));
    assert!(wh_refused(&other, USER, &pendle(), k).contains("none of"));
    // Two transfers of the amount by the sender, one record naming it.
    t.transfers.push(pendle_moved(USER, WH_BRIDGE, k, 6));
    let reason = wh_refused(&t, USER, &pendle(), k);
    assert!(
        reason.contains("1 deposit(s)") && reason.contains("2 transfer(s)"),
        "{reason}"
    );
    // A record naming the sender and one naming none, of one amount: not decided.
    let mut t = tx(vec![
        wh_record(PENDLE, k, 0, Some(USER), Some(0)),
        wh_record(PENDLE, k, 0, None, Some(0)),
    ]);
    t.transfers = vec![
        pendle_moved(USER, WH_BRIDGE, k, 3),
        pendle_moved(ZERO_ONE, WH_BRIDGE, k, 6),
    ];
    assert!(wh_refused(&t, USER, &pendle(), k).contains("others that do not"));
}

/// `wrapAndTransferETH` paid `k` wei by `from`, with the core's fee `f`: the call's ether
/// in, the part below Wormhole's units back, the rest into WETH9, the fee to the core,
/// WETH9's `Deposit` crediting the bridge at log `log`, and the record (`fee` of it the
/// relayer's).
fn wh_ether(from: &str, k: u128, f: u128, fee: u128, log: u32) -> AccountTx {
    let r = (k - f) % UNIT;
    let w = k - f - r;
    let mut t = tx(vec![wh_record(WETH, w - fee, fee, None, Some(f))]);
    t.transfers = vec![ether(from, WH_BRIDGE, k)];
    if r > 0 {
        t.transfers.push(ether(WH_BRIDGE, from, r));
    }
    t.transfers.push(ether(WH_BRIDGE, WETH, w));
    if f > 0 {
        t.transfers.push(ether(WH_BRIDGE, WH_CORE, f));
    }
    t.transfers.push(weth(WETH, WH_BRIDGE, w, log));
    t
}

fn native() -> Asset {
    Asset::native(Chain::Ethereum)
}

#[test]
fn ether_wormhole_wrapped_is_paired_by_its_split() {
    let k = 3 * UNIT + 7;
    let t = wh_ether(USER, k, 0, UNIT, 41);
    let o = wh_outcome(&t, USER, &native(), k);
    let BridgeOutcome::Recorded { deposit, wrap, .. } = &o else {
        panic!("{o:?}")
    };
    assert_eq!(deposit.amount, 2 * UNIT);
    assert_eq!(
        wrap.as_deref(),
        Some(&Wrap {
            weth: eth(WETH),
            index: 41,
            credited: eth(WH_BRIDGE),
            others: 0,
            returned: Some(7),
            message_fee: None,
        })
    );
    // Whatever the order the moves are listed in.
    let mut shuffled = t.clone();
    shuffled.transfers.reverse();
    assert_eq!(wh_outcome(&shuffled, USER, &native(), k), o);
    // No part to send back, and a message fee paid on to the core.
    let f = 1000;
    let t = wh_ether(USER, 3 * UNIT + f, f, 0, 41);
    let o = wh_outcome(&t, USER, &native(), 3 * UNIT + f);
    let BridgeOutcome::Recorded { wrap: Some(w), .. } = &o else {
        panic!("{o:?}")
    };
    assert_eq!((w.returned, w.message_fee), (None, Some(f)));
}

#[test]
fn ether_wormhole_did_not_split_as_its_code_does_is_not_paired() {
    let k = 3 * UNIT + 7;
    let refused = |t: &AccountTx| wh_refused(t, USER, &native(), k);
    // The part below its units not sent back, or sent to another.
    let mut t = wh_ether(USER, k, 0, 0, 41);
    t.transfers.remove(1);
    assert!(refused(&t).contains("not those its code makes"));
    t.transfers.push(ether(WH_BRIDGE, ZERO_ONE, 7));
    assert!(refused(&t).contains("not those its code makes"));
    // Ether sent to the bridge that it did not wrap (its `receive`).
    let mut t = wh_ether(USER, k, 0, 0, 41);
    t.transfers.push(ether(ZERO_ONE, WH_BRIDGE, 5 * UNIT));
    assert!(refused(&t).contains("not those its code makes"));
    // WETH did not credit the bridge the wrap.
    let mut t = wh_ether(USER, k, 0, 0, 41);
    t.transfers.pop();
    assert!(refused(&t).contains("credited 0 wrap(s)"));
    // The core's fee not read the same before and after the block.
    let mut t = wh_ether(USER, k, 0, 0, 41);
    t.bridge_deposits.as_mut().unwrap()[0]
        .wormhole
        .as_mut()
        .unwrap()
        .message_fee = None;
    assert!(refused(&t).contains("message fee"));
    // Ether moved by contracts not listed.
    let mut t = wh_ether(USER, k, 0, 0, 41);
    t.internal_unlisted = true;
    assert!(refused(&t).contains("not known"));
    // A record of another amount of WETH.
    let mut t = wh_ether(USER, k, 0, 0, 41);
    t.bridge_deposits.as_mut().unwrap()[0].amount = UNIT;
    assert!(refused(&t).contains("none of its records"));
}

#[test]
fn ether_wormhole_transfer_not_in_the_transaction_is_not_paired() {
    // Another payer's wrap and record: a transfer of the sender's that the transaction read
    // does not hold is paired with nothing, whatever its amount (none panics).
    let t = wh_ether(ZERO_ONE, UNIT, 0, 0, 41);
    for k in [UNIT, 5, 2 * UNIT + 3] {
        assert!(
            wh_refused(&t, USER, &native(), k).contains("not among"),
            "{k}"
        );
    }
    let t = wh_ether(ZERO_ONE, UNIT + 1000, 1000, 0, 41);
    for k in [1000, UNIT, 5] {
        assert!(
            wh_refused(&t, USER, &native(), k).contains("not among"),
            "{k}"
        );
    }
}

#[test]
fn ether_of_the_message_fee_alone_is_not_a_deposit() {
    let f = 1000;
    let k = 5 * UNIT;
    let mut t = tx(vec![wh_record(PENDLE, k, 0, None, Some(f))]);
    t.transfers = vec![
        ether(USER, WH_BRIDGE, f),
        ether(WH_BRIDGE, WH_CORE, f),
        pendle_moved(USER, WH_BRIDGE, k, 3),
    ];
    assert!(wh_refused(&t, USER, &native(), f).contains("is the message fee"));
    // And the token is paired as ever.
    assert!(matches!(
        wh_outcome(&t, USER, &pendle(), k),
        BridgeOutcome::Recorded { .. }
    ));
}

#[test]
fn ether_wormhole_wrapped_for_a_named_caller() {
    let k = 3 * UNIT + 7;
    let mut t = wh_ether(USER, k, 0, 0, 41);
    let d = &mut t.bridge_deposits.as_mut().unwrap()[0];
    d.depositor = Some(eth(USER));
    d.protocol = BridgeProtocol::WormholeWithPayload;
    assert!(matches!(
        wh_outcome(&t, USER, &native(), k),
        BridgeOutcome::Recorded { .. }
    ));
    t.bridge_deposits.as_mut().unwrap()[0].depositor = Some(eth(ZERO_ONE));
    assert!(wh_refused(&t, USER, &native(), k).contains("naming this sender"));
}

#[test]
fn identical_wormhole_records_differ_only_in_sequence() {
    let k = 3 * UNIT;
    let mut t = wh_ether(USER, k, 0, 0, 41);
    let second = wh_ether(ZERO_ONE, k, 0, 0, 45);
    let mut d = second.bridge_deposits.clone().unwrap().remove(0);
    d.index = 46;
    d.wormhole.as_mut().unwrap().sequence = 8;
    t.bridge_deposits.as_mut().unwrap().push(d);
    t.transfers.extend(second.transfers);
    let o = wh_outcome(&t, USER, &native(), k);
    let BridgeOutcome::Recorded {
        identical, wrap, ..
    } = &o
    else {
        panic!("{o:?}")
    };
    assert_eq!((*identical, wrap.as_ref().map(|w| w.others)), (1, Some(1)));
}
