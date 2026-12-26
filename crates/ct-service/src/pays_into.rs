//! Where a forward Tron, Ethereum or Bitcoin trace ended at a busy wallet no label names, and
//! that wallet's own payments went to wallets one exchange lists as its own (ADR-0100 and its
//! addenda, TRACING.md §4.7).
//!
//! The rule is `ct_heuristics::pays_into`. One page is read for it, the first page of the
//! wallet's history of the asset that reached it, through the trace's reader (and its cache):
//! it is not among the facts the result rests on, so it is not kept in the trace's record and
//! "Verify facts" does not check it. The note is said beside the trace: no lead, no amount
//! and no end changes, and the end keeps its name, "Likely service (busy wallet)".
//!
//! On Bitcoin the page is the newest one of the address's history (what the source gives
//! first), a payment is an output of a transaction that spends from the address to an address
//! that transaction does not spend from, and only wallets an exchange publishes itself count
//! ([`published`]): the third-party wallet sets hold customers' deposit addresses too.

use ct_core::{Address, Chain, Claim, Transfer, UtxoTx};
use ct_heuristics::pays_into::{
    PAYS_INTO_CONFIDENCE, PAYS_INTO_HEURISTIC, PaymentOut, WalletLabel, listed_wallet_of, pays_into,
};
use ct_labels::{Basis, LabelIndex};
use ct_providers::{AccountProvider, BitcoinProvider};
use ct_trace::TraceReport;
use ct_trace::account::AccountTraceReport;
use ct_trace::rules::{PAYS_INTO_MAX_READS, PAYS_INTO_MIN_SHARE_PERCENT};

use crate::views::{AssetView, PaysIntoView, SwapVaultView};

/// The heuristic of the end the note is said at.
const BUSY_WALLET_HEURISTIC: &str = "service.busy_wallet";

/// The chains the rule was measured on (ADR-0100 and its addendum): on any other nothing is
/// read or said.
fn measured(chain: Chain) -> bool {
    matches!(chain, Chain::Tron | Chain::Ethereum)
}

/// Whether the first page of a busy wallet's history of `asset` is read for the note. On
/// Ethereum a token's only: a page of a busy wallet's ether history (and of WETH, which is
/// read from ether moves) asks the node about every transaction on it, minutes of requests
/// that a note which decides nothing is not worth.
fn page_is_read(chain: Chain, asset: &ct_core::Asset) -> bool {
    match chain {
        Chain::Ethereum => {
            let weth = ct_providers::Network::of(chain).and_then(|n| n.weth9);
            asset
                .contract
                .as_ref()
                .is_some_and(|c| weth.is_none_or(|w| !w.eq_ignore_ascii_case(c.as_str())))
        }
        _ => true,
    }
}

fn is_busy_end(claim: &Claim) -> bool {
    matches!(claim, Claim::Inference { heuristic, .. } if heuristic == BUSY_WALLET_HEURISTIC)
}

/// The exchange that lists `address` as its own wallet, by every label the index has for it.
fn listed(labels: &LabelIndex, address: &Address) -> Option<String> {
    let all = labels.all(address);
    let seen: Vec<WalletLabel<'_>> = all
        .iter()
        .map(|l| WalletLabel {
            entity: &l.entity,
            category: l.category,
            confidence: l.confidence,
            role: l.role.as_deref(),
        })
        .collect();
    listed_wallet_of(&seen).map(str::to_string)
}

/// As [`listed`], by the labels of packs the exchange publishes itself only.
fn published(labels: &LabelIndex, address: &Address) -> Option<String> {
    let all = labels.all(address);
    let seen: Vec<WalletLabel<'_>> = all
        .iter()
        .filter(|l| l.basis == Some(Basis::EntityPublished))
        .map(|l| WalletLabel {
            entity: &l.entity,
            category: l.category,
            confidence: l.confidence,
            role: l.role.as_deref(),
        })
        .collect();
    listed_wallet_of(&seen).map(str::to_string)
}

/// The busy ends to look at: each address once, the largest first, those that hold at least
/// [`PAYS_INTO_MIN_SHARE_PERCENT`] of the traced amount, at most [`PAYS_INTO_MAX_READS`].
/// Each with the indexes of its leads and the asset of the largest.
fn candidates(report: &AccountTraceReport) -> Vec<(Address, Vec<u32>, usize)> {
    let mut by: Vec<(Address, Vec<u32>, u128, usize)> = Vec::new();
    for (i, l) in report.leads.iter().enumerate() {
        let Some(a) = &l.address else { continue };
        if !is_busy_end(&l.claim) {
            continue;
        }
        match by.iter_mut().find(|c| &c.0 == a) {
            Some(c) => {
                c.1.push(i as u32);
                c.2 = c.2.saturating_add(l.seed_equivalent);
                if l.seed_equivalent > report.leads[c.3].seed_equivalent {
                    c.3 = i;
                }
            }
            None => by.push((a.clone(), vec![i as u32], l.seed_equivalent, i)),
        }
    }
    by.retain(|c| {
        c.2.saturating_mul(100)
            >= u128::from(PAYS_INTO_MIN_SHARE_PERCENT).saturating_mul(report.seed_amount)
    });
    by.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    by.truncate(PAYS_INTO_MAX_READS);
    by.into_iter().map(|c| (c.0, c.1, c.3)).collect()
}

/// The note for one wallet from the first page of its history; `more`: the history goes on
/// after the page.
pub(crate) fn on_page(
    labels: &LabelIndex,
    wallet: &Address,
    asset: &ct_core::Asset,
    transfers: &[Transfer],
    more: bool,
    as_of: Option<u64>,
    leads: Vec<u32>,
) -> Option<PaysIntoView> {
    let paid: Vec<(&Transfer, String, Option<String>)> = transfers
        .iter()
        .filter(|t| &t.from == wallet && &t.to != wallet && t.asset.contract == asset.contract)
        .filter(|t| as_of.is_none_or(|h| t.block_height <= h))
        .map(|t| (t, t.to.to_string(), listed(labels, &t.to)))
        .collect();
    let out: Vec<PaymentOut<'_>> = paid
        .iter()
        .map(|(t, to, listed)| PaymentOut {
            amount: t.amount.raw,
            to,
            listed: listed.as_deref(),
        })
        .collect();
    let found = pays_into(&out)?;
    let times = || paid.iter().filter(|p| p.0.amount.raw > 0).map(|p| p.0.time);
    let symbol = &asset.symbol;
    let evidence = vec![
        format!(
            "of the first {} payments of {symbol} this address made, {} went to {} {} {} lists as its own",
            found.payments,
            found.payments_to,
            found.wallets,
            if found.wallets == 1 { "wallet" } else { "wallets" },
            found.entity
        ),
        format!(
            "a deposit address {0} gave a customer forwards what it receives to {0}'s wallets, and so does a wallet of {0}'s own",
            found.entity
        ),
        format!(
            "a person who forwards everything to their own account at {} looks the same, and the ledger does not say whose account it is: only {} can",
            found.entity, found.entity
        ),
        "payments the address received say nothing here: an exchange's customers are paid from its wallets too".into(),
        "this note changes no amount and no end".into(),
    ];
    Some(PaysIntoView {
        address: wallet.to_string(),
        entity: found.entity,
        asset: AssetView::from(asset),
        payments: found.payments as u32,
        payments_to: found.payments_to as u32,
        wallets: found.wallets as u32,
        amount: found.amount,
        amount_to: found.amount_to,
        first_time: times().min(),
        last_time: times().max(),
        newest: false,
        more,
        leads,
        claim: Claim::Inference {
            heuristic: PAYS_INTO_HEURISTIC.into(),
            confidence: PAYS_INTO_CONFIDENCE,
            evidence,
        },
    })
}

/// The notes of a finished trace. A page that cannot be read gives no note: nothing said
/// means nothing was established either way.
pub(crate) async fn at_busy_ends(
    provider: &dyn AccountProvider,
    labels: &LabelIndex,
    report: &AccountTraceReport,
    as_of: Option<u64>,
) -> Vec<PaysIntoView> {
    if report.direction != ct_trace::Direction::Forward || !measured(report.chain) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (address, leads, largest) in candidates(report) {
        let asset = &report.leads[largest].asset;
        if !page_is_read(report.chain, asset) {
            continue;
        }
        let page = match provider
            .history(&address, asset.contract.as_ref(), None)
            .await
        {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!(
                    "busy wallet's first payments not read: {}",
                    ct_providers::redact_ids(&e.to_string())
                );
                continue;
            }
        };
        out.extend(on_page(
            labels,
            &address,
            asset,
            &page.transfers,
            page.next.is_some(),
            as_of,
            leads,
        ));
    }
    out
}

/// The heuristic of a Bitcoin trace's busy end.
const BUSY_ADDRESS_HEURISTIC: &str = "service.busy_address";

/// A full page of a Bitcoin address's history from the sources (Esplora's page size): the
/// history goes on after one.
const BITCOIN_PAGE: usize = 25;

/// The busy ends of a Bitcoin trace to look at, chosen as [`candidates`] chooses.
fn bitcoin_candidates(report: &TraceReport) -> Vec<(Address, Vec<u32>)> {
    let mut by: Vec<(Address, Vec<u32>, u64)> = Vec::new();
    for (i, l) in report.leads.iter().enumerate() {
        let Some(a) = &l.address else { continue };
        if !matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == BUSY_ADDRESS_HEURISTIC)
        {
            continue;
        }
        match by.iter_mut().find(|c| &c.0 == a) {
            Some(c) => {
                c.1.push(i as u32);
                c.2 = c.2.saturating_add(l.amount);
            }
            None => by.push((a.clone(), vec![i as u32], l.amount)),
        }
    }
    by.retain(|c| {
        u128::from(c.2) * 100
            >= u128::from(PAYS_INTO_MIN_SHARE_PERCENT) * u128::from(report.seed_amount)
    });
    by.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    by.truncate(PAYS_INTO_MAX_READS);
    by.into_iter().map(|c| (c.0, c.1)).collect()
}

/// The note for one Bitcoin address from the newest page of its history. A payment is an
/// output of a confirmed transaction that spends from the address, to an address the
/// transaction does not spend from (what returns to its own inputs is change).
pub(crate) fn on_bitcoin_page(
    labels: &LabelIndex,
    wallet: &Address,
    page: &[UtxoTx],
    as_of: Option<u64>,
    leads: Vec<u32>,
) -> Option<PaysIntoView> {
    let mut paid: Vec<(u64, u64, String, Option<String>)> = Vec::new();
    for t in page {
        let Some(block) = &t.block else { continue };
        if as_of.is_some_and(|h| block.height > h) {
            continue;
        }
        let spent_from = |a: &Address| t.inputs.iter().any(|i| i.address.as_ref() == Some(a));
        if !spent_from(wallet) {
            continue;
        }
        for o in &t.outputs {
            let Some(to) = &o.address else { continue };
            if spent_from(to) {
                continue;
            }
            paid.push((o.value, block.time, to.to_string(), published(labels, to)));
        }
    }
    let out: Vec<PaymentOut<'_>> = paid
        .iter()
        .map(|(amount, _, to, listed)| PaymentOut {
            amount: u128::from(*amount),
            to,
            listed: listed.as_deref(),
        })
        .collect();
    let found = pays_into(&out)?;
    let times = || paid.iter().filter(|p| p.0 > 0).map(|p| p.1);
    let evidence = vec![
        format!(
            "of the {} latest payments this address made, {} went to {} {} {} publishes as its own",
            found.payments,
            found.payments_to,
            found.wallets,
            if found.wallets == 1 { "wallet" } else { "wallets" },
            found.entity
        ),
        "a payment here is an output of a transaction that spends from the address, to an address that transaction does not spend from".into(),
        format!(
            "a deposit address {0} gave a customer is emptied into {0}'s wallets, and so is a wallet of {0}'s own",
            found.entity
        ),
        format!(
            "a person who forwards everything to their own account at {} looks the same, and the ledger does not say whose account it is: only {} can",
            found.entity, found.entity
        ),
        "payments the address received say nothing here: an exchange's customers are paid from its wallets too".into(),
        "this note changes no amount and no end".into(),
    ];
    Some(PaysIntoView {
        address: wallet.to_string(),
        entity: found.entity,
        asset: AssetView {
            symbol: "BTC".into(),
            decimals: 8,
            contract: None,
        },
        payments: found.payments as u32,
        payments_to: found.payments_to as u32,
        wallets: found.wallets as u32,
        amount: found.amount,
        amount_to: found.amount_to,
        first_time: times().min(),
        last_time: times().max(),
        newest: true,
        more: page.iter().filter(|t| t.block.is_some()).count() >= BITCOIN_PAGE,
        leads,
        claim: Claim::Inference {
            heuristic: PAYS_INTO_HEURISTIC.into(),
            confidence: PAYS_INTO_CONFIDENCE,
            evidence,
        },
    })
}

/// The notes of a finished forward Bitcoin trace, as [`at_busy_ends`], and the ends the same page shows to
/// be a swap network's vault (ADR-0148): what such a one pays says nothing about an exchange.
pub(crate) async fn at_busy_bitcoin_ends(
    provider: &dyn BitcoinProvider,
    labels: &LabelIndex,
    report: &TraceReport,
    as_of: Option<u64>,
) -> (Vec<PaysIntoView>, Vec<SwapVaultView>) {
    let (mut out, mut vaults) = (Vec::new(), Vec::new());
    if report.direction != ct_trace::Direction::Forward {
        return (out, vaults);
    }
    for (address, leads) in bitcoin_candidates(report) {
        let page = match provider.address_txs(&address, None).await {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!(
                    "busy address's latest payments not read: {}",
                    ct_providers::redact_ids(&e.to_string())
                );
                continue;
            }
        };
        let until = |t: &UtxoTx| {
            t.block
                .as_ref()
                .is_some_and(|b| as_of.is_none_or(|h| b.height <= h))
        };
        let read: Vec<UtxoTx> = page.iter().filter(|t| until(t)).cloned().collect();
        match crate::swap_vault::on_page(labels, &address, &read, leads.clone()) {
            Some(v) => vaults.push(v),
            None => out.extend(on_bitcoin_page(labels, &address, &page, as_of, leads)),
        }
    }
    (out, vaults)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Amount, Asset, Confidence, TransferKind};

    const USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
    /// The busy wallet looked at (the test's own label index lists what the test says).
    const WALLET: &str = "TAv8HvZLAyPC2PyLY61i1nvPKpJ2bDURxo";
    const OTHER: &str = "TB1WQmj63bHV9Qmuhp39WABzutphMAetSc";

    fn tron(a: &str) -> Address {
        Address::parse(Chain::Tron, a).unwrap()
    }

    fn usdt() -> Asset {
        Asset {
            chain: Chain::Tron,
            symbol: "USDT".into(),
            decimals: 6,
            contract: Some(tron(USDT)),
        }
    }

    /// A pack that lists `own` as Binance's wallets and `deposit` as a customer's deposit address.
    fn labels(own: &[&str], deposit: &[&str]) -> LabelIndex {
        let list = |a: &[&str]| {
            a.iter()
                .map(|a| format!("\"{a}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut text = String::from(
            "[pack]\nid = \"t\"\ntitle = \"t\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
             category = \"exchange\"\nconfidence = \"high\"\n",
        );
        for (role, addresses) in [
            ("reserve wallet", own),
            ("deposit address of a Binance customer account", deposit),
        ] {
            if !addresses.is_empty() {
                text.push_str(&format!(
                    "\n[[group]]\nentity = \"Binance\"\nrole = \"{role}\"\ntron = [{}]\n",
                    list(addresses)
                ));
            }
        }
        let mut index = LabelIndex::new();
        index.add_pack_text(&text, "t.toml", "test").unwrap();
        index
    }

    fn pay(n: u32, from: &str, to: &str, units: u128) -> Transfer {
        Transfer {
            tx_hash: format!("{n:064x}"),
            index: 0,
            block_height: 100 + u64::from(n),
            tx_index: 0,
            time: 1_700_000_000 + u64::from(n),
            from: tron(from),
            to: tron(to),
            asset: usdt(),
            amount: Amount {
                raw: units,
                decimals: 6,
            },
            kind: TransferKind::Token,
        }
    }

    const HOT: &str = "TB1cPNTPE2yKRbyd5C3hd9KMXgb8HqW1CM";
    const HOT2: &str = "TDJ7XZph16aa3B9ey46R9CcbQuo1a3ZVAX";

    #[test]
    fn a_wallet_whose_payments_go_to_listed_wallets_is_said_low_with_both_readings() {
        let l = labels(&[HOT, HOT2], &[]);
        let page = vec![
            pay(1, OTHER, WALLET, 500),
            pay(2, WALLET, HOT, 200),
            pay(3, WALLET, HOT2, 200),
            pay(4, WALLET, HOT, 95),
            pay(5, WALLET, OTHER, 5),
        ];
        let v = on_page(&l, &tron(WALLET), &usdt(), &page, true, None, vec![2]).expect("named");
        assert_eq!(v.entity, "Binance");
        assert_eq!((v.payments, v.payments_to, v.wallets), (4, 3, 2));
        assert_eq!((v.amount, v.amount_to), (500, 495));
        assert_eq!(
            (v.first_time, v.last_time),
            (Some(1_700_000_002), Some(1_700_000_005))
        );
        assert!(v.more);
        assert_eq!(v.leads, vec![2]);
        match &v.claim {
            Claim::Inference {
                heuristic,
                confidence,
                evidence,
            } => {
                assert_eq!(heuristic, "service.pays_into");
                assert_eq!(*confidence, Confidence::Low);
                assert!(evidence[0].contains("3 went to 2 wallets Binance lists as its own"));
                assert!(evidence.iter().any(|e| e.contains("looks the same")));
                assert!(evidence.iter().any(|e| e.contains("changes no amount")));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn payments_received_deposit_addresses_and_later_blocks_name_nothing() {
        // Paid by the exchange's wallets, paying people: a customer's withdrawals.
        let l = labels(&[HOT, HOT2], &[]);
        let received = vec![
            pay(1, HOT, WALLET, 300),
            pay(2, HOT2, WALLET, 300),
            pay(3, HOT, WALLET, 300),
            pay(4, WALLET, OTHER, 900),
        ];
        assert!(on_page(&l, &tron(WALLET), &usdt(), &received, false, None, vec![0]).is_none());
        // Paying a customer's deposit address is what the exchange's customers do.
        let l = labels(&[], &[HOT]);
        let deposits = vec![
            pay(1, WALLET, HOT, 300),
            pay(2, WALLET, HOT, 300),
            pay(3, WALLET, HOT, 300),
        ];
        assert!(on_page(&l, &tron(WALLET), &usdt(), &deposits, false, None, vec![0]).is_none());
        // The same payments to a listed wallet are named; as of a block before the third, not.
        let l = labels(&[HOT], &[]);
        assert!(on_page(&l, &tron(WALLET), &usdt(), &deposits, false, None, vec![0]).is_some());
        assert!(
            on_page(
                &l,
                &tron(WALLET),
                &usdt(),
                &deposits,
                false,
                Some(102),
                vec![0]
            )
            .is_none()
        );
    }

    fn report() -> AccountTraceReport {
        serde_json::from_str::<crate::views::AccountTraceView>(include_str!(
            "../../../app/ui/fixtures/synthetic-eth_trace_forward.json"
        ))
        .unwrap()
        .report
    }

    #[test]
    fn on_ethereum_only_a_tokens_page_is_read() {
        let eth = |contract: Option<&str>| Asset {
            chain: Chain::Ethereum,
            symbol: "X".into(),
            decimals: 18,
            contract: contract.map(|c| Address::parse(Chain::Ethereum, c).unwrap()),
        };
        assert!(measured(Chain::Ethereum) && measured(Chain::Tron));
        for other in [
            Chain::Bitcoin,
            Chain::Arbitrum,
            Chain::Optimism,
            Chain::Base,
        ] {
            assert!(!measured(other), "{other:?}");
        }
        // USDT: two requests a page.
        assert!(page_is_read(
            Chain::Ethereum,
            &eth(Some("0xdac17f958d2ee523a2206206994597c13d831ec7"))
        ));
        // Ether and WETH: a request per transaction of the page.
        assert!(!page_is_read(Chain::Ethereum, &eth(None)));
        assert!(!page_is_read(
            Chain::Ethereum,
            &eth(Some("0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"))
        ));
        assert!(page_is_read(Chain::Tron, &usdt()));
        let trx = Asset {
            contract: None,
            ..usdt()
        };
        assert!(page_is_read(Chain::Tron, &trx));
    }

    #[test]
    fn only_busy_ends_with_a_share_are_looked_at_and_no_more_than_the_limit() {
        let mut r = report();
        let busy = Claim::Inference {
            heuristic: BUSY_WALLET_HEURISTIC.into(),
            confidence: Confidence::Medium,
            evidence: vec![],
        };
        let base = r.leads[0].clone();
        r.leads.clear();
        r.seed_amount = 1_000;
        for (i, share) in [400u128, 49, 50, 300, 60, 100].into_iter().enumerate() {
            let mut l = base.clone();
            l.address =
                Some(Address::parse(Chain::Ethereum, &format!("0x{:040x}", i + 1)).unwrap());
            l.seed_equivalent = share;
            l.claim = busy.clone();
            r.leads.push(l);
        }
        // One of them is not a busy end, and two leads are at one address.
        r.leads[3].claim = Claim::Fact;
        r.leads[4].address = r.leads[2].address.clone();
        let found = candidates(&r);
        let shown: Vec<Vec<u32>> = found.iter().map(|c| c.1.clone()).collect();
        // 400; 50 + 60 at one address; 100. The 49 alone is under 5%.
        assert_eq!(shown, vec![vec![0], vec![2, 4], vec![5]]);
        assert_eq!(found[1].2, 4, "the larger lead's asset is read");
        assert!(found.len() <= PAYS_INTO_MAX_READS);
    }
}

#[cfg(test)]
mod bitcoin_tests {
    use super::*;
    use ct_core::Confidence;
    use ct_trace::testing::{addr, tx, txid};

    /// A pack of the given basis that names the addresses `own` as Binance's wallets.
    fn pack(basis: &str, own: &[u8]) -> LabelIndex {
        let list: Vec<String> = own.iter().map(|n| format!("\"{}\"", addr(*n))).collect();
        let text = format!(
            "[pack]\nid = \"t\"\ntitle = \"t\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
             category = \"exchange\"\nconfidence = \"high\"\nbasis = \"{basis}\"\n\n\
             [[group]]\nentity = \"Binance\"\nrole = \"reserve wallet\"\nbitcoin = [{}]\n",
            list.join(", ")
        );
        let mut index = LabelIndex::new();
        index.add_pack_text(&text, "t.toml", "test").unwrap();
        index
    }

    const WALLET: u8 = 1;
    const HOT: u8 = 9;

    /// Spend `n`: the wallet and two other addresses emptied into `to`, with change back to
    /// one of the inputs.
    fn sweep(n: u32, to: u8, value: u64) -> UtxoTx {
        tx(
            &txid(n),
            100 + u64::from(n),
            &[
                (&txid(1000 + n), 0, &addr(WALLET), value),
                (&txid(2000 + n), 0, &addr(50), 500),
                (&txid(3000 + n), 0, &addr(51), 500),
            ],
            &[(&addr(to), value), (&addr(50), 900)],
        )
    }

    fn receipt(n: u32) -> UtxoTx {
        tx(
            &txid(n),
            90,
            &[(&txid(4000 + n), 0, &addr(HOT), 5_000)],
            &[(&addr(WALLET), 5_000)],
        )
    }

    #[test]
    fn sweeps_into_a_published_wallet_are_said_low_and_change_is_no_payment() {
        let page = vec![
            sweep(3, HOT, 3_000),
            sweep(2, HOT, 2_000),
            sweep(1, HOT, 1_000),
            receipt(7),
        ];
        let note = on_bitcoin_page(
            &pack("entity_published", &[HOT]),
            &addr(WALLET),
            &page,
            None,
            vec![0],
        )
        .unwrap();
        assert_eq!(note.entity, "Binance");
        assert_eq!((note.payments, note.payments_to, note.wallets), (3, 3, 1));
        assert_eq!((note.amount, note.amount_to), (6_000, 6_000));
        assert!(note.newest && !note.more);
        assert_eq!(note.asset.symbol, "BTC");
        match &note.claim {
            Claim::Inference {
                heuristic,
                confidence,
                ..
            } => {
                assert_eq!(heuristic, "service.pays_into");
                assert_eq!(*confidence, Confidence::Low);
            }
            other => panic!("not an inference: {other:?}"),
        }
    }

    #[test]
    fn a_wallet_only_a_third_party_names_does_not_count() {
        let page = vec![
            sweep(3, HOT, 3_000),
            sweep(2, HOT, 2_000),
            sweep(1, HOT, 1_000),
        ];
        assert!(
            on_bitcoin_page(
                &pack("third_party", &[HOT]),
                &addr(WALLET),
                &page,
                None,
                vec![0]
            )
            .is_none()
        );
    }

    #[test]
    fn two_payments_are_too_few_and_payments_elsewhere_end_it() {
        let labels = pack("entity_published", &[HOT]);
        let two = vec![sweep(2, HOT, 2_000), sweep(1, HOT, 1_000)];
        assert!(on_bitcoin_page(&labels, &addr(WALLET), &two, None, vec![0]).is_none());
        // A fourth payment to someone else of more than a tenth of everything paid.
        let mixed = vec![
            sweep(4, 77, 1_000),
            sweep(3, HOT, 3_000),
            sweep(2, HOT, 2_000),
            sweep(1, HOT, 1_000),
        ];
        assert!(on_bitcoin_page(&labels, &addr(WALLET), &mixed, None, vec![0]).is_none());
    }

    #[test]
    fn payments_received_from_the_exchange_say_nothing() {
        let page = vec![receipt(1), receipt(2), receipt(3), receipt(4)];
        assert!(
            on_bitcoin_page(
                &pack("entity_published", &[HOT]),
                &addr(WALLET),
                &page,
                None,
                vec![0]
            )
            .is_none()
        );
    }

    #[test]
    fn transactions_after_the_traces_height_and_unconfirmed_ones_are_left_out() {
        let labels = pack("entity_published", &[HOT]);
        let mut page = vec![
            sweep(3, HOT, 3_000),
            sweep(2, HOT, 2_000),
            sweep(1, HOT, 1_000),
        ];
        // Heights 101 to 103: as of 102 only two payments are left.
        assert!(on_bitcoin_page(&labels, &addr(WALLET), &page, Some(102), vec![0]).is_none());
        assert!(on_bitcoin_page(&labels, &addr(WALLET), &page, Some(103), vec![0]).is_some());
        page[0].block = None;
        assert!(on_bitcoin_page(&labels, &addr(WALLET), &page, None, vec![0]).is_none());
    }

    /// A busy address whose latest payments carry a swap network's notes is said to be its vault, and
    /// nothing is said of the exchange its payments went to (ADR-0148).
    #[tokio::test]
    async fn a_busy_vault_is_said_beside_the_trace() {
        use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
        let (vault, start) = (addr(30), addr(2));
        let mut txs = vec![
            tx(
                &txid(1),
                100,
                &[(&txid(99), 0, &addr(1), 60_001_000)],
                &[(&start, 60_000_000)],
            ),
            tx(
                &txid(2),
                200,
                &[(&txid(1), 0, &start, 60_000_000)],
                &[(&vault, 59_999_000)],
            ),
        ];
        let (mut from, mut left) = ((txid(2), 0), 59_999_000);
        for i in 0..12u32 {
            let next = left - 1_001_000;
            let mut t = tx(
                &txid(10 + i),
                201 + u64::from(i),
                &[(&from.0, from.1, &vault, left)],
                &[(&addr(50), 1_000_000), (&vault, next)],
            );
            t.outputs.push(ct_core::TxOutput {
                index: 2,
                address: None,
                value: 0,
                script_type: ct_core::ScriptType::OpReturn,
                // OUT:AB
                script_pubkey: "6a064f55543a4142".into(),
            });
            txs.push(t);
            (from, left) = ((txid(10 + i), 1), next);
        }
        let chain = MemoryBitcoin::new(txs).with_summary(&vault, 20_000, 9_000);
        let seed = ct_trace::Seed::Output {
            txid: txid(1),
            vout: 0,
        };
        let labels = LabelIndex::new();
        let config = ct_trace::TraceConfig::default();
        let report = ct_trace::trace_bitcoin(&chain, &labels, seed, config, &mut |_| {})
            .await
            .unwrap();
        // The trace's own end stays what its activity makes it.
        assert_eq!(report.leads[0].title, "Likely service (busy wallet)");
        let (pays, vaults) = at_busy_bitcoin_ends(&chain, &labels, &report, None).await;
        assert!(pays.is_empty());
        assert_eq!(vaults.len(), 1);
        assert_eq!(vaults[0].leads, [0]);
        assert_eq!(vaults[0].network, None);
        assert_eq!(
            vaults[0].title,
            "Likely a swap network's vault, built like THORChain"
        );
        // As of a block before its tenth such payment: not told.
        let (_, vaults) = at_busy_bitcoin_ends(&chain, &labels, &report, Some(205)).await;
        assert!(vaults.is_empty());
    }
}
