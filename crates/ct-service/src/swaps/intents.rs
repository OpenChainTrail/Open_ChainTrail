//! Where a forward trace paid into NEAR Intents: what the service paid out for that payment,
//! and on which chain (ADR-0125, TRACING.md §4.9).
//!
//! The same kinds of knowledge as for THORChain, kept apart in the view:
//! - NEAR's public ledger, on which the service keeps its balances: that it credited this
//!   payment, by the payment's own id, and what left the service for it, to which address;
//! - the paying transaction on the other chain, read by this app's own reader of that chain: a
//!   fact of that chain;
//! - how the two belong together. For Bitcoin the ledger names the transaction. For the other
//!   chains it names the address, the coin and the amount, and the payment is taken only when
//!   one payment of the service's published wallet fits them ([`payout_of`]): an inference.
//!
//! On Bitcoin the coin paid in stays where it is until the service's bridge needs it. A trace
//! made meanwhile ends at "unspent" although the service has paid out, so the coins at rest of
//! the last days are looked up at the bridge first.

use std::collections::BTreeSet;
use std::time::Duration;

use ct_core::{
    INTENTS_OLD_TREASURY_BTC, INTENTS_TREASURY_EVM, INTENTS_TREASURY_TRON, IntentsOut, IntentsTo,
    IntentsWay, NEAR_INTENTS, intents_chain, intents_chain_name, intents_coin, intents_payer,
    intents_symbol, intents_tokens,
};
use ct_heuristics::btc::deposit::DEPOSIT_PAGE_FULL;
use ct_providers::{IntentsFound, IntentsPayment, PaymentsAsked, Side};
use ct_trace::LeadKind;
use tokio::time::{Instant, timeout_at};

use super::*;
use crate::views::SwapMatch;

/// How long ago a coin at rest was paid, at most, for the bridge to be asked about it. Of 60
/// of the 311 coins it held on 2026-12-24, the oldest had been there for 6.2 days.
const WAITING_MAX_SECS: u64 = 14 * 24 * 3_600;
/// Coins at rest asked about for one trace, in one request.
const COINS_ASKED: usize = 20;
/// How long after a withdrawal its payment is looked for on the chain it goes to.
const PAID_WITHIN_SECS: u64 = 2 * 3_600;
/// The same on Bitcoin, where a block can take an hour.
const PAID_WITHIN_BITCOIN_SECS: u64 = 6 * 3_600;
/// A payment out is short of the amount withdrawn by what the payment itself cost the service,
/// at most one part in this many.
const SHORT_PART: u128 = 10;
/// Two payments to one address this close together may each belong to the other's withdrawal: a
/// payment out follows its withdrawal within minutes.
const TOGETHER_SECS: u64 = 10 * 60;
/// The time the ledger's answers for one trace may take, and those of the other chains.
const LEDGER_TIME: Duration = Duration::from_secs(25);
const CHAINS_TIME: Duration = Duration::from_secs(40);

/// Why nothing is said when the ledger's index refuses more requests for a while.
const REFUSED: &str = "FastNEAR, which this app reads NEAR's ledger through, allows only a few \
                       requests without a key and refuses more for now. Trace again in a while, \
                       or save a free FastNEAR key in Settings";

/// A payment of a trace into the service.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Payment {
    pub paid: Deposit,
    /// The payment's id as the ledger writes it: the transaction, on Bitcoin the coin
    /// (`txid@vout`).
    id: String,
    /// When it was paid, unix time.
    at: u64,
    /// The addresses that sent it.
    from: Vec<Address>,
    /// A coin at rest on Bitcoin: one of the service's only if the bridge holds it.
    rests: bool,
}

/// Whether this is the wallet the service gathers payments in: by the label data, or by the
/// address the service publishes.
fn is_its_wallet(labels: &LabelIndex, address: &Address) -> bool {
    let published = match address.chain() {
        Chain::Bitcoin => INTENTS_OLD_TREASURY_BTC,
        Chain::Tron => INTENTS_TREASURY_TRON,
        _ => INTENTS_TREASURY_EVM,
    };
    same_address(address, published) || labels.all(address).iter().any(|l| l.entity == NEAR_INTENTS)
}

/// The `most` largest payments, the largest first.
fn largest(mut found: Vec<Payment>, most: usize) -> Vec<Payment> {
    found.sort_by(|a, b| (b.paid.traced, &a.id).cmp(&(a.paid.traced, &b.id)));
    found.truncate(most);
    found
}

/// The coins of a forward Bitcoin trace that were paid to an address the service made for the
/// payment, as far as the trace says so, and those at rest that may have been.
pub(crate) fn bitcoin_payments(
    labels: &LabelIndex,
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
    now: u64,
) -> Vec<Payment> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    // Every coin asked about, with the leads that stand for it.
    let mut coins: BTreeMap<String, (Vec<u32>, bool)> = BTreeMap::new();
    for (i, lead) in report.leads.iter().enumerate() {
        let Some(at) = &lead.address else { continue };
        let mut add = |coin: &str, rests: bool| {
            let entry = coins.entry(coin.to_string()).or_insert((Vec::new(), rests));
            entry.0.push(i as u32);
        };
        match lead.kind {
            LeadKind::AtRest => {
                let paid = lead.first_time.unwrap_or(0);
                // The addresses the bridge makes are all of this one form.
                let its_form = at.as_str().starts_with("bc1q") && at.as_str().len() == 42;
                if let (Some(tx), Some(vout)) = (&lead.txid, lead.vout)
                    && its_form
                    && now.saturating_sub(paid) <= WAITING_MAX_SECS
                {
                    add(&format!("{tx}:{vout}"), true);
                }
            }
            // Gathered into its wallet: the coin before that is the payment.
            LeadKind::Endpoint if is_its_wallet(labels, at) => {
                let into = report.flows.iter().filter(|f| f.to.as_ref() == Some(at));
                into.filter_map(|f| f.from_coin.as_ref())
                    .for_each(|c| add(c, false));
            }
            LeadKind::Endpoint if lead.title.contains(NEAR_INTENTS) => {
                let to = report.flows.iter().filter(|f| f.to.as_ref() == Some(at));
                to.filter_map(|f| f.to_coin.as_ref())
                    .for_each(|c| add(c, false));
                for o in &report.seed_outputs {
                    if o.address.as_ref() == Some(at) {
                        add(&format!("{}:{}", o.txid, o.vout), false);
                    }
                }
            }
            _ => {}
        }
    }
    let found = coins.into_iter().filter_map(|(coin, (mut leads, rests))| {
        leads.dedup();
        let (txid, vout) = coin.split_once(':')?;
        let tx = txs.get(txid)?;
        let out = tx.outputs.get(vout.parse::<usize>().ok()?)?;
        let whole = u128::from(out.value);
        let of_seed = report
            .seed_outputs
            .iter()
            .filter(|o| o.txid == txid && o.vout == out.index)
            .map(|o| if o.traced == 0 { o.amount } else { o.traced });
        let of_flows = report
            .flows
            .iter()
            .filter(|f| f.to_coin.as_ref() == Some(&coin))
            .map(|f| f.amount);
        let traced: u128 = of_seed.chain(of_flows).map(u128::from).sum();
        Some(Payment {
            id: format!("{txid}@{vout}"),
            // A payment not in a block yet cannot have been credited.
            at: tx.block.as_ref()?.time,
            from: tx.inputs.iter().filter_map(|i| i.address.clone()).collect(),
            rests,
            paid: Deposit {
                tx: txid.to_string(),
                address: out.address.clone()?,
                asset: Asset::native(Chain::Bitcoin),
                whole,
                traced: traced.min(whole),
                leads,
                labelled: true,
            },
        })
    });
    let (rest, known): (Vec<Payment>, Vec<Payment>) = found.partition(|p| p.rests);
    let mut all = largest(known, MAX_SWAP_READS);
    all.extend(rest);
    all
}

/// The payments of a forward account trace to an address the service made for the payment: one
/// that passed its coin on to the service's wallet, or that the trace ends at for that reason.
pub(crate) fn account_payments(labels: &LabelIndex, report: &AccountTraceReport) -> Vec<Payment> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut found: Vec<Payment> = Vec::new();
    for (i, lead) in report.leads.iter().enumerate() {
        let Some(at) = &lead.address else { continue };
        let made_for_it: BTreeSet<&Address> = if is_its_wallet(labels, at) {
            let into = report.flows.iter();
            into.filter(|f| f.to == *at && f.asset == lead.asset)
                .map(|f| &f.from)
                .collect()
        } else if lead.kind == LeadKind::Endpoint && lead.title.contains(NEAR_INTENTS) {
            BTreeSet::from([at])
        } else {
            continue;
        };
        if intents_tokens(&lead.asset).is_empty() {
            continue;
        }
        for (tx, from, to, time, whole, traced) in payments_in(report, &lead.asset) {
            let Some(at) = time.filter(|_| made_for_it.contains(to)) else {
                continue;
            };
            // Another coin or amount in the same transaction is another payment.
            let same = |p: &&mut Payment| {
                p.id == tx
                    && p.paid.address == *to
                    && p.paid.asset == lead.asset
                    && p.paid.whole == whole
            };
            if let Some(p) = found.iter_mut().find(same) {
                if !p.paid.leads.contains(&(i as u32)) {
                    p.paid.leads.push(i as u32);
                }
                continue;
            }
            found.push(Payment {
                id: tx.to_string(),
                at,
                from: vec![from.clone()],
                rests: false,
                paid: Deposit {
                    tx: tx.to_string(),
                    address: to.clone(),
                    asset: lead.asset.clone(),
                    whole,
                    traced: traced.min(whole),
                    leads: vec![i as u32],
                    labelled: true,
                },
            });
        }
    }
    largest(found, MAX_SWAP_READS)
}

/// Transaction, sender, recipient, time, whole amount and traced part.
pub(super) type PaidIn<'a> = (&'a str, &'a Address, &'a Address, Option<u64>, u128, u128);

/// Every payment of a coin the trace followed: those it starts at, and its transfers, each once
/// however many parts it was followed in.
pub(super) fn payments_in<'a>(report: &'a AccountTraceReport, asset: &Asset) -> Vec<PaidIn<'a>> {
    let mut all: Vec<PaidIn<'a>> = Vec::new();
    if report.seed_asset == *asset {
        for s in &report.starts {
            all.push((&s.tx, &s.from, &s.to, s.time, s.amount, s.traced));
        }
        if report.starts.is_empty() {
            all.push((
                &report.seed_tx,
                &report.seed_from,
                &report.seed_to,
                report.seed_time,
                report.seed_transfer_amount,
                report.seed_amount,
            ));
        }
    }
    for f in report.flows.iter().filter(|f| f.asset == *asset) {
        let whole = f.transfer_amount;
        let same =
            |p: &&mut PaidIn| (p.0, p.1, p.2, p.4) == (f.tx_hash.as_str(), &f.from, &f.to, whole);
        match all.iter_mut().find(same) {
            Some(p) => p.5 = p.5.saturating_add(f.amount).min(whole),
            None => all.push((&f.tx_hash, &f.from, &f.to, f.time, whole, f.amount)),
        }
    }
    all
}

/// The coins at rest that the service's bridge holds. A failed request leaves them what the
/// trace says they are, coins at rest: nothing is known against it.
async fn held(readers: &Readers<'_>, rest: Vec<Payment>, until: Instant) -> Vec<Payment> {
    if rest.is_empty() {
        return Vec::new();
    }
    let rest = largest(rest, COINS_ASKED);
    let ids: Vec<String> = rest.iter().map(|p| p.id.clone()).collect();
    let answer = timeout_at(until, readers.near.waiting(&ids)).await;
    let held = match answer {
        Ok(Ok(held)) => held,
        Ok(Err(e)) => {
            let why = ct_providers::redact_ids(&e.to_string());
            tracing::warn!("coins at rest not looked up at the bridge: {why}");
            return Vec::new();
        }
        Err(_) => {
            tracing::warn!("coins at rest not looked up at the bridge: no answer in time");
            return Vec::new();
        }
    };
    let of_its = rest.into_iter().filter(|p| held.contains(&p.id)).collect();
    largest(of_its, MAX_SWAP_READS)
}

/// Which of these payments (amount, and seconds after the withdrawal; the oldest first) pays a
/// withdrawal of `stated`: the first that is not above it and short of it by at most one part in
/// [`SHORT_PART`]. `Err` when another that fits could be it as well: one that comes as near or
/// nearer, or one paid within [`TOGETHER_SECS`] of the first, which may then be the payment of an
/// earlier withdrawal to the same address.
fn payout_of(stated: u128, paid: &[(u128, u64)]) -> Result<Option<usize>, ()> {
    let fits = |a: u128| a <= stated && stated - a <= stated / SHORT_PART;
    let mut fitting = paid.iter().enumerate().filter(|(_, (a, _))| fits(*a));
    let Some((first, (amount, at))) = fitting.next() else {
        return Ok(None);
    };
    if fitting.any(|(_, (a, t))| a >= amount || t.saturating_sub(*at) <= TOGETHER_SECS) {
        return Err(());
    }
    Ok(Some(first))
}

fn unread(reason: impl Into<String>) -> SwapSeen {
    SwapSeen::NotRead {
        reason: reason.into(),
    }
}

/// The payment found, or in words what the search for it came to.
fn choose(
    chain: Chain,
    stated: u128,
    paid: &[(u128, u64)],
    whole_list: bool,
) -> Result<usize, String> {
    let name = chain.display_name();
    if !whole_list {
        return Err(format!(
            "this address was paid too often after it for all of its payments on {name} to be read"
        ));
    }
    match payout_of(stated, paid) {
        Ok(Some(i)) => Ok(i),
        Ok(None) => Err(format!(
            "{name} shows no payment from the service's wallet to this address that fits, in the hours after it"
        )),
        Err(()) => Err(format!(
            "{name} shows more than one payment from the service's wallet to this address that fits"
        )),
    }
}

/// What the ledger's withdrawal looks like on the account chain it goes to.
async fn on_account(
    readers: &Readers<'_>,
    o: &IntentsOut,
    to: &str,
    chain: Chain,
    d: &Deposit,
) -> (Option<String>, SwapSeen) {
    let Some((_, payer)) = intents_payer(&o.token) else {
        return (
            None,
            unread(
                "another bridge pays this coin out, and the ledger does not name its transaction",
            ),
        );
    };
    let Some(reader) = readers.accounts.iter().find(|p| p.chain() == chain) else {
        let why = format!("{} is not available in this build", chain.display_name());
        return (None, unread(why));
    };
    let contract = intents_coin(&o.token).and_then(|c| c.contract);
    let parsed = Address::parse(chain, to).and_then(|to| {
        let coin = contract.map(|c| Address::parse(chain, &c)).transpose()?;
        Ok((to, Address::parse(chain, payer)?, coin))
    });
    let Ok((to, payer, coin)) = parsed else {
        let why = format!(
            "the address in the record is not one of {}",
            chain.display_name()
        );
        return (None, SwapSeen::Differs { reason: why });
    };
    let asked = PaymentsAsked {
        address: to.clone(),
        side: Side::In,
        other: Some(payer.clone()),
        coins: vec![coin],
        from: o.at,
        to: o.at.saturating_add(PAID_WITHIN_SECS),
    };
    let list = match reader.payments_between(&asked).await {
        Ok(l) => l,
        Err(e) => return (None, not_read(&e, chain)),
    };
    let came: Vec<(u128, u64)> = list
        .payments
        .iter()
        .map(|p| (p.amount.raw, p.time.saturating_sub(o.at)))
        .collect();
    let paid = match choose(chain, o.amount, &came, list.complete) {
        Ok(i) => &list.payments[i],
        Err(reason) => return (None, SwapSeen::Unclear { reason }),
    };
    let tx = match reader.tx(&paid.tx_hash).await {
        Ok(t) => t,
        Err(e) => return (None, not_read(&e, chain)),
    };
    let shown = tx.success
        && tx.transfers.iter().any(|t| {
            t.to == to
                && t.from == payer
                && t.asset == paid.asset
                && t.amount.raw == paid.amount.raw
        });
    if !shown {
        let reason = "the transaction found does not show that payment".into();
        return (None, SwapSeen::Differs { reason });
    }
    let time = tx.block.as_ref().map_or(paid.time, |b| b.time);
    let seen = SwapSeen::Paid {
        asset: AssetView::from(&paid.asset),
        amount: paid.amount.raw.to_string(),
        traced: traced_part(paid.amount.raw, d).to_string(),
        time: Some(time),
        confirmed: tx.block.is_some(),
        names_deposit: None,
        matched: Some(SwapMatch {
            payer: payer.to_string(),
            seconds: time.saturating_sub(o.at),
            before: false,
            payee: None,
        }),
    };
    (Some(paid.tx_hash.clone()), seen)
}

/// What a Bitcoin transaction pays this address: the output nearest to the amount stated that
/// is not above it.
fn paid_to(tx: &UtxoTx, to: &str, stated: u128) -> Option<u128> {
    let outs = tx.outputs.iter();
    outs.filter(|o| o.address.as_ref().is_some_and(|a| a.as_str() == to))
        .map(|o| u128::from(o.value))
        .filter(|v| *v <= stated)
        .max()
}

/// What the ledger's withdrawal looks like on Bitcoin: the transaction the ledger names, or for
/// the service's first bridge the one payment of its wallet to the address.
async fn on_bitcoin(
    readers: &Readers<'_>,
    o: &IntentsOut,
    to: &str,
    d: &Deposit,
) -> (Option<String>, SwapSeen) {
    let paid = |tx: &UtxoTx, amount: u128, matched: Option<SwapMatch>| SwapSeen::Paid {
        asset: AssetView::from(&Asset::native(Chain::Bitcoin)),
        amount: amount.to_string(),
        traced: traced_part(amount, d).to_string(),
        time: tx.block.as_ref().map(|b| b.time),
        confirmed: tx.block.is_some(),
        names_deposit: None,
        matched,
    };
    if let Some(txid) = &o.paid_by {
        return match readers.bitcoin.tx(txid).await {
            Ok(t) => match paid_to(&t, to, o.amount) {
                Some(amount) => (Some(txid.clone()), paid(&t, amount, None)),
                None => {
                    let reason =
                        "the transaction the record names does not pay this address".into();
                    (Some(txid.clone()), SwapSeen::Differs { reason })
                }
            },
            Err(e) => (Some(txid.clone()), not_read(&e, Chain::Bitcoin)),
        };
    }
    let Some((_, payer)) = intents_payer(&o.token) else {
        return (
            None,
            unread("the ledger does not name the Bitcoin transaction yet"),
        );
    };
    let Ok(address) = Address::parse(Chain::Bitcoin, to) else {
        let reason = "the address in the record is not one of Bitcoin".into();
        return (None, SwapSeen::Differs { reason });
    };
    let page = match readers.bitcoin.address_txs(&address, None).await {
        Ok(p) => p,
        Err(e) => return (None, not_read(&e, Chain::Bitcoin)),
    };
    let times: Vec<u64> = page
        .iter()
        .filter_map(|t| t.block.as_ref().map(|b| b.time))
        .collect();
    // The newest page holds the hours after the withdrawal only when it reaches back to it, or
    // is the address's whole history.
    let whole_list =
        times.len() < DEPOSIT_PAGE_FULL || times.iter().min().is_some_and(|t| *t <= o.at);
    let mut from_wallet: Vec<(u64, u128, &UtxoTx)> = page
        .iter()
        .filter(|t| t.input_addresses().iter().any(|a| a.as_str() == payer))
        .filter_map(|t| Some((t.block.as_ref()?.time, paid_to(t, to, o.amount)?, t)))
        .filter(|(time, ..)| (o.at..=o.at.saturating_add(PAID_WITHIN_BITCOIN_SECS)).contains(time))
        .collect();
    from_wallet.sort_by_key(|(time, ..)| *time);
    let came: Vec<(u128, u64)> = from_wallet
        .iter()
        .map(|(time, a, _)| (*a, time - o.at))
        .collect();
    match choose(Chain::Bitcoin, o.amount, &came, whole_list) {
        Ok(i) => {
            let (time, amount, tx) = from_wallet[i];
            let matched = SwapMatch {
                payer: payer.to_string(),
                seconds: time - o.at,
                before: false,
                payee: None,
            };
            (Some(tx.txid.clone()), paid(tx, amount, Some(matched)))
        }
        Err(reason) => (None, SwapSeen::Unclear { reason }),
    }
}

/// Whether a payment out gave the coin back to one of the addresses that paid it in.
fn given_back(p: &Payment, o: &IntentsOut, chain: Option<Chain>, to: &str) -> bool {
    let same_coin =
        intents_coin(&o.token).is_some_and(|c| match (&c.contract, &p.paid.asset.contract) {
            (None, None) => true,
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b.as_str()),
            _ => false,
        });
    chain == Some(p.paid.asset.chain) && same_coin && p.from.iter().any(|a| same_address(a, to))
}

/// The coin's symbol, or what its name in the ledger holds where that is not known.
fn symbol(token: &str) -> String {
    if let Some(s) = intents_symbol(token) {
        return s.to_string();
    }
    let name = intents_coin(token).and_then(|c| c.contract);
    let name: Vec<char> = name.as_deref().unwrap_or(token).chars().collect();
    let part = |from: usize, to: usize| name[from..to].iter().collect::<String>();
    match name.len() {
        0..=16 => format!("token {}", part(0, name.len())),
        n => format!("token {}…{}", part(0, 8), part(n - 4, n)),
    }
}

async fn out_view(
    readers: &Readers<'_>,
    p: &Payment,
    o: &IntentsOut,
    until: Instant,
) -> SwapOutView {
    let (code, to) = match &o.to {
        IntentsTo::Chain { code, address } => (code.clone(), address.clone()),
        IntentsTo::Near(account) => ("near".to_string(), account.clone()),
        IntentsTo::Unread => (
            intents_coin(&o.token).map_or(String::new(), |c| c.chain),
            String::new(),
        ),
    };
    let chain = intents_chain(&code);
    let chain_name = intents_chain_name(&code);
    let look = async {
        match chain {
            _ if to.is_empty() => (
                None,
                unread("the ledger states the address in a form this app does not know"),
            ),
            None => (
                None,
                unread(format!("OpenChainTrail does not read {chain_name}")),
            ),
            Some(Chain::Bitcoin) => on_bitcoin(readers, o, &to, &p.paid).await,
            Some(chain) => on_account(readers, o, &to, chain, &p.paid).await,
        }
    };
    let (tx, shown) = match timeout_at(until, look).await {
        Ok(found) => found,
        Err(_) => (
            o.paid_by.clone(),
            unread(format!("{chain_name} did not answer in time")),
        ),
    };
    SwapOutView {
        refund: given_back(p, o, chain, &to),
        chain,
        recipient: to,
        tx,
        symbol: symbol(&o.token),
        recorded: o.amount.to_string(),
        decimals: o.decimals,
        record_tx: Some(o.tx.clone()),
        shown,
        chain_name,
    }
}

/// What the service's ledger says of a payment, or that it did not answer in time.
type Recorded = Result<ct_providers::Result<IntentsFound>, tokio::time::error::Elapsed>;

async fn recorded(readers: &Readers<'_>, p: &Payment, until: Instant) -> Recorded {
    let asked = IntentsPayment {
        id: &p.id,
        coin: &p.paid.asset,
        amount: p.paid.whole,
        at: p.at,
    };
    timeout_at(until, readers.near.record(&asked)).await
}

async fn note(
    readers: &Readers<'_>,
    p: &Payment,
    found: Recorded,
    chains_until: Instant,
) -> SwapView {
    let not_read = |reason: String| SwapStatus::NotRead { reason };
    let status = match found {
        Err(_) => not_read("NEAR's ledger did not answer in time".into()),
        Ok(Err(ct_providers::ProviderError::RateLimited(_))) => not_read(REFUSED.into()),
        Ok(Err(e)) => not_read(short_reason(&e)),
        Ok(Ok(IntentsFound::Unclear(why))) => not_read(why.to_string()),
        Ok(Ok(IntentsFound::NotCredited)) => SwapStatus::NoRecord,
        Ok(Ok(IntentsFound::Recorded(r))) => match r.way {
            IntentsWay::Mixed => SwapStatus::Mixed {
                account: r.credit.account,
                tx: r.credit.tx,
            },
            IntentsWay::Followed {
                outs,
                inside,
                pending,
            } => {
                let mut views = Vec::new();
                for o in &outs {
                    views.push(out_view(readers, p, o, chains_until).await);
                }
                SwapStatus::Recorded {
                    memo: String::new(),
                    pending,
                    outs: views,
                    inside,
                    tx: Some(r.credit.tx),
                }
            }
        },
    };
    SwapView {
        unspent: p.rests,
        ..view(NEAR_INTENTS, &p.paid, status)
    }
}

/// The notes for the payments found, the largest first.
pub(crate) async fn notes(readers: &Readers<'_>, payments: Vec<Payment>) -> Vec<SwapView> {
    let start = Instant::now();
    let (ledger_until, chains_until) = (start + LEDGER_TIME, start + CHAINS_TIME);
    let (rest, mut known): (Vec<Payment>, Vec<Payment>) =
        payments.into_iter().partition(|p| p.rests);
    known.extend(held(readers, rest, ledger_until).await);
    // The ledger first, for every payment: a slow chain of one never takes its time from the next.
    let mut read = Vec::new();
    for p in largest(known, MAX_SWAP_READS) {
        let found = recorded(readers, &p, ledger_until).await;
        read.push((p, found));
    }
    let mut out = Vec::new();
    for (p, found) in read {
        out.push(note(readers, &p, found, chains_until).await);
    }
    out
}

#[cfg(test)]
mod measure;
#[cfg(test)]
mod tests;
