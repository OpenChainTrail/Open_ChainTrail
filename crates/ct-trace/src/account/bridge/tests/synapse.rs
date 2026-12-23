//! Ether a bridge wrapped, paired with its record of WETH (Synapse, ADR-0032).

use super::*;
use crate::account::report::Wrap;

// Synapse's bridge and zap (one entity), as the `synapse-bridge` pack labels them, and
// WETH9.
const SYN_BRIDGE: &str = "0x2796317b0ff8538f253012862c06787adfb8ceb6";

const SYN_ZAP: &str = "0x6571d6be3d8460cf5f7d6711cd9961860029d85f";

fn synapse_labels() -> MemoryLabels {
    MemoryLabels::new([
        label(SYN_BRIDGE, "Synapse (bridge)"),
        label(SYN_ZAP, "Synapse (bridge)"),
    ])
}

/// Synapse's record of `amount` of WETH for the user on chain 42161.
fn synapse_weth(amount: u128) -> BridgeDeposit {
    BridgeDeposit {
        index: 177,
        protocol: BridgeProtocol::Synapse,
        contract: eth(SYN_BRIDGE),
        relay: None,
        depositor: None,
        recipient: USER.into(),
        token: Some(eth(WETH)),
        remote_token: None,
        amount,
        fee: Default::default(),
        arrival: None,
        to_chain: Some(ct_core::ToChain {
            id: 42161,
            contract: None,
            numbering: Default::default(),
        }),
        withdrawal: None,
        swap: None,
        cctp: None,
        wormhole: None,
    }
}

/// The zap's `depositETH`: the user's ether into the zap, the zap's into WETH9, WETH9's
/// `Deposit` crediting the zap, the record, and the bridge's pull of WETH from the zap.
fn zap_deposit(amount: u128) -> AccountTx {
    let mut t = tx(vec![synapse_weth(amount)]);
    t.transfers = vec![
        ether(USER, SYN_ZAP, amount),
        ether(SYN_ZAP, WETH, amount),
        weth(WETH, SYN_ZAP, amount, 176),
        weth(SYN_ZAP, SYN_BRIDGE, amount, 178),
    ];
    t
}

fn zap_outcome(t: &AccountTx, amount: u128) -> BridgeOutcome {
    let native = Asset::native(Chain::Ethereum);
    match_deposit(
        t,
        &eth(USER),
        &eth(SYN_ZAP),
        &native,
        amount,
        &synapse_labels(),
    )
}

fn zap_refused(t: &AccountTx) -> String {
    let o = zap_outcome(t, 100);
    let BridgeOutcome::NotRecorded { reason } = o else {
        panic!("{o:?}")
    };
    reason
}

#[test]
fn ether_a_bridge_wrapped_is_paired_with_its_record_of_weth() {
    let t = zap_deposit(100);
    let o = zap_outcome(&t, 100);
    let BridgeOutcome::Recorded { deposit, wrap, .. } = &o else {
        panic!("{o:?}")
    };
    assert_eq!(**deposit, synapse_weth(100));
    assert_eq!(
        wrap.as_deref(),
        Some(&Wrap {
            weth: eth(WETH),
            index: 176,
            credited: eth(SYN_ZAP),
            others: 0,
            returned: None,
            message_fee: None,
        })
    );
    // Another amount is not this record's.
    assert!(matches!(
        zap_outcome(&t, 99),
        BridgeOutcome::NotRecorded { .. }
    ));
    // WETH sent in directly is paired without a wrap.
    let mut t = tx(vec![synapse_weth(100)]);
    t.transfers = vec![
        weth(USER, SYN_ZAP, 100, 10),
        weth(SYN_ZAP, SYN_BRIDGE, 100, 12),
    ];
    let o = match_deposit(
        &t,
        &eth(USER),
        &eth(SYN_ZAP),
        &Asset::token(Chain::Ethereum, eth(WETH), "WETH", 18),
        100,
        &synapse_labels(),
    );
    assert!(
        matches!(o, BridgeOutcome::Recorded { wrap: None, .. }),
        "{o:?}"
    );
}

#[test]
fn ether_is_paired_with_weth_only_when_every_step_is_seen() {
    let other = "0x00000000000000000000000000000000000000aa";
    // Ether moved by contracts not listed.
    let mut t = zap_deposit(100);
    t.internal_unlisted = true;
    assert!(zap_refused(&t).contains("not known"));
    // No wrap: the zap paid the bridge WETH it held.
    let mut t = zap_deposit(100);
    t.transfers.remove(2);
    assert!(zap_refused(&t).contains("0 wrap(s)"));
    // Two ether transfers of the amount in, one wrap.
    let mut t = zap_deposit(100);
    t.transfers.push(ether(other, SYN_ZAP, 100));
    assert!(zap_refused(&t).contains("1 wrap(s)"));
    // The wrap's ether not paid by the contract it credited.
    let mut t = zap_deposit(100);
    t.transfers[1] = ether(other, WETH, 100);
    let reason = zap_refused(&t);
    assert!(reason.contains("paid the WETH contract 0"), "{reason}");
    // The zap kept the sender's ether (and paid WETH9 from what it held).
    let mut t = zap_deposit(100);
    t.transfers.push(ether(SYN_ZAP, other, 100));
    assert!(zap_refused(&t).contains("did not pass on"));
    // A transfer of WETH of the amount into the bridge from outside besides the wrap.
    let mut t = zap_deposit(100);
    t.transfers.push(weth(other, SYN_BRIDGE, 100, 190));
    let reason = zap_refused(&t);
    assert!(
        reason.contains("1 deposit(s)") && reason.contains("2 transfer(s)"),
        "{reason}"
    );
    // The sender's transfer is not among the ether into the bridge.
    let mut t = zap_deposit(100);
    t.transfers[0] = ether(other, SYN_ZAP, 100);
    assert!(zap_refused(&t).contains("not among"));
    // A record of WETH that names a depositor is not paired with ether.
    let mut t = zap_deposit(100);
    t.bridge_deposits.as_mut().unwrap()[0].depositor = Some(eth(USER));
    assert!(matches!(
        zap_outcome(&t, 100),
        BridgeOutcome::NotRecorded { .. }
    ));
}

#[test]
fn a_contract_that_records_does_not_wrap_ether_it_held() {
    // The bridge wraps ether it held before the transaction and records WETH, while the
    // zap sends the sender's ether elsewhere: the counts agree (one ether transfer in, one
    // wrap), but the bridge made no record of ether, so it is held to pass on what it
    // took of ether, and it took none.
    let other = "0x00000000000000000000000000000000000000aa";
    let mut t = tx(vec![synapse_weth(100)]);
    t.transfers = vec![
        ether(USER, SYN_ZAP, 100),
        ether(SYN_ZAP, other, 100),
        ether(SYN_BRIDGE, WETH, 100),
        weth(WETH, SYN_BRIDGE, 100, 176),
    ];
    let reason = zap_refused(&t);
    assert!(
        reason.contains(SYN_BRIDGE) && reason.contains("did not pass on"),
        "{reason}"
    );
}

#[test]
fn a_contract_that_records_ether_does_not_wrap_the_traced_ether() {
    // The bridge records ether of another amount as well as WETH, and is credited the wrap
    // it paid for; the zap sent the traced ether elsewhere, so the wrap was paid from a
    // balance the bridge held. As a recording contract of ether the bridge is not held to
    // pass ether on, so a contract credited a wrap may make no record of ether.
    let (other, third) = (
        "0x00000000000000000000000000000000000000aa",
        "0x00000000000000000000000000000000000000bb",
    );
    let mut of_ether = synapse_weth(7);
    (of_ether.index, of_ether.token) = (175, None);
    let mut t = tx(vec![synapse_weth(100), of_ether]);
    t.transfers = vec![
        ether(USER, SYN_ZAP, 100),
        ether(SYN_ZAP, other, 100),
        ether(third, SYN_BRIDGE, 7),
        ether(SYN_BRIDGE, WETH, 100),
        weth(WETH, SYN_BRIDGE, 100, 176),
    ];
    let reason = zap_refused(&t);
    assert!(
        reason.contains(SYN_BRIDGE) && reason.contains("also recorded"),
        "{reason}"
    );
    // Into the bridge itself, its records of ether account for what it received.
    t.transfers[0] = ether(USER, SYN_BRIDGE, 100);
    t.transfers[1] = ether(SYN_BRIDGE, other, 100);
    let native = Asset::native(Chain::Ethereum);
    let o = match_deposit(
        &t,
        &eth(USER),
        &eth(SYN_BRIDGE),
        &native,
        100,
        &synapse_labels(),
    );
    let BridgeOutcome::NotRecorded { reason } = o else {
        panic!("{o:?}")
    };
    assert!(reason.contains(SYN_BRIDGE), "{reason}");
}

#[test]
fn two_wraps_of_one_amount_pair_two_records() {
    let other = "0x00000000000000000000000000000000000000aa";
    let mut t = zap_deposit(100);
    let mut second = synapse_weth(100);
    second.index = 181;
    t.bridge_deposits.as_mut().unwrap().push(second);
    t.transfers.extend([
        ether(other, SYN_ZAP, 100),
        ether(SYN_ZAP, WETH, 100),
        weth(WETH, SYN_ZAP, 100, 180),
        weth(SYN_ZAP, SYN_BRIDGE, 100, 182),
    ]);
    let o = zap_outcome(&t, 100);
    let BridgeOutcome::Recorded {
        identical, wrap, ..
    } = &o
    else {
        panic!("{o:?}")
    };
    assert_eq!((*identical, wrap.as_ref().map(|w| w.others)), (1, Some(1)));
    // Saying different things: which is this ether's is not known.
    t.bridge_deposits.as_mut().unwrap()[1].recipient = other.into();
    assert!(matches!(
        zap_outcome(&t, 100),
        BridgeOutcome::Ambiguous { .. }
    ));
}

#[test]
fn records_of_another_asset_say_so() {
    // Stablecoins turned into Synapse's nUSD before the deposit: the record is of nUSD.
    let mut d = synapse_weth(95);
    d.token = Some(eth(PENDLE));
    let mut t = tx(vec![d]);
    t.transfers = vec![ether(USER, SYN_ZAP, 100)];
    assert!(zap_refused(&t).contains("another asset"));
}
