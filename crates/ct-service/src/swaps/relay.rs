//! Where an Ethereum, Arbitrum, OP Mainnet or Base trace pays into Relay's depository: the transaction that
//! carries the payment's own number, and whom it paid (ADR-0180, TRACING.md §4.14).
//!
//! Both halves are facts of their ledgers: the payment's event states a number of 32 bytes, and the paying
//! transaction ends with the same one. Nothing is matched by amount or time; the time only says which blocks
//! are read. The record of a payment does not say which chain it is paid out on, so each chain is looked at.

use std::time::Duration;

use ct_core::{RELAY, RELAY_DEPOSITORY, RelayAsked, RelayLink, RelayOrder};
use ct_heuristics::relay::{RELAY_OWN_AFTER, RELAY_OWN_BEFORE, relay_payee, relay_window};
use futures_util::stream::{FuturesUnordered, StreamExt};
use tokio::time::{Instant, timeout_at};

use super::intents::payments_in;
use super::*;

/// The time the chains' answers for one trace may take.
const CHAINS_TIME: Duration = Duration::from_secs(60);

/// A payment of a trace into the depository.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Paid {
    paid: Deposit,
    /// The time of its block.
    at: Option<u64>,
}

/// The payments of a forward trace into the depository, the largest traced parts first.
pub(crate) fn payments(report: &AccountTraceReport) -> Vec<Paid> {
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
    for asset in assets.into_iter().filter(|a| a.chain.is_evm()) {
        for (tx, _, to, at, whole, traced) in payments_in(report, asset) {
            if !to.as_str().eq_ignore_ascii_case(RELAY_DEPOSITORY) {
                continue;
            }
            let leads = report.leads.iter().enumerate();
            found.push(Paid {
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

/// What the payment's own transaction states for this coin and amount.
async fn order_of(readers: &Readers<'_>, p: &Paid) -> Result<Option<RelayOrder>, String> {
    let chain = p.paid.asset.chain;
    let Some(reader) = readers.accounts.iter().find(|r| r.chain() == chain) else {
        return Err(format!(
            "{} is not available in this build",
            chain.display_name()
        ));
    };
    let all = reader.relay_orders(&p.paid.tx).await;
    let mut its = all
        .map_err(|e| short_reason(&e))?
        .into_iter()
        .filter(|o| o.token == p.paid.asset.contract && o.paid == p.paid.whole);
    let first = its.next();
    // Two alike in one transaction: which of them this payment is does not show.
    Ok(first.filter(|_| its.next().is_none()))
}

/// A payout in the note's form; without a recipient where none is known.
fn out(
    chain: Option<Chain>,
    tx: Option<String>,
    to: Option<&Address>,
    shown: SwapSeen,
) -> SwapOutView {
    SwapOutView {
        chain,
        chain_name: chain.map_or(String::new(), |c| c.display_name().to_string()),
        recipient: to.map_or(String::new(), ToString::to_string),
        tx,
        refund: false,
        // The payment's event states neither the coin nor the amount to pay out.
        symbol: String::new(),
        recorded: String::new(),
        decimals: None,
        record_tx: None,
        shown,
    }
}

fn unclear(reason: String) -> SwapOutView {
    out(None, None, None, SwapSeen::Unclear { reason })
}

/// The transaction on `reader`'s chain that answers the payment, and whom it paid.
async fn paid_out(
    reader: &dyn AccountProvider,
    p: &Paid,
    order: &RelayOrder,
    hash: String,
) -> SwapOutView {
    let chain = reader.chain();
    let tx = match reader.tx(&hash).await {
        Ok(t) => t,
        Err(e) => return out(Some(chain), Some(hash), None, not_read(&e, chain)),
    };
    if !tx.success {
        let reason = "the transaction that carries its number failed".into();
        return out(Some(chain), Some(hash), None, SwapSeen::Differs { reason });
    }
    let found = relay_payee(&tx.transfers, &tx.from, &order.from);
    // Another payment in is no payment out.
    let found = found.filter(|f| !f.0.as_str().eq_ignore_ascii_case(RELAY_DEPOSITORY));
    let Some((who, asset, amount)) = found else {
        let reason = "the transaction that carries its number does not show one address it paid";
        let shown = SwapSeen::Unclear {
            reason: reason.into(),
        };
        return out(Some(chain), Some(hash), None, shown);
    };
    let shown = SwapSeen::Paid {
        asset: AssetView::from(&asset),
        amount: amount.to_string(),
        traced: traced_part(amount, &p.paid).to_string(),
        time: tx.block.as_ref().map(|b| b.time),
        confirmed: tx.block.is_some(),
        names_deposit: Some(true),
        matched: None,
    };
    out(Some(chain), Some(hash), Some(&who), shown)
}

/// What one look at all the chains found.
#[derive(Default)]
struct Looked<'a> {
    /// The first chain that shows the number, with the transactions there that carry it.
    found: Option<(&'a dyn AccountProvider, Vec<String>)>,
    read: Vec<Chain>,
    /// A chain could not be read.
    failed: Option<SwapSeen>,
    /// Some chain had not got to the last second asked for.
    early: bool,
}

/// Asks every chain at once, and stops at the first that shows the number: a payment is answered once.
async fn look_at<'a>(
    readers: &'a Readers<'_>,
    paid: &str,
    asked: impl Fn(Chain) -> Option<RelayAsked>,
    now: u64,
) -> Looked<'a> {
    let mut looks: FuturesUnordered<_> = (readers.accounts.iter())
        .filter(|r| r.chain().is_evm())
        .filter_map(|r| Some((r.as_ref(), asked(r.chain())?)))
        .map(|(r, asked)| async move { (r, asked.to, r.relay_payouts(&asked).await) })
        .collect();
    let mut all = Looked::default();
    while let Some((reader, to, answer)) = looks.next().await {
        // The payment's own call data ends with its number too.
        let answer = answer.map(|mut all| {
            all.retain(|hash| hash != paid);
            all
        });
        match answer {
            Ok(found) if found.is_empty() => {
                all.early |= now <= to;
                all.read.push(reader.chain());
            }
            Ok(found) => {
                all.found = Some((reader, found));
                break;
            }
            Err(e) => {
                all.failed
                    .get_or_insert_with(|| not_read(&e, reader.chain()));
            }
        }
    }
    all
}

/// The payout for the payment: first among what reached the payer's own address on each chain, where most
/// go, then among all transactions of the seconds around it.
async fn look(readers: &Readers<'_>, p: &Paid, order: &RelayOrder, now: u64) -> SwapOutView {
    let Some(at) = p.at else {
        return unclear("the payment is not in a block yet".into());
    };
    let here = p.paid.asset.chain;
    let own = |chain: Chain| {
        Some(RelayAsked {
            number: order.number.clone(),
            from: at.saturating_sub(RELAY_OWN_BEFORE),
            to: at.saturating_add(RELAY_OWN_AFTER),
            reached: Some(Address::parse(chain, order.from.as_str()).ok()?),
        })
    };
    let anyone = |chain: Chain| {
        let (from, to) = relay_window(here, chain, at);
        Some(RelayAsked {
            number: order.number.clone(),
            from,
            to,
            reached: None,
        })
    };
    let mut seen = look_at(readers, &p.paid.tx, own, now).await;
    if seen.found.is_none() {
        seen = look_at(readers, &p.paid.tx, anyone, now).await;
    }
    if let Some((reader, mut found)) = seen.found {
        return match (found.pop(), found.is_empty()) {
            (Some(hash), true) => paid_out(reader, p, order, hash).await,
            _ => unclear(format!(
                "{} shows more than one transaction with its number",
                reader.chain().display_name()
            )),
        };
    }
    if let Some(shown) = seen.failed {
        return out(None, None, None, shown);
    }
    seen.read.sort();
    let names: Vec<&str> = seen.read.iter().map(|c| c.display_name()).collect();
    let when = if seen.early {
        "yet; look again a few minutes after the payment"
    } else {
        "in the seconds around it; Relay pays out on many chains OpenChainTrail does not read"
    };
    unclear(format!(
        "no transaction on {} carries its number {when}",
        names.join(", ")
    ))
}

async fn note(readers: &Readers<'_>, p: &Paid, now: u64, until: Instant) -> SwapView {
    let late = "the chains did not answer in time";
    let order = timeout_at(until, order_of(readers, p)).await;
    let order = match order.unwrap_or_else(|_| Err(late.into())) {
        Ok(Some(order)) => order,
        Ok(None) => return view(RELAY, &p.paid, SwapStatus::NoRecord),
        Err(reason) => return view(RELAY, &p.paid, SwapStatus::NotRead { reason }),
    };
    let found = timeout_at(until, look(readers, p, &order, now)).await;
    let not_read = || SwapSeen::NotRead {
        reason: late.into(),
    };
    let status = SwapStatus::Recorded {
        memo: order.number,
        pending: false,
        outs: vec![found.unwrap_or_else(|_| out(None, None, None, not_read()))],
        inside: Vec::new(),
        tx: None,
    };
    view(RELAY, &p.paid, status)
}

/// The notes for the payments found, the largest first; `now` in unix time.
pub(crate) async fn notes(readers: &Readers<'_>, payments: Vec<Paid>, now: u64) -> Vec<SwapView> {
    let until = Instant::now() + CHAINS_TIME;
    let mut all = Vec::new();
    for p in &payments {
        all.push(note(readers, p, now, until).await);
    }
    all
}

/// The payments of these notes whose answer was found, for "Verify facts".
pub(crate) fn links(chain: Chain, notes: &[SwapView]) -> Vec<RelayLink> {
    let of = notes.iter().filter(|n| n.service == RELAY);
    of.filter_map(|n| {
        let SwapStatus::Recorded { memo, outs, .. } = &n.record else {
            return None;
        };
        let o = outs.first()?;
        Some(RelayLink {
            number: memo.clone(),
            paid_on: chain,
            paid_tx: n.deposit_tx.clone(),
            answered_on: o.chain?,
            answer_tx: o.tx.clone()?,
        })
    })
    .collect()
}

#[cfg(test)]
mod tests;
