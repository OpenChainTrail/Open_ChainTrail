//! What a trace from several payments may read (ADR-0178).

use super::*;
use ct_trace::Direction;

/// Each payment after the first adds to what the trace may read, unless a limit is set.
#[tokio::test]
async fn a_bitcoin_trace_from_several_payments_may_read_more() {
    use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
    let paid = |n: u8| {
        tx(
            &txid(n.into()),
            100,
            &[(&txid(900 + u32::from(n)), 0, &addr(n), 100_010_000)],
            &[(&addr(n + 1), 100_000_000)],
        )
    };
    let s = AppService::with_provider(
        Box::new(MemoryBitcoin::new([paid(1), paid(3), paid(5)])),
        ServiceConfig::default(),
        None,
    )
    .unwrap();
    let request = |more: &[u8], max_txs: Option<u32>| TraceRequest {
        txid: txid(1),
        vout: Some(0),
        to: None,
        more: more
            .iter()
            .map(|n| TraceStart {
                txid: txid((*n).into()),
                vout: Some(0),
                to: None,
            })
            .collect(),
        direction: Direction::Forward,
        max_hops: None,
        max_txs,
        min_sats: None,
        check_addresses: Some(false),
        share_sats: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
        past_start: false,
    };
    let further = ct_trace::TXS_PER_FURTHER_START;
    for (more, set, read) in [
        (&[][..], None, 100),
        (&[3], None, 100 + further),
        (&[3, 5], None, 100 + 2 * further),
        (&[3, 5], Some(100), 100),
    ] {
        let v = s.btc_trace(request(more, set), &mut |_| {}).await.unwrap();
        assert_eq!(v.report.config.max_txs, read, "{more:?} {set:?}");
    }
}

/// On the account chains it is each further address paid: a second payment to the same address
/// has the same history.
#[tokio::test]
async fn an_account_trace_from_payments_to_several_addresses_may_read_more() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let paid = |n: u32, from: u16, to: u16| {
        let ten = 10u128.pow(19);
        atx(
            n,
            100 + u64::from(n),
            0,
            &eth(from),
            0,
            &[(eth(from), eth(to), ether(), ten)],
        )
    };
    let s = service().with_account_provider(Box::new(MemoryAccount::new([
        paid(1, 1, 2),
        paid(2, 3, 4),
        paid(3, 5, 2),
    ])));
    let request = |more: &[(u32, u16)], max_addresses: Option<u32>| AccountTraceRequest {
        chain: Chain::Ethereum,
        hash: hash(1),
        to: eth(2).to_string(),
        token: None,
        more: more
            .iter()
            .map(|(n, to)| AccountTraceStart {
                hash: hash(*n),
                to: eth(*to).to_string().to_uppercase().replace("0X", "0x"),
                share_units: None,
                mixed_in: None,
            })
            .collect(),
        direction: Direction::Forward,
        max_hops: None,
        max_addresses,
        max_history: None,
        min_units: None,
        rule: None,
        check_addresses: Some(false),
        share_units: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
    };
    let further = ct_trace::account::ADDRESSES_PER_FURTHER_START;
    for (more, set, read) in [
        (&[][..], None, 60),
        (&[(3, 2)], None, 60),
        (&[(2, 4)], None, 60 + further),
        (&[(2, 4), (3, 2)], None, 60 + further),
        (&[(2, 4)], Some(60), 60),
    ] {
        let v = s
            .account_trace(request(more, set), &mut |_| {})
            .await
            .unwrap();
        assert_eq!(v.report.config.max_addresses, read, "{more:?} {set:?}");
    }
}
