//! Where a Bitcoin trace meets Bridgers: what the payment's own note asks for, and the payment on the other
//! chain that fits it (ADR-0147, TRACING.md §4.12).
//!
//! The service keeps no record this app reads. It does not need one: every payment into its Bitcoin wallets
//! says in an `OP_RETURN` output which coin to pay to which address, and every payment out says what was paid
//! in for it and by whom. Kinds of knowledge, kept apart in the view:
//! - the note: a fact of the Bitcoin ledger, though what it says is its writer's statement;
//! - the payment on the other chain, read by this app's own reader of that chain: a fact of that chain;
//! - that this payment is the one meant: an inference from the address, the coin, the amount and the time,
//!   made only where exactly one fits (`ct_heuristics::bridgers`).

use std::time::Duration;

use ct_core::{
    BRIDGERS, BRIDGERS_PAID_AT, BRIDGERS_PAYS_FROM, BridgersCoin, BridgersNote, bridgers_note,
    bridgers_payer, decimal_units,
};
use ct_heuristics::bridgers::{
    BRIDGERS_AFTER, BRIDGERS_BACK_AFTER, BRIDGERS_BACK_BEFORE, BRIDGERS_BEFORE, BridgersFound,
    bridgers_paid_in, bridgers_payout,
};
use ct_providers::{Payment as FoundPayment, PaymentsAsked, Side};
use tokio::time::{Instant, timeout_at};

use super::*;
use crate::views::SwapMatch;

mod orders;
pub(super) use orders::{account_payments, order_notes};

/// The time the other chains' answers for one trace may take.
const CHAINS_TIME: Duration = Duration::from_secs(40);

/// A payment of a trace into the service or, `back`, out of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Payment {
    pub paid: Deposit,
    note: BridgersNote,
    memo: String,
    /// The time of its block.
    at: Option<u64>,
}

impl Payment {
    fn back(&self) -> bool {
        matches!(self.note, BridgersNote::From { .. })
    }
}

/// The payments of a Bitcoin trace into one of the service's wallets (forward), or out of its paying wallet
/// (backward), that carry its note.
pub(crate) fn payments(report: &TraceReport, txs: &BTreeMap<String, UtxoTx>) -> Vec<Payment> {
    let back = report.direction == Direction::Backward;
    let its = |a: &Address| {
        if back {
            a.as_str() == BRIDGERS_PAYS_FROM
        } else {
            BRIDGERS_PAID_AT.contains(&a.as_str())
        }
    };
    let mut found: Vec<Payment> = Vec::new();
    let mut add = |txid: &str, wallet: &Address, payee: &Address, traced: u64| {
        let same = |p: &&mut Payment| p.paid.tx == txid && &p.paid.address == wallet;
        if let Some(p) = found.iter_mut().find(same) {
            p.paid.traced = p.paid.traced.saturating_add(traced.into());
            return;
        }
        let Some(tx) = txs.get(txid) else { return };
        let Some(memo) = memo_of(tx) else { return };
        let Some(note) = bridgers_note(&memo).filter(|n| {
            // Forward the payment's order, backward the payout's origin: never the other form.
            matches!(n, BridgersNote::From { .. }) == back
        }) else {
            return;
        };
        let outputs = tx.outputs.iter();
        let whole = outputs
            .filter(|o| o.address.as_ref() == Some(payee))
            .map(|o| u128::from(o.value))
            .sum();
        let leads = report.leads.iter().enumerate();
        found.push(Payment {
            paid: Deposit {
                tx: txid.to_string(),
                address: wallet.clone(),
                asset: Asset::native(Chain::Bitcoin),
                whole,
                traced: traced.into(),
                leads: leads
                    .filter(|(_, l)| l.address.as_ref() == Some(wallet))
                    .map(|(i, _)| i as u32)
                    .collect(),
                labelled: true,
            },
            note,
            memo,
            at: tx.block.as_ref().map(|b| b.time),
        });
    };
    if back {
        for f in &report.flows {
            if let (Some(from), Some(to)) = (&f.from, &f.to)
                && its(from)
                // What came back to the wallet itself is its change.
                && from != to
            {
                add(&f.txid, from, to, f.amount);
            }
        }
    } else {
        for o in &report.seed_outputs {
            if let Some(to) = o.address.as_ref().filter(|a| its(a)) {
                let traced = if o.traced == 0 { o.amount } else { o.traced };
                add(&o.txid, to, to, traced);
            }
        }
        for f in &report.flows {
            if let Some(to) = f.to.as_ref().filter(|a| its(a)) {
                add(&f.txid, to, to, f.amount);
            }
        }
    }
    for p in &mut found {
        p.paid.traced = p.paid.traced.min(p.paid.whole);
    }
    found.sort_by(|a, b| (b.paid.traced, &a.paid.tx).cmp(&(a.paid.traced, &b.paid.tx)));
    found.truncate(MAX_SWAP_READS);
    found
}

fn unread(reason: impl Into<String>) -> SwapSeen {
    SwapSeen::NotRead {
        reason: reason.into(),
    }
}

fn unclear(reason: String) -> SwapSeen {
    SwapSeen::Unclear { reason }
}

/// An amount as a number of whole coins: only ever compared, never shown.
fn whole_coins(raw: u128, decimals: u8) -> f64 {
    raw as f64 / 10f64.powi(i32::from(decimals))
}

/// What the bitcoin paid in and one of the coin paid out were worth in dollars at that time.
async fn worth(
    readers: &Readers<'_>,
    paid: u128,
    coin: &BridgersCoin,
    at: u64,
) -> Result<(f64, f64), String> {
    let ethereum = readers
        .accounts
        .iter()
        .find(|p| p.chain() == Chain::Ethereum);
    let Some(reader) = ethereum else {
        return Err("what bitcoin was worth then is not available in this build".into());
    };
    let prices = match reader.prices_at(at).await {
        Ok(p) => p,
        Err(ProviderError::KeyRequired(_)) => {
            return Err(
                "what bitcoin was worth then is read from Ethereum, which needs the free Alchemy key \
                 (Settings)"
                    .into(),
            );
        }
        Err(e) => {
            return Err(format!(
                "what bitcoin was worth then could not be read: {}",
                short_reason(&e)
            ));
        }
    };
    let Some(bitcoin) = prices.bitcoin else {
        return Err("what bitcoin was worth then could not be read".into());
    };
    let each = if coin.symbol == "ETH" {
        prices.own
    } else {
        1.0
    };
    Ok((whole_coins(paid, 8) * bitcoin, each))
}

/// What the other chain shows for the payment, and its transaction there.
async fn look(readers: &Readers<'_>, p: &Payment, now: u64) -> (Option<String>, SwapSeen) {
    let (coin, address) = match &p.note {
        BridgersNote::To { coin, address } | BridgersNote::From { coin, address, .. } => {
            (coin, address)
        }
    };
    let Some(chain) = coin.chain else {
        let why = format!("OpenChainTrail does not read {}", coin.chain_name);
        return (None, unread(why));
    };
    let (Some((contract, decimals)), Some(payer)) = (coin.tested, bridgers_payer(chain)) else {
        let why = format!(
            "how Bridgers' payments in {} on {} look was not tested, so none is named",
            coin.symbol, coin.chain_name
        );
        return (None, unread(why));
    };
    let Some(at) = p.at else {
        return (None, unread("the payment is not in a block yet"));
    };
    let Some(reader) = readers.accounts.iter().find(|r| r.chain() == chain) else {
        let why = format!("{} is not available in this build", chain.display_name());
        return (None, unread(why));
    };
    let parsed = Address::parse(chain, address).and_then(|a| {
        let contract = contract.map(|c| Address::parse(chain, c)).transpose()?;
        Ok((a, Address::parse(chain, payer)?, contract))
    });
    let Ok((address, payer, contract)) = parsed else {
        return (None, unread("the note's address could not be read"));
    };
    let back = p.back();
    let asked = PaymentsAsked {
        address: address.clone(),
        side: if back { Side::Out } else { Side::In },
        other: (!back).then(|| payer.clone()),
        coins: vec![contract],
        from: at.saturating_sub(if back {
            BRIDGERS_BACK_BEFORE
        } else {
            BRIDGERS_BEFORE
        }),
        to: at.saturating_add(if back {
            BRIDGERS_BACK_AFTER
        } else {
            BRIDGERS_AFTER
        }),
    };
    let list = match reader.payments_between(&asked).await {
        Ok(l) => l,
        Err(e) => return (None, not_read(&e, chain)),
    };
    let name = chain.display_name();
    if !list.complete {
        return (
            None,
            unclear(format!(
                "this address moved money too often at that time for all of it on {name} to be read"
            )),
        );
    }
    let paid = list.payments.iter();
    let found = match &p.note {
        BridgersNote::From { amount, .. } => {
            let Some(stated) = decimal_units(amount, decimals) else {
                return (None, unread("the note's amount could not be read"));
            };
            let paid: Vec<(u128, u64)> = paid.map(|x| (x.amount.raw, x.time)).collect();
            bridgers_paid_in(stated, at, &paid)
        }
        BridgersNote::To { .. } if list.payments.is_empty() => BridgersFound::None,
        BridgersNote::To { .. } => {
            let (value, each) = match worth(readers, p.paid.whole, coin, at).await {
                Ok(w) => w,
                Err(why) => return (None, unread(why)),
            };
            let paid: Vec<(f64, u64)> = paid
                .map(|x| (whole_coins(x.amount.raw, decimals) * each, x.time))
                .collect();
            bridgers_payout(value, at, now, &paid)
        }
    };
    let one = match found {
        BridgersFound::One(i) => &list.payments[i],
        BridgersFound::Several => {
            return (
                None,
                unclear(format!(
                    "{name} shows more than one payment that fits the note"
                )),
            );
        }
        BridgersFound::None => {
            let why = if back {
                format!(
                    "{name} shows no payment of that amount from this address in the hours before it"
                )
            } else if now <= at.saturating_add(BRIDGERS_AFTER) {
                format!(
                    "{name} shows no payment that fits the note yet; look again a few hours after the payment"
                )
            } else {
                format!("{name} shows no payment that fits the note in the hours after it")
            };
            return (None, unclear(why));
        }
    };
    confirmed(reader.as_ref(), one, &p.paid, at, back).await
}

/// The payment found, from its own transaction.
async fn confirmed(
    reader: &dyn AccountProvider,
    one: &FoundPayment,
    paid: &Deposit,
    at: u64,
    back: bool,
) -> (Option<String>, SwapSeen) {
    let tx = match reader.tx(&one.tx_hash).await {
        Ok(t) => t,
        Err(e) => return (None, not_read(&e, reader.chain())),
    };
    let same = |t: &ct_core::Transfer| {
        t.from == one.from
            && t.to == one.to
            && t.asset == one.asset
            && t.amount.raw == one.amount.raw
    };
    if !tx.success || !tx.transfers.iter().any(same) {
        let reason = "the transaction found does not show that payment".into();
        return (None, SwapSeen::Differs { reason });
    }
    let time = tx.block.as_ref().map_or(one.time, |b| b.time);
    let seen = SwapSeen::Paid {
        asset: AssetView::from(&one.asset),
        amount: one.amount.raw.to_string(),
        traced: traced_part(one.amount.raw, paid).to_string(),
        time: Some(time),
        confirmed: tx.block.is_some(),
        names_deposit: None,
        matched: Some(SwapMatch {
            payer: one.from.to_string(),
            seconds: time.abs_diff(at),
            before: time < at,
            payee: back.then(|| one.to.to_string()),
        }),
    };
    (Some(one.tx_hash.clone()), seen)
}

async fn note(readers: &Readers<'_>, p: &Payment, now: u64, until: Instant) -> SwapView {
    let (coin, address, amount) = match &p.note {
        BridgersNote::To { coin, address } => (coin, address, None),
        BridgersNote::From {
            amount,
            coin,
            address,
        } => (coin, address, Some(amount)),
    };
    let (tx, shown) = match timeout_at(until, look(readers, p, now)).await {
        Ok(found) => found,
        Err(_) => (
            None,
            unread(format!("{} did not answer in time", coin.chain_name)),
        ),
    };
    // The amount as the note writes it, with as many decimals as it has there.
    let decimals = amount.map(|a| a.split_once('.').map_or(0, |(_, part)| part.len()));
    let out = SwapOutView {
        chain: coin.chain,
        chain_name: coin.chain_name.clone(),
        recipient: address.clone(),
        tx,
        refund: false,
        symbol: coin.symbol.clone(),
        recorded: amount.map_or(String::new(), |a| {
            let digits = a.replace('.', "");
            digits.trim_start_matches('0').to_string()
        }),
        decimals: decimals.and_then(|d| u8::try_from(d).ok()),
        record_tx: None,
        shown,
    };
    let status = SwapStatus::Recorded {
        memo: p.memo.clone(),
        pending: false,
        outs: vec![out],
        inside: Vec::new(),
        tx: None,
    };
    SwapView {
        back: p.back(),
        ..view(BRIDGERS, &p.paid, status)
    }
}

/// The notes for the payments found, the largest first; `now` in unix time.
pub(crate) async fn notes(
    readers: &Readers<'_>,
    payments: Vec<Payment>,
    now: u64,
) -> Vec<SwapView> {
    let until = Instant::now() + CHAINS_TIME;
    let mut out = Vec::new();
    for p in &payments {
        out.push(note(readers, p, now, until).await);
    }
    one_for_one(&mut out);
    out
}

/// One payment on the other chain answers one payment here. Where two of the trace lead to the
/// same one, nothing tells which it is: it is named for neither.
fn one_for_one(notes: &mut [SwapView]) {
    fn out(n: &mut SwapView) -> Option<&mut SwapOutView> {
        match &mut n.record {
            SwapStatus::Recorded { outs, .. } => outs.first_mut(),
            _ => None,
        }
    }
    let key = |n: &mut SwapView| {
        let o = out(n)?;
        let SwapSeen::Paid { amount, .. } = &o.shown else {
            return None;
        };
        Some((o.tx.clone()?, o.recipient.clone(), amount.clone()))
    };
    let keys: Vec<_> = notes.iter_mut().map(key).collect();
    for (n, k) in notes.iter_mut().zip(&keys) {
        if k.is_some()
            && keys.iter().filter(|other| *other == k).count() > 1
            && let Some(o) = out(n)
        {
            o.tx = None;
            o.shown = unclear(format!(
                "the payment on {} that fits the note fits another payment of this trace too",
                o.chain_name
            ));
        }
    }
}

#[cfg(test)]
mod tests;
