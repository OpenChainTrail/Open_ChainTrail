//! Where a Tron trace pays into Bridgers' contract: what the order in the payment's own transaction asks for,
//! and the payment out that fits it (ADR-0177, TRACING.md §4.12).
//!
//! The kinds of knowledge are those of the Bitcoin note: that the ledger holds the order is a fact, what it
//! asks for its writer's word, the payment out a fact of its chain, and that the two belong together an
//! inference, made only where exactly one fits (`ct_heuristics::bridgers::bridgers_order_payout`).

use ct_core::{BRIDGERS_TRON, BridgersOrder, bridgers_order_payers};
use ct_heuristics::bridgers::{BRIDGERS_ORDER_AFTER, bridgers_order_payout};

use super::super::intents::payments_in;
use super::*;

/// A payment of a trace into the contract.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PaidOrder {
    pub paid: Deposit,
    /// The time of its block.
    at: Option<u64>,
}

/// The payments of a forward Tron trace into the service's contract, the largest first.
pub(crate) fn account_payments(report: &AccountTraceReport) -> Vec<PaidOrder> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut assets: Vec<&Asset> = vec![&report.seed_asset];
    for f in &report.flows {
        if !assets.contains(&&f.asset) {
            assets.push(&f.asset);
        }
    }
    let mut found = Vec::new();
    for asset in assets.into_iter().filter(|a| a.chain == Chain::Tron) {
        for (tx, _, to, at, whole, traced) in payments_in(report, asset) {
            if to.as_str() != BRIDGERS_TRON {
                continue;
            }
            let leads = report.leads.iter().enumerate();
            found.push(PaidOrder {
                at,
                paid: Deposit {
                    tx: tx.to_string(),
                    address: to.clone(),
                    asset: asset.clone(),
                    whole,
                    traced: traced.min(whole),
                    leads: leads
                        .filter(|(_, l)| l.address.as_ref() == Some(to) && l.asset == *asset)
                        .map(|(i, _)| i as u32)
                        .collect(),
                    labelled: true,
                },
            });
        }
    }
    found.sort_by(|a, b| (b.paid.traced, &a.paid.tx).cmp(&(a.paid.traced, &b.paid.tx)));
    found.truncate(MAX_SWAP_READS);
    found
}

/// The one order of the payment's transaction for this coin and amount.
async fn order_of(readers: &Readers<'_>, p: &PaidOrder) -> Result<Option<BridgersOrder>, String> {
    let reader = readers.accounts.iter().find(|r| r.chain() == Chain::Tron);
    let Some(reader) = reader else {
        return Err("Tron is not available in this build".into());
    };
    let all = reader.bridgers_orders(&p.paid.tx).await;
    let all = all.map_err(|e| short_reason(&e))?;
    let mut its = all
        .into_iter()
        .filter(|o| o.token == p.paid.asset.contract && o.paid == p.paid.whole);
    let first = its.next();
    // Two alike in one transaction: which of them this payment is does not show.
    Ok(first.filter(|_| its.next().is_none()))
}

/// What the other chain shows for the order, and its transaction there.
async fn look(
    readers: &Readers<'_>,
    p: &PaidOrder,
    order: &BridgersOrder,
    now: u64,
) -> (Option<String>, SwapSeen) {
    let coin = &order.coin;
    let Some(chain) = coin.chain else {
        let why = format!("OpenChainTrail does not read {}", coin.chain_name);
        return (None, unread(why));
    };
    let payers = bridgers_order_payers(chain);
    let (Some((contract, _)), false) = (coin.tested, payers.is_empty()) else {
        let why = format!(
            "how Bridgers' payments in {} on {} look was not tested, so none is named",
            coin.symbol, coin.chain_name
        );
        return (None, unread(why));
    };
    let Some(at) = p.at else {
        return (None, unread("the payment is not in a block yet"));
    };
    let name = chain.display_name();
    let Some(reader) = readers.accounts.iter().find(|r| r.chain() == chain) else {
        return (
            None,
            unread(format!("{name} is not available in this build")),
        );
    };
    let Ok(address) = Address::parse(chain, &order.address) else {
        return (None, unread("the order's address could not be read"));
    };
    let Ok(contract) = contract.map(|c| Address::parse(chain, c)).transpose() else {
        return (None, unread("the order's coin could not be read"));
    };
    // Tron lists what reached an address whoever paid; elsewhere the source picks the payer out, which an
    // address that is paid often needs.
    let others: Vec<Option<Address>> = if chain == Chain::Tron {
        vec![None]
    } else {
        let parsed = payers.iter().map(|p| Address::parse(chain, p).ok());
        parsed.filter(Option::is_some).collect()
    };
    let last = at.saturating_add(BRIDGERS_ORDER_AFTER);
    let mut list = Vec::new();
    for other in others {
        let asked = PaymentsAsked {
            address: address.clone(),
            side: Side::In,
            other,
            coins: vec![contract.clone()],
            from: at,
            to: last,
        };
        match reader.payments_between(&asked).await {
            Ok(l) if !l.complete => {
                return (
                    None,
                    unclear(format!(
                        "this address moved money too often at that time for all of it on {name} to be read"
                    )),
                );
            }
            Ok(l) => list.extend(l.payments),
            Err(e) => return (None, not_read(&e, chain)),
        }
    }
    list.retain(|x| payers.contains(&x.from.as_str()));
    let sums: Vec<(u128, u64)> = list.iter().map(|x| (x.amount.raw, x.time)).collect();
    match bridgers_order_payout(order.least, at, &sums) {
        BridgersFound::One(i) => confirmed(reader.as_ref(), &list[i], &p.paid, at, false).await,
        BridgersFound::Several => {
            let why = format!("{name} shows more than one payment that fits the order");
            (None, unclear(why))
        }
        BridgersFound::None if now <= last => {
            let why = format!(
                "{name} shows no payment that fits the order yet; look again a few hours after the payment"
            );
            (None, unclear(why))
        }
        BridgersFound::None => {
            let why = format!("{name} shows no payment that fits the order in the hours after it");
            (None, unclear(why))
        }
    }
}

async fn order_note(readers: &Readers<'_>, p: &PaidOrder, now: u64, until: Instant) -> SwapView {
    let late = || "Tron did not answer in time".to_string();
    let order = timeout_at(until, order_of(readers, p)).await;
    let order = match order.unwrap_or_else(|_| Err(late())) {
        Ok(Some(order)) => order,
        Ok(None) => return view(BRIDGERS, &p.paid, SwapStatus::NoRecord),
        Err(reason) => return view(BRIDGERS, &p.paid, SwapStatus::NotRead { reason }),
    };
    let coin = &order.coin;
    let (tx, shown) = match timeout_at(until, look(readers, p, &order, now)).await {
        Ok(found) => found,
        Err(_) => (
            None,
            unread(format!("{} did not answer in time", coin.chain_name)),
        ),
    };
    let decimals = coin.tested.map(|t| t.1);
    let out = SwapOutView {
        chain: coin.chain,
        chain_name: coin.chain_name.clone(),
        recipient: order.address.clone(),
        tx,
        refund: false,
        symbol: coin.symbol.clone(),
        // The least it asks for, where the coin's decimals are known.
        recorded: decimals.map_or(String::new(), |_| order.least.to_string()),
        decimals,
        record_tx: None,
        shown,
    };
    let status = SwapStatus::Recorded {
        memo: order.asked,
        pending: false,
        outs: vec![out],
        inside: Vec::new(),
        tx: None,
    };
    view(BRIDGERS, &p.paid, status)
}

/// The notes for the payments found, the largest first; `now` in unix time.
pub(crate) async fn order_notes(
    readers: &Readers<'_>,
    payments: Vec<PaidOrder>,
    now: u64,
) -> Vec<SwapView> {
    let until = Instant::now() + CHAINS_TIME;
    let mut out = Vec::new();
    for p in &payments {
        out.push(order_note(readers, p, now, until).await);
    }
    one_for_one(&mut out);
    out
}

#[cfg(test)]
mod measure;
